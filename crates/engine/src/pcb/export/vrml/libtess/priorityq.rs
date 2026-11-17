// Port of SGI libtess (Mesa GLU 9.0.3 src/libtess/priorityq.c and priorityq-heap.c), the GLU tessellator that
// KiCad 10.0.8 utils/idftools/vrml_layer.cpp calls.
// SGI FREE SOFTWARE LICENSE B (Version 2.0, Sept. 18, 2008). Copyright (C) 1991-2000 Silicon Graphics, Inc. All Rights
// Reserved. See the notice in mod.rs and http://oss.sgi.com/projects/FreeB/.

use super::geom::{St, vert_leq};
use super::mesh::{NONE, VId, Vertex};

const INIT_SIZE: i64 = 32;

fn leq(v: &[Vertex], x: VId, y: VId) -> bool {
    let (x, y) = (&v[x as usize], &v[y as usize]);
    vert_leq(St { s: x.s, t: x.t }, St { s: y.s, t: y.t })
}

#[derive(Debug, Clone, Copy)]
struct HandleElem {
    key: VId,
    node: i64,
}

#[derive(Debug, Clone)]
struct Heap {
    nodes: Vec<i64>,
    handles: Vec<HandleElem>,
    size: i64,
    max: i64,
    initialized: bool,
    free_list: i64,
}

impl Heap {
    fn new() -> Heap {
        let mut nodes = vec![0; (INIT_SIZE + 1) as usize];
        let mut handles = vec![HandleElem { key: NONE, node: 0 }; (INIT_SIZE + 1) as usize];
        nodes[1] = 1;
        handles[1].key = NONE;
        Heap { nodes, handles, size: 0, max: INIT_SIZE, initialized: false, free_list: 0 }
    }

    fn float_down(&mut self, v: &[Vertex], mut curr: i64) {
        let h_curr = self.nodes[curr as usize];
        loop {
            let mut child = curr << 1;
            if child < self.size
                && leq(v, self.handles[self.nodes[(child + 1) as usize] as usize].key, self.handles[self.nodes[child as usize] as usize].key)
            {
                child += 1;
            }
            let h_child = self.nodes[child as usize];
            if child > self.size || leq(v, self.handles[h_curr as usize].key, self.handles[h_child as usize].key) {
                self.nodes[curr as usize] = h_curr;
                self.handles[h_curr as usize].node = curr;
                break;
            }
            self.nodes[curr as usize] = h_child;
            self.handles[h_child as usize].node = curr;
            curr = child;
        }
    }

    fn float_up(&mut self, v: &[Vertex], mut curr: i64) {
        let h_curr = self.nodes[curr as usize];
        loop {
            let parent = curr >> 1;
            let h_parent = self.nodes[parent as usize];
            if parent == 0 || leq(v, self.handles[h_parent as usize].key, self.handles[h_curr as usize].key) {
                self.nodes[curr as usize] = h_curr;
                self.handles[h_curr as usize].node = curr;
                break;
            }
            self.nodes[curr as usize] = h_parent;
            self.handles[h_parent as usize].node = curr;
            curr = parent;
        }
    }

    fn init(&mut self, v: &[Vertex]) {
        let mut i = self.size;
        while i >= 1 {
            self.float_down(v, i);
            i -= 1;
        }
        self.initialized = true;
    }

    fn insert(&mut self, v: &[Vertex], key_new: VId) -> i64 {
        self.size += 1;
        let curr = self.size;
        if curr * 2 > self.max {
            self.max <<= 1;
            self.nodes.resize((self.max + 1) as usize, 0);
            self.handles.resize((self.max + 1) as usize, HandleElem { key: NONE, node: 0 });
        }
        let free_handle = if self.free_list == 0 {
            curr
        } else {
            let handle = self.free_list;
            self.free_list = self.handles[handle as usize].node;
            handle
        };
        self.nodes[curr as usize] = free_handle;
        self.handles[free_handle as usize].node = curr;
        self.handles[free_handle as usize].key = key_new;
        if self.initialized {
            self.float_up(v, curr);
        }
        free_handle
    }

    fn minimum(&self) -> VId {
        self.handles[self.nodes[1] as usize].key
    }

    fn is_empty(&self) -> bool {
        self.size == 0
    }

    fn extract_min(&mut self, v: &[Vertex]) -> VId {
        let h_min = self.nodes[1];
        let min = self.handles[h_min as usize].key;
        if self.size > 0 {
            self.nodes[1] = self.nodes[self.size as usize];
            let first = self.nodes[1];
            self.handles[first as usize].node = 1;
            self.handles[h_min as usize].key = NONE;
            self.handles[h_min as usize].node = self.free_list;
            self.free_list = h_min;
            self.size -= 1;
            if self.size > 0 {
                self.float_down(v, 1);
            }
        }
        min
    }

    fn delete(&mut self, v: &[Vertex], h_curr: i64) {
        let curr = self.handles[h_curr as usize].node;
        self.nodes[curr as usize] = self.nodes[self.size as usize];
        let moved = self.nodes[curr as usize];
        self.handles[moved as usize].node = curr;
        self.size -= 1;
        if curr <= self.size {
            if curr <= 1
                || leq(v, self.handles[self.nodes[(curr >> 1) as usize] as usize].key, self.handles[self.nodes[curr as usize] as usize].key)
            {
                self.float_down(v, curr);
            } else {
                self.float_up(v, curr);
            }
        }
        self.handles[h_curr as usize].key = NONE;
        self.handles[h_curr as usize].node = self.free_list;
        self.free_list = h_curr;
    }
}

/// The sorted-array priority queue of `priorityq.c` with the heap for keys inserted after `init`.
#[derive(Debug, Clone)]
pub struct PriorityQ {
    heap: Heap,
    keys: Vec<VId>,
    order: Vec<usize>,
    size: i64,
    max: i64,
    initialized: bool,
}

impl PriorityQ {
    pub fn new() -> PriorityQ {
        PriorityQ { heap: Heap::new(), keys: vec![NONE; INIT_SIZE as usize], order: Vec::new(), size: 0, max: INIT_SIZE, initialized: false }
    }

    fn key(&self, index: isize) -> VId {
        self.keys[self.order[index as usize]]
    }

    /// `pqInit`: sorts the keys in descending order with KiCad's randomised quicksort. `unsigned long` is 32 bits on
    /// Windows, where KiCad runs `glu32.dll`.
    pub fn init(&mut self, v: &[Vertex]) {
        let mut seed: u32 = 2016473283;
        self.order = (0..self.size as usize).collect();
        let gt = |pq: &PriorityQ, x: isize, piv: usize| !leq(v, pq.key(x), pq.keys[piv]);
        let lt = |pq: &PriorityQ, x: isize, piv: usize| !leq(v, pq.keys[piv], pq.key(x));
        let mut stack: Vec<(isize, isize)> = vec![(0, self.size as isize - 1)];
        while let Some((mut p, mut r)) = stack.pop() {
            while r > p + 10 {
                seed = seed.wrapping_mul(1539415821).wrapping_add(1);
                let i = p + (i64::from(seed) % (r - p + 1) as i64) as isize;
                let piv = self.order[i as usize];
                self.order[i as usize] = self.order[p as usize];
                self.order[p as usize] = piv;
                let mut i = p - 1;
                let mut j = r + 1;
                loop {
                    loop {
                        i += 1;
                        if !gt(self, i, piv) {
                            break;
                        }
                    }
                    loop {
                        j -= 1;
                        if !lt(self, j, piv) {
                            break;
                        }
                    }
                    self.order.swap(i as usize, j as usize);
                    if i >= j {
                        break;
                    }
                }
                self.order.swap(i as usize, j as usize);
                if i - p < r - j {
                    stack.push((j + 1, r));
                    r = i - 1;
                } else {
                    stack.push((p, i - 1));
                    p = j + 1;
                }
            }
            let mut i = p + 1;
            while i <= r {
                let piv = self.order[i as usize];
                let mut j = i;
                while j > p && lt(self, j - 1, piv) {
                    self.order[j as usize] = self.order[(j - 1) as usize];
                    j -= 1;
                }
                self.order[j as usize] = piv;
                i += 1;
            }
        }
        self.max = self.size;
        self.initialized = true;
        self.heap.init(v);
    }

    /// `pqInsert`: a negative handle indexes the sorted array, a positive one the heap.
    pub fn insert(&mut self, v: &[Vertex], key_new: VId) -> i64 {
        if self.initialized {
            return self.heap.insert(v, key_new);
        }
        let curr = self.size;
        self.size += 1;
        if self.size >= self.max {
            self.max <<= 1;
            self.keys.resize(self.max as usize, NONE);
        }
        self.keys[curr as usize] = key_new;
        -(curr + 1)
    }

    pub fn extract_min(&mut self, v: &[Vertex]) -> VId {
        if self.size == 0 {
            return self.heap.extract_min(v);
        }
        let sort_min = self.key(self.size as isize - 1);
        if !self.heap.is_empty() {
            let heap_min = self.heap.minimum();
            if leq(v, heap_min, sort_min) {
                return self.heap.extract_min(v);
            }
        }
        loop {
            self.size -= 1;
            if !(self.size > 0 && self.key(self.size as isize - 1) == NONE) {
                break;
            }
        }
        sort_min
    }

    pub fn minimum(&self, v: &[Vertex]) -> VId {
        if self.size == 0 {
            return self.heap.minimum();
        }
        let sort_min = self.key(self.size as isize - 1);
        if !self.heap.is_empty() {
            let heap_min = self.heap.minimum();
            if leq(v, heap_min, sort_min) {
                return heap_min;
            }
        }
        sort_min
    }

    pub fn delete(&mut self, v: &[Vertex], curr: i64) {
        if curr >= 0 {
            self.heap.delete(v, curr);
            return;
        }
        let curr = -(curr + 1);
        self.keys[curr as usize] = NONE;
        while self.size > 0 && self.key(self.size as isize - 1) == NONE {
            self.size -= 1;
        }
    }
}
