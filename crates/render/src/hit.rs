use std::sync::Arc;

use kelvin_engine::geom::V2;
use rayon::prelude::*;

use crate::encode::{GpuPrim, GpuTri, KIND_ARC, KIND_CROSS, KIND_DISC, KIND_EDGE, KIND_RECT, KIND_SEGMENT};
use crate::scene::TRIS;

fn point(p: [i32; 2]) -> [f64; 2] {
    [f64::from(p[0]), f64::from(p[1])]
}

fn distance_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

fn on_sweep(p: [f64; 2], c: [f64; 2], s: [f64; 2], e: [f64; 2]) -> bool {
    let angle = |q: [f64; 2]| (q[1] - c[1]).atan2(q[0] - c[0]);
    let turn = |from: f64, to: f64| (to - from).rem_euclid(std::f64::consts::TAU);
    let sweep = turn(angle(s), angle(e));
    sweep == 0.0 || turn(angle(s), angle(p)) <= sweep
}

pub(crate) fn prim_hit(prim: &GpuPrim, at: V2, slop: f64) -> bool {
    let p = [f64::from(at.x), f64::from(at.y)];
    match prim.kind & 0xFF {
        KIND_SEGMENT => distance_to_segment(p, point(prim.p0), point(prim.p1)) <= f64::from(prim.i0) / 2.0 + slop,
        KIND_EDGE => distance_to_segment(p, point(prim.p0), point(prim.p1)) <= slop,
        KIND_DISC => {
            let d = (p[0] - f64::from(prim.p0[0])).hypot(p[1] - f64::from(prim.p0[1]));
            d <= f64::from(prim.i0) + slop && d >= f64::from(prim.i1) - slop
        }
        KIND_ARC => {
            let (s, e, c) = (point(prim.p0), point(prim.p1), point(prim.p2));
            let half = f64::from(prim.i0) / 2.0 + slop;
            let ring = ((p[0] - c[0]).hypot(p[1] - c[1]) - f64::from(prim.i1)).abs() <= half;
            let caps = (p[0] - s[0]).hypot(p[1] - s[1]) <= half || (p[0] - e[0]).hypot(p[1] - e[1]) <= half;
            caps || (ring && on_sweep(p, c, s, e))
        }
        KIND_RECT => {
            let (dx, dy) = (p[0] - f64::from(prim.p0[0]), p[1] - f64::from(prim.p0[1]));
            let (cos, sin) = prim.rotation();
            let (cos, sin) = (f64::from(cos), f64::from(sin));
            let local = [dx * cos + dy * sin, -dx * sin + dy * cos];
            local[0].abs() <= f64::from(prim.p1[0]) + slop && local[1].abs() <= f64::from(prim.p1[1]) + slop
        }
        KIND_CROSS => (p[0] - f64::from(prim.p0[0])).hypot(p[1] - f64::from(prim.p0[1])) <= slop,
        _ => false,
    }
}

pub(crate) fn tri_hit(tri: &GpuTri, at: V2) -> bool {
    let p = [f64::from(at.x), f64::from(at.y)];
    let [a, b, c] = tri.v.map(point);
    let side = |u: [f64; 2], v: [f64; 2]| (v[0] - u[0]) * (p[1] - u[1]) - (v[1] - u[1]) * (p[0] - u[0]);
    let (d1, d2, d3) = (side(a, b), side(b, c), side(c, a));
    !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
}

pub(crate) fn join((a0, a1): (V2, V2), (b0, b1): (V2, V2)) -> (V2, V2) {
    (V2::new(a0.x.min(b0.x), a0.y.min(b0.y)), V2::new(a1.x.max(b1.x), a1.y.max(b1.y)))
}

pub(crate) fn prim_bounds(prim: &GpuPrim) -> (V2, V2) {
    let grow = |a: [i32; 2], b: [i32; 2], r: i32| {
        (V2::new(a[0].min(b[0]).saturating_sub(r), a[1].min(b[1]).saturating_sub(r)), V2::new(a[0].max(b[0]).saturating_add(r), a[1].max(b[1]).saturating_add(r)))
    };
    match prim.kind & 0xFF {
        KIND_SEGMENT => grow(prim.p0, prim.p1, prim.i0 / 2),
        KIND_DISC => grow(prim.p0, prim.p0, prim.i0),
        KIND_CROSS => grow(prim.p0, prim.p0, 0),
        KIND_ARC => grow(prim.p2, prim.p2, prim.i1 + prim.i0 / 2),
        KIND_RECT => {
            let (cos, sin) = prim.rotation();
            let (cos, sin) = (f64::from(cos).abs(), f64::from(sin).abs());
            let (hx, hy) = (f64::from(prim.p1[0]), f64::from(prim.p1[1]));
            let extent = [(hx * cos + hy * sin).ceil() as i32, (hx * sin + hy * cos).ceil() as i32];
            let c = prim.p0;
            (V2::new(c[0].saturating_sub(extent[0]), c[1].saturating_sub(extent[1])), V2::new(c[0].saturating_add(extent[0]), c[1].saturating_add(extent[1])))
        }
        _ => grow(prim.p0, prim.p1, 0),
    }
}

pub(crate) fn tri_bounds(tri: &GpuTri) -> (V2, V2) {
    let xs = tri.v.map(|v| v[0]);
    let ys = tri.v.map(|v| v[1]);
    (V2::new(xs.into_iter().min().unwrap_or(0), ys.into_iter().min().unwrap_or(0)), V2::new(xs.into_iter().max().unwrap_or(0), ys.into_iter().max().unwrap_or(0)))
}

pub(crate) fn prim_distance(prim: &GpuPrim, at: V2) -> f64 {
    let p = [f64::from(at.x), f64::from(at.y)];
    match prim.kind & 0xFF {
        KIND_SEGMENT => (distance_to_segment(p, point(prim.p0), point(prim.p1)) - f64::from(prim.i0) / 2.0).max(0.0),
        KIND_EDGE => distance_to_segment(p, point(prim.p0), point(prim.p1)),
        KIND_DISC => {
            let d = (p[0] - f64::from(prim.p0[0])).hypot(p[1] - f64::from(prim.p0[1]));
            (d - f64::from(prim.i0)).max(f64::from(prim.i1) - d).max(0.0)
        }
        KIND_ARC => {
            let (s, e, c) = (point(prim.p0), point(prim.p1), point(prim.p2));
            let half = f64::from(prim.i0) / 2.0;
            let caps = (p[0] - s[0]).hypot(p[1] - s[1]).min((p[0] - e[0]).hypot(p[1] - e[1]));
            let ring = if on_sweep(p, c, s, e) { ((p[0] - c[0]).hypot(p[1] - c[1]) - f64::from(prim.i1)).abs() } else { f64::INFINITY };
            (ring.min(caps) - half).max(0.0)
        }
        KIND_RECT => {
            let (dx, dy) = (p[0] - f64::from(prim.p0[0]), p[1] - f64::from(prim.p0[1]));
            let (cos, sin) = prim.rotation();
            let (cos, sin) = (f64::from(cos), f64::from(sin));
            let local = [dx * cos + dy * sin, -dx * sin + dy * cos];
            let outside = [(local[0].abs() - f64::from(prim.p1[0])).max(0.0), (local[1].abs() - f64::from(prim.p1[1])).max(0.0)];
            outside[0].hypot(outside[1])
        }
        KIND_CROSS => (p[0] - f64::from(prim.p0[0])).hypot(p[1] - f64::from(prim.p0[1])),
        _ => f64::INFINITY,
    }
}

pub(crate) fn tri_distance(tri: &GpuTri, at: V2) -> f64 {
    if tri_hit(tri, at) {
        return 0.0;
    }
    let p = [f64::from(at.x), f64::from(at.y)];
    let [a, b, c] = tri.v.map(point);
    distance_to_segment(p, a, b).min(distance_to_segment(p, b, c)).min(distance_to_segment(p, c, a))
}

const MAX_CELLS_PER_SIDE: i64 = 512;
const BIG_ITEM_CELLS: i64 = 256;
const BUILD_BANDS: usize = 64;
const FRESH_LIMIT: usize = 1 << 14;
const MAX_EXTRA_RUNS: usize = 8;

pub(crate) type Entry = (u32, u32);

fn is_first((_, chunk): Entry) -> bool {
    chunk & !TRIS == 0
}

fn band_slices<'a, 'c, T>(mut rest: &'a mut [T], counts: impl Iterator<Item = &'c Vec<u32>>) -> Vec<&'a mut [T]> {
    let mut out = Vec::new();
    for band in counts {
        let (head, tail) = rest.split_at_mut(band.iter().map(|&c| c as usize).sum());
        out.push(head);
        rest = tail;
    }
    out
}

struct Grid {
    first_offsets: Vec<u32>,
    firsts: Vec<u32>,
    offsets: Vec<u32>,
    entries: Vec<Entry>,
}

#[derive(Clone)]
pub(crate) struct HitIndex {
    origin: [i64; 2],
    cell: i64,
    dims: [i64; 2],
    grid: Arc<Grid>,
    extra: Vec<Arc<Vec<(u32, Entry)>>>,
    big: Vec<(Entry, (V2, V2))>,
    fresh: Vec<(Entry, (V2, V2))>,
    built: usize,
    added: usize,
}

impl HitIndex {
    pub(crate) fn build(boxes: Vec<(Entry, (V2, V2))>) -> HitIndex {
        let (lo, hi) = boxes.par_iter().map(|&(_, b)| b).reduce_with(join).unwrap_or((V2::ZERO, V2::ZERO));
        let span = (i64::from(hi.x) - i64::from(lo.x)).max(i64::from(hi.y) - i64::from(lo.y)).max(1);
        let side = ((boxes.len() as f64).sqrt().ceil() as i64).clamp(1, MAX_CELLS_PER_SIDE);
        let cell = (span / side).max(1) + 1;
        let dims = [(i64::from(hi.x) - i64::from(lo.x)) / cell + 1, (i64::from(hi.y) - i64::from(lo.y)) / cell + 1];
        let mut index = HitIndex { origin: [i64::from(lo.x), i64::from(lo.y)], cell, dims, grid: Arc::new(Grid { first_offsets: Vec::new(), firsts: Vec::new(), offsets: Vec::new(), entries: Vec::new() }), extra: Vec::new(), big: Vec::new(), fresh: Vec::new(), built: boxes.len(), added: 0 };
        let ranges: Vec<([i64; 2], [i64; 2])> = boxes.par_iter().map(|&(_, (lo, hi))| index.range(lo, hi)).collect();
        let big = |(a, b): &([i64; 2], [i64; 2])| (b[0] - a[0] + 1) * (b[1] - a[1] + 1) > BIG_ITEM_CELLS;
        index.big = boxes.iter().zip(&ranges).filter(|(_, r)| big(r)).map(|(&placed, _)| placed).collect();
        let (width, height) = (dims[0] as usize, dims[1] as usize);
        let rows_per_band = height.div_ceil(BUILD_BANDS);
        let mut bands: Vec<Vec<u32>> = vec![Vec::new(); BUILD_BANDS];
        for (k, r) in ranges.iter().enumerate().filter(|(_, r)| !big(r)) {
            for band in &mut bands[r.0[1] as usize / rows_per_band..=r.1[1] as usize / rows_per_band] {
                band.push(k as u32);
            }
        }
        let cells_of = |band: usize| ((band * rows_per_band).min(height), ((band + 1) * rows_per_band).min(height));
        let each_cell = |band: usize, members: &[u32], visit: &mut dyn FnMut(usize, u32)| {
            let (first, last) = cells_of(band);
            for &k in members {
                let (a, b) = ranges[k as usize];
                for y in (a[1] as usize).max(first)..(b[1] as usize + 1).min(last) {
                    for x in a[0] as usize..=b[0] as usize {
                        visit((y - first) * width + x, k);
                    }
                }
            }
        };
        let kind = |k: u32| usize::from(!is_first(boxes[k as usize].0));
        let counted: Vec<[Vec<u32>; 2]> = bands
            .par_iter()
            .enumerate()
            .map(|(band, members)| {
                let (first, last) = cells_of(band);
                let mut counts = [vec![0u32; (last - first) * width], vec![0u32; (last - first) * width]];
                each_cell(band, members, &mut |cell, k| counts[kind(k)][cell] += 1);
                counts
            })
            .collect();
        let offsets_of = |kind: usize| {
            let mut offsets = Vec::with_capacity(width * height + 1);
            offsets.push(0u32);
            for &count in counted.iter().flat_map(|counts| &counts[kind]) {
                offsets.push(offsets[offsets.len() - 1] + count);
            }
            offsets
        };
        let (first_offsets, offsets) = (offsets_of(0), offsets_of(1));
        let mut firsts = vec![0u32; first_offsets[first_offsets.len() - 1] as usize];
        let mut entries = vec![(0u32, 0u32); offsets[offsets.len() - 1] as usize];
        let first_slices = band_slices(&mut firsts, counted.iter().map(|counts| &counts[0]));
        let slices = band_slices(&mut entries, counted.iter().map(|counts| &counts[1]));
        first_slices.into_par_iter().zip(slices).zip(counted.par_iter()).zip(bands.par_iter()).enumerate().for_each(|(band, (((first_slice, slice), counts), members))| {
            let cell0 = cells_of(band).0 * width;
            let cursor_of = |offsets: &[u32]| -> Vec<u32> { offsets[cell0..cell0 + counts[0].len()].iter().map(|&o| o - offsets[cell0]).collect() };
            let (mut first_cursor, mut cursor) = (cursor_of(&first_offsets), cursor_of(&offsets));
            each_cell(band, members, &mut |cell, k| {
                let entry = boxes[k as usize].0;
                if is_first(entry) {
                    first_slice[first_cursor[cell] as usize] = entry.0 | entry.1;
                    first_cursor[cell] += 1;
                } else {
                    slice[cursor[cell] as usize] = entry;
                    cursor[cell] += 1;
                }
            });
        });
        index.grid = Arc::new(Grid { first_offsets, firsts, offsets, entries });
        index
    }

    fn range(&self, lo: V2, hi: V2) -> ([i64; 2], [i64; 2]) {
        let at = |v: i32, axis: usize| ((i64::from(v) - self.origin[axis]) / self.cell).clamp(0, self.dims[axis] - 1);
        ([at(lo.x, 0), at(lo.y, 1)], [at(hi.x, 0), at(hi.y, 1)])
    }

    pub(crate) fn add(&mut self, entry: Entry, b: (V2, V2)) -> bool {
        self.fresh.push((entry, b));
        if self.fresh.len() >= FRESH_LIMIT {
            self.flush();
        }
        self.added += 1;
        self.added <= self.built.max(1024)
    }

    fn flush(&mut self) {
        let fresh = std::mem::take(&mut self.fresh);
        let ranges: Vec<([i64; 2], [i64; 2])> = fresh.iter().map(|&(_, (lo, hi))| self.range(lo, hi)).collect();
        let big = |(a, b): &([i64; 2], [i64; 2])| (b[0] - a[0] + 1) * (b[1] - a[1] + 1) > BIG_ITEM_CELLS;
        self.big.extend(fresh.iter().zip(&ranges).filter(|(_, r)| big(r)).map(|(&placed, _)| placed));
        let width = self.dims[0];
        let mut run: Vec<(u32, Entry)> = fresh
            .iter()
            .zip(&ranges)
            .filter(|(_, r)| !big(r))
            .flat_map(|((entry, _), (a, b))| (a[1]..=b[1]).flat_map(move |y| (a[0]..=b[0]).map(move |x| ((y * width + x) as u32, *entry))))
            .collect();
        run.par_sort_unstable_by_key(|&(cell, _)| cell);
        self.extra.push(Arc::new(run));
        if self.extra.len() > MAX_EXTRA_RUNS {
            let mut merged: Vec<(u32, Entry)> = self.extra.iter().flat_map(|run| run.iter().copied()).collect();
            merged.par_sort_unstable_by_key(|&(cell, _)| cell);
            self.extra = vec![Arc::new(merged)];
        }
    }

    pub(crate) fn admits(&self, (a0, a1): (V2, V2), lo: V2, hi: V2) -> bool {
        let (a, b) = self.range(a0, a1);
        if (b[0] - a[0] + 1) * (b[1] - a[1] + 1) > BIG_ITEM_CELLS {
            return a0.x <= hi.x && a1.x >= lo.x && a0.y <= hi.y && a1.y >= lo.y;
        }
        let (c, d) = self.range(lo, hi);
        a[0] <= d[0] && c[0] <= b[0] && a[1] <= d[1] && c[1] <= b[1]
    }

    pub(crate) fn query(&self, lo: V2, hi: V2) -> Vec<Entry> {
        let (a, b) = self.range(lo, hi);
        let meets = |&&(_, (a, b)): &&(Entry, (V2, V2))| a.x <= hi.x && b.x >= lo.x && a.y <= hi.y && b.y >= lo.y;
        let mut out: Vec<Entry> = self.big.iter().filter(meets).map(|&(entry, _)| entry).collect();
        out.extend(self.fresh.iter().filter(|&&(_, b)| self.admits(b, lo, hi)).map(|&(entry, _)| entry));
        for y in a[1]..=b[1] {
            for x in a[0]..=b[0] {
                let cell = (y * self.dims[0] + x) as usize;
                let grid = &*self.grid;
                out.extend(grid.firsts[grid.first_offsets[cell] as usize..grid.first_offsets[cell + 1] as usize].iter().map(|&packed| (packed & !TRIS, packed & TRIS)));
                out.extend_from_slice(&grid.entries[grid.offsets[cell] as usize..grid.offsets[cell + 1] as usize]);
            }
            let (first, last) = ((y * self.dims[0] + a[0]) as u32, (y * self.dims[0] + b[0]) as u32);
            for run in &self.extra {
                let from = run.partition_point(|&(cell, _)| cell < first);
                out.extend(run[from..].iter().take_while(|&&(cell, _)| cell <= last).map(|&(_, entry)| entry));
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}
