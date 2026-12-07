use std::ops::Range;

use super::*;
use crate::encode::{KIND_ARC, KIND_CROSS, KIND_DISC};

const CHUNK: usize = CULL_GROUP as usize;
const GROUP: usize = 64;
const NO_BOUND: [i32; 4] = [1, 1, 0, 0];
const EMPTY_BOUND: [i32; 4] = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
const NEAR_PAD_PX: f64 = 16.0;

#[derive(Default)]
pub(super) struct Chunks {
    bounds: [Vec<[i32; 4]>; 2],
    groups: [Vec<[i32; 4]>; 2],
    items: [usize; 2],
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
    let wide = items.iter().filter_map(Bounded::bound).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    match wide.map(|b| b.map(i32::try_from)) {
        None => EMPTY_BOUND,
        Some([Ok(x0), Ok(y0), Ok(x1), Ok(y1)]) => [x0, y0, x1, y1],
        Some(_) => NO_BOUND,
    }
}

fn group_bound(bounds: &[[i32; 4]]) -> [i32; 4] {
    if bounds.contains(&NO_BOUND) {
        return NO_BOUND;
    }
    bounds.iter().fold(EMPTY_BOUND, |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

fn update<T: Bounded>(bounds: &mut Vec<[i32; 4]>, groups: &mut Vec<[i32; 4]>, before: usize, items: &[T], dirty: Option<&[Range<u32>]>) {
    let count = items.len().div_ceil(CHUNK);
    let changed: Vec<Range<usize>> = match dirty {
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
    bounds.resize(count, EMPTY_BOUND);
    for k in changed.iter().flat_map(Clone::clone) {
        bounds[k] = chunk_bound(&items[k * CHUNK..((k + 1) * CHUNK).min(items.len())]);
    }
    let group_count = count.div_ceil(GROUP);
    groups.resize(group_count, EMPTY_BOUND);
    let mut last = usize::MAX;
    for g in changed.iter().flat_map(|r| r.start / GROUP..r.end.div_ceil(GROUP)).chain(group_count.saturating_sub(1)..group_count) {
        if g != last {
            groups[g] = group_bound(&bounds[g * GROUP..((g + 1) * GROUP).min(count)]);
            last = g;
        }
    }
}

impl Chunks {
    pub(super) fn write(&mut self, prims: &[GpuPrim], tris: &[GpuTri], dirty: Option<(&[Range<u32>], &[Range<u32>])>) {
        update(&mut self.bounds[0], &mut self.groups[0], self.items[0], prims, dirty.map(|d| d.0));
        update(&mut self.bounds[1], &mut self.groups[1], self.items[1], tris, dirty.map(|d| d.1));
        self.items = [prims.len(), tris.len()];
    }

    pub(super) fn count(&self, kind: usize) -> usize {
        self.bounds[kind].len()
    }

    pub(super) fn near(&self, kind: usize, views: &[View], into: &mut Vec<u32>) {
        let anchor = views[0].anchor.map(f64::from);
        let screens: Vec<[f64; 4]> = views.iter().map(|v| v.clip.map(f64::from)).map(|[x0, y0, x1, y1]| [x0 - anchor[0], y0 - anchor[1], x1 - anchor[0], y1 - anchor[1]]).collect();
        let near = touches(&views[0], screens);
        let bounds = &self.bounds[kind];
        for (g, group) in self.groups[kind].iter().enumerate() {
            if near(group) {
                let chunks = g * GROUP..((g + 1) * GROUP).min(bounds.len());
                into.extend(chunks.filter(|&k| near(&bounds[k])).map(|k| k as u32));
            }
        }
    }

    pub(super) fn reaches(&self, items: [usize; 2], view: &View, moved: [i32; 2]) -> bool {
        if self.items != items {
            return true;
        }
        let anchor = view.anchor.map(f64::from);
        let [x0, y0, x1, y1] = [-anchor[0], -anchor[1], f64::from(view.size[0]) - anchor[0], f64::from(view.size[1]) - anchor[1]];
        let [dx, dy] = moved.map(|v| f64::from(v) * f64::from(view.scale));
        let near = touches(view, vec![[x0, y0, x1, y1], [x0 - dx, y0 - dy, x1 - dx, y1 - dy]]);
        (0..2).any(|kind| {
            let bounds = &self.bounds[kind];
            self.groups[kind].iter().enumerate().any(|(g, group)| near(group) && bounds[g * GROUP..((g + 1) * GROUP).min(bounds.len())].iter().any(&near))
        })
    }
}

fn touches(view: &View, screens: Vec<[f64; 4]>) -> impl Fn(&[i32; 4]) -> bool {
    let scale = f64::from(view.scale);
    let point_px = scale / (f64::from(view.lod_scale) * POINTS_PER_VIEW_SCALE);
    let pad = NEAR_PAD_PX + CROSS_ARM * point_px;
    let center = view.center.map(i64::from);
    move |b: &[i32; 4]| {
        if *b == NO_BOUND {
            return true;
        }
        if b[0] > b[2] {
            return false;
        }
        let a = [(i64::from(b[0]) - center[0]) as f64 * scale, (i64::from(b[1]) - center[1]) as f64 * scale];
        let c = [(i64::from(b[2]) - center[0]) as f64 * scale, (i64::from(b[3]) - center[1]) as f64 * scale];
        let (lo, hi) = ([a[0].min(c[0]), a[1].min(c[1])], [a[0].max(c[0]), a[1].max(c[1])]);
        let pad = pad + lo.iter().chain(&hi).fold(0.0f64, |m, v| m.max(v.abs())) * 1e-5;
        screens.iter().any(|s| !(hi[0] + pad < s[0] || hi[1] + pad < s[1] || lo[0] - pad > s[2] || lo[1] - pad > s[3]))
    }
}
