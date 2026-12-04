use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use rquickjs::allocator::{Allocator, RustAllocator};

#[derive(Debug)]
pub(crate) struct Heap {
    used: AtomicUsize,
    limit: usize,
    exhausted: AtomicBool,
}

impl Heap {
    pub(crate) fn new(limit: usize) -> Arc<Heap> {
        Arc::new(Heap { used: AtomicUsize::new(0), limit, exhausted: AtomicBool::new(false) })
    }

    pub(crate) fn limit(&self) -> usize {
        self.limit
    }

    pub(crate) fn exhausted(&self) -> bool {
        self.exhausted.load(Ordering::Relaxed)
    }

    fn reserve(&self, bytes: usize) -> bool {
        let reserved = self.used.try_update(Ordering::Relaxed, Ordering::Relaxed, |used| used.checked_add(bytes).filter(|&total| total <= self.limit));
        if reserved.is_err() {
            self.exhausted.store(true, Ordering::Relaxed);
        }
        reserved.is_ok()
    }

    fn add(&self, bytes: usize) {
        self.used.fetch_add(bytes, Ordering::Relaxed);
    }

    fn release(&self, bytes: usize) {
        self.used.fetch_sub(bytes, Ordering::Relaxed);
    }
}

pub(crate) struct Counted(pub(crate) Arc<Heap>);

impl Counted {
    fn counted(&self, block: *mut u8, reserved: usize) -> *mut u8 {
        if block.is_null() {
            self.0.release(reserved);
            return block;
        }
        self.0.add(unsafe { RustAllocator::usable_size(block) }.saturating_sub(reserved));
        block
    }
}

unsafe impl Allocator for Counted {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        if !self.0.reserve(size) {
            return null_mut();
        }
        self.counted(RustAllocator.alloc(size), size)
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        let Some(total) = count.checked_mul(size) else { return null_mut() };
        if !self.0.reserve(total) {
            return null_mut();
        }
        self.counted(RustAllocator.calloc(count, size), total)
    }

    unsafe fn dealloc(&mut self, block: *mut u8) {
        let size = unsafe { RustAllocator::usable_size(block) };
        unsafe { RustAllocator.dealloc(block) };
        self.0.release(size);
    }

    unsafe fn realloc(&mut self, block: *mut u8, new_size: usize) -> *mut u8 {
        if block.is_null() {
            return self.alloc(new_size);
        }
        let old = unsafe { RustAllocator::usable_size(block) };
        let growth = new_size.saturating_sub(old);
        if !self.0.reserve(growth) {
            return null_mut();
        }
        let moved = unsafe { RustAllocator.realloc(block, new_size) };
        if moved.is_null() {
            self.0.release(growth);
            return moved;
        }
        let now = unsafe { RustAllocator::usable_size(moved) };
        self.0.add(now.saturating_sub(old + growth));
        self.0.release((old + growth).saturating_sub(now));
        moved
    }

    unsafe fn usable_size(block: *mut u8) -> usize {
        unsafe { RustAllocator::usable_size(block) }
    }
}
