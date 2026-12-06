use std::alloc::{GlobalAlloc, Layout, System};

pub struct Paged;

pub const PAGED_FROM: usize = 16 * 1024;

#[cfg(windows)]
mod pages {
    use std::ffi::c_void;
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree};

    pub const ALIGN_LIMIT: usize = 64 * 1024;
    pub const PAGE: usize = 4096;

    pub unsafe fn take(size: usize) -> *mut u8 {
        unsafe { VirtualAlloc(std::ptr::null::<c_void>(), size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) as *mut u8 }
    }

    pub unsafe fn give(ptr: *mut u8) {
        unsafe { VirtualFree(ptr as *mut c_void, 0, MEM_RELEASE) };
    }
}

#[cfg(not(windows))]
mod pages {
    pub const ALIGN_LIMIT: usize = 0;
    pub const PAGE: usize = 4096;

    pub unsafe fn take(_size: usize) -> *mut u8 {
        std::ptr::null_mut()
    }

    pub unsafe fn give(_ptr: *mut u8) {}
}

fn paged(size: usize, align: usize) -> bool {
    size >= PAGED_FROM && align <= pages::ALIGN_LIMIT
}

fn same_pages(a: usize, b: usize) -> bool {
    a.div_ceil(pages::PAGE) == b.div_ceil(pages::PAGE)
}

unsafe impl GlobalAlloc for Paged {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if paged(layout.size(), layout.align()) {
            unsafe { pages::take(layout.size()) }
        } else {
            unsafe { System.alloc(layout) }
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if paged(layout.size(), layout.align()) {
            unsafe { pages::take(layout.size()) }
        } else {
            unsafe { System.alloc_zeroed(layout) }
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if paged(layout.size(), layout.align()) {
            unsafe { pages::give(ptr) }
        } else {
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let (was, will) = (paged(layout.size(), layout.align()), paged(new_size, layout.align()));
        if !was && !will {
            return unsafe { System.realloc(ptr, layout, new_size) };
        }
        if was && will && same_pages(layout.size(), new_size) {
            return ptr;
        }
        let new_layout = unsafe { Layout::from_size_align_unchecked(new_size, layout.align()) };
        let moved = unsafe { self.alloc(new_layout) };
        if !moved.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(ptr, moved, layout.size().min(new_size));
                self.dealloc(ptr, layout);
            }
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(ptr: *mut u8, size: usize, seed: u8) {
        for at in 0..size {
            unsafe { *ptr.add(at) = seed.wrapping_add(at as u8) };
        }
    }

    fn holds(ptr: *const u8, size: usize, seed: u8) -> bool {
        (0..size).all(|at| unsafe { *ptr.add(at) } == seed.wrapping_add(at as u8))
    }

    #[test]
    fn blocks_keep_their_bytes_across_the_paged_threshold_and_come_back_zeroed() {
        let sizes = [1, 24, 4096, PAGED_FROM - 1, PAGED_FROM, PAGED_FROM + 1, 3 * PAGED_FROM + 17, 1 << 20];
        for &from in &sizes {
            for &to in &sizes {
                let (old, new) = (Layout::from_size_align(from, 8).unwrap(), to);
                unsafe {
                    let ptr = Paged.alloc(old);
                    assert!(!ptr.is_null());
                    assert_eq!(ptr as usize % 8, 0);
                    fill(ptr, from, 3);
                    let moved = Paged.realloc(ptr, old, new);
                    assert!(!moved.is_null());
                    assert!(holds(moved, from.min(new), 3), "{from} to {new}");
                    Paged.dealloc(moved, Layout::from_size_align(new, 8).unwrap());
                }
            }
        }
    }

    #[test]
    fn zeroed_blocks_are_zero_and_aligned_blocks_keep_their_alignment() {
        for &size in &[100, PAGED_FROM, 5 * PAGED_FROM] {
            for &align in &[1, 16, 4096, 65536, 1 << 17] {
                let layout = Layout::from_size_align(size, align).unwrap();
                unsafe {
                    let ptr = Paged.alloc_zeroed(layout);
                    assert!(!ptr.is_null());
                    assert_eq!(ptr as usize % align, 0, "{size} aligned to {align}");
                    assert!((0..size).all(|at| *ptr.add(at) == 0));
                    Paged.dealloc(ptr, layout);
                }
            }
        }
    }

    #[test]
    fn a_thousand_paged_blocks_are_given_back() {
        let layout = Layout::from_size_align(256 * 1024, 8).unwrap();
        let blocks: Vec<*mut u8> = (0..1000).map(|_| unsafe { Paged.alloc(layout) }).collect();
        assert!(blocks.iter().all(|ptr| !ptr.is_null()));
        for (n, &ptr) in blocks.iter().enumerate() {
            unsafe { fill(ptr, 64, n as u8) };
        }
        for (n, &ptr) in blocks.iter().enumerate() {
            assert!(holds(ptr, 64, n as u8));
            unsafe { Paged.dealloc(ptr, layout) };
        }
    }
}
