use std::ops::Range;

use super::*;
use crate::encode::{KIND_ARC, KIND_CROSS, KIND_DISC};

const CHUNK: usize = CULL_GROUP as usize;
const NO_BOUND: [i32; 4] = [1, 1, 0, 0];
const CHUNK_WRITE_GAP: u32 = 64;
const NEAR_PAD_PX: f64 = 16.0;
const BOUND_BYTES: u64 = std::mem::size_of::<[i32; 4]>() as u64;

pub(super) struct Chunks {
    prims: Vec<[i32; 4]>,
    tris: Vec<[i32; 4]>,
    items: [usize; 2],
    pub(super) buffer: Grown,
}

pub(super) trait Bounded {
    fn bound(&self) -> Option<[i64; 4]>;
}

impl Bounded for GpuPrim {
    fn bound(&self) -> Option<[i64; 4]> {
        let kind = self.kind & 0xFF;
        let at = |p: [i32; 2], r: i64| [i64::from(p[0]) - r, i64::from(p[1]) - r, i64::from(p[0]) + r, i64::from(p[1]) + r];
        let half_width = i64::from(self.i0).abs() / 2 + 1;
        match kind {
            0 => None,
            KIND_SEGMENT | KIND_EDGE => {
                let (a, b) = (self.p0.map(i64::from), self.p1.map(i64::from));
                Some([a[0].min(b[0]) - half_width, a[1].min(b[1]) - half_width, a[0].max(b[0]) + half_width, a[1].max(b[1]) + half_width])
            }
            KIND_ARC => Some(at(self.p2, i64::from(self.i1).abs() + half_width)),
            KIND_DISC => Some(at(self.p0, i64::from(self.i0).abs() + 1)),
            KIND_CROSS => Some(at(self.p0, 0)),
            _ => Some(at(self.p0, f64::from(self.p1[0]).hypot(f64::from(self.p1[1])).ceil() as i64 + 1)),
        }
    }
}

impl Bounded for GpuTri {
    fn bound(&self) -> Option<[i64; 4]> {
        let xs = self.v.map(|v| i64::from(v[0]));
        let ys = self.v.map(|v| i64::from(v[1]));
        Some([xs.into_iter().min()?, ys.into_iter().min()?, xs.into_iter().max()?, ys.into_iter().max()?])
    }
}

fn chunk_bound<T: Bounded>(items: &[T]) -> [i32; 4] {
    let joined = items.iter().filter_map(Bounded::bound).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    match joined.map(|b| b.map(i32::try_from)) {
        Some([Ok(x0), Ok(y0), Ok(x1), Ok(y1)]) => [x0, y0, x1, y1],
        _ => NO_BOUND,
    }
}

fn update<T: Bounded>(bounds: &mut Vec<[i32; 4]>, before: usize, items: &[T], dirty: Option<&[Range<u32>]>) -> Vec<Range<usize>> {
    let count = items.len().div_ceil(CHUNK);
    let changed = match dirty {
        None => vec![0..count],
        Some(ranges) => {
            let mut changed: Vec<Range<usize>> = ranges
                .iter()
                .map(|r| (r.start as usize).min(items.len())..(r.end as usize).min(items.len()))
                .filter(|r| r.start < r.end)
                .map(|r| r.start / CHUNK..r.end.div_ceil(CHUNK))
                .collect();
            let tail = before.min(items.len()) / CHUNK;
            if before != items.len() && tail < count {
                changed.push(tail..count);
            }
            changed
        }
    };
    bounds.resize(count, NO_BOUND);
    for k in changed.iter().flat_map(Clone::clone) {
        bounds[k] = chunk_bound(&items[k * CHUNK..((k + 1) * CHUNK).min(items.len())]);
    }
    changed
}

impl Chunks {
    pub(super) fn near(&self, view: &View) -> [bool; 2] {
        let scale = f64::from(view.scale);
        let point_px = scale / (f64::from(view.lod_scale) * POINTS_PER_VIEW_SCALE);
        let pad = NEAR_PAD_PX + CROSS_ARM * point_px;
        let [x0, y0, x1, y1] = view.clip.map(f64::from);
        let (lo_screen, hi_screen) = ([x0 - f64::from(view.anchor[0]), y0 - f64::from(view.anchor[1])], [x1 - f64::from(view.anchor[0]), y1 - f64::from(view.anchor[1])]);
        let center = view.center.map(i64::from);
        let near = |b: &[i32; 4]| {
            if b[0] > b[2] {
                return true;
            }
            let a = [(i64::from(b[0]) - center[0]) as f64 * scale, (i64::from(b[1]) - center[1]) as f64 * scale];
            let c = [(i64::from(b[2]) - center[0]) as f64 * scale, (i64::from(b[3]) - center[1]) as f64 * scale];
            let (lo, hi) = ([a[0].min(c[0]), a[1].min(c[1])], [a[0].max(c[0]), a[1].max(c[1])]);
            let pad = pad + lo.iter().chain(&hi).fold(0.0f64, |m, v| m.max(v.abs())) * 1e-5;
            !(hi[0] + pad < lo_screen[0] || hi[1] + pad < lo_screen[1] || lo[0] - pad > hi_screen[0] || lo[1] - pad > hi_screen[1])
        };
        [self.prims.iter().any(near), self.tris.iter().any(near)]
    }

    pub(super) fn empty(empty: &wgpu::Buffer, limit: u64) -> Chunks {
        Chunks { prims: Vec::new(), tris: Vec::new(), items: [0; 2], buffer: Grown::empty(empty, "kelvin chunks", 16 * BOUND_BYTES, limit) }
    }

    pub(super) fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, prims: &[GpuPrim], tris: &[GpuTri], dirty: Option<(&[Range<u32>], &[Range<u32>])>) -> bool {
        let base = self.prims.len();
        let prim_changed = update(&mut self.prims, self.items[0], prims, dirty.map(|d| d.0));
        let tri_changed = update(&mut self.tris, self.items[1], tris, dirty.map(|d| d.1));
        self.items = [prims.len(), tris.len()];
        let needed = (self.prims.len() + self.tris.len()) as u64 * BOUND_BYTES;
        if dirty.is_none() || base != self.prims.len() || needed > self.buffer.bytes {
            let all: Vec<[i32; 4]> = self.prims.iter().chain(&self.tris).copied().collect();
            return self.buffer.write(device, queue, &all, None);
        }
        let all = self.prims.len() + self.tris.len();
        let shifted = tri_changed.into_iter().map(|r| r.start + base..r.end + base);
        let ranges: Vec<Range<u32>> = prim_changed.into_iter().chain(shifted).map(|r| r.start as u32..r.end.min(all) as u32).collect();
        for r in super::buffers::joined(ranges, CHUNK_WRITE_GAP) {
            let at = r.start as usize;
            let bounds = if at < base { &self.prims[at..(r.end as usize).min(base)] } else { &self.tris[at - base..r.end as usize - base] };
            queue.write_buffer(&self.buffer.buffer, at as u64 * BOUND_BYTES, bytemuck::cast_slice(bounds));
            if (r.end as usize) > base && at < base {
                queue.write_buffer(&self.buffer.buffer, base as u64 * BOUND_BYTES, bytemuck::cast_slice(&self.tris[..r.end as usize - base]));
            }
        }
        false
    }
}
