use kelvin_engine::geom::V2;

use crate::encode::{GpuPrim, GpuTri, KIND_ARC, KIND_DISC, KIND_EDGE, KIND_RECT, KIND_SEGMENT};

fn point(p: [i32; 2]) -> [f64; 2] {
    [f64::from(p[0]), f64::from(p[1])]
}

fn distance_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Whether the angle of `p` about `c` lies on the arc from `s` to `e` in the direction of increasing angle.
fn on_sweep(p: [f64; 2], c: [f64; 2], s: [f64; 2], e: [f64; 2]) -> bool {
    let angle = |q: [f64; 2]| (q[1] - c[1]).atan2(q[0] - c[0]);
    let turn = |from: f64, to: f64| (to - from).rem_euclid(std::f64::consts::TAU);
    let sweep = turn(angle(s), angle(e));
    sweep == 0.0 || turn(angle(s), angle(p)) <= sweep
}

/// Whether `at` lies within `slop` of the primitive's covered area.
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
            let (cos, sin) = (f64::from(prim.f0), f64::from(prim.f1));
            let local = [dx * cos + dy * sin, -dx * sin + dy * cos];
            local[0].abs() <= f64::from(prim.p1[0]) + slop && local[1].abs() <= f64::from(prim.p1[1]) + slop
        }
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

/// The box that holds both boxes.
pub(crate) fn join((a0, a1): (V2, V2), (b0, b1): (V2, V2)) -> (V2, V2) {
    (V2::new(a0.x.min(b0.x), a0.y.min(b0.y)), V2::new(a1.x.max(b1.x), a1.y.max(b1.y)))
}

/// The box that the primitive covers.
pub(crate) fn prim_bounds(prim: &GpuPrim) -> (V2, V2) {
    let grow = |a: [i32; 2], b: [i32; 2], r: i32| {
        (V2::new(a[0].min(b[0]).saturating_sub(r), a[1].min(b[1]).saturating_sub(r)), V2::new(a[0].max(b[0]).saturating_add(r), a[1].max(b[1]).saturating_add(r)))
    };
    match prim.kind & 0xFF {
        KIND_SEGMENT => grow(prim.p0, prim.p1, prim.i0 / 2),
        KIND_DISC => grow(prim.p0, prim.p0, prim.i0),
        KIND_ARC => grow(prim.p2, prim.p2, prim.i1 + prim.i0 / 2),
        KIND_RECT => {
            let (cos, sin) = (f64::from(prim.f0).abs(), f64::from(prim.f1).abs());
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

/// The distance from `at` to the area that the primitive covers: 0 inside it.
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
            let (cos, sin) = (f64::from(prim.f0), f64::from(prim.f1));
            let local = [dx * cos + dy * sin, -dx * sin + dy * cos];
            let outside = [(local[0].abs() - f64::from(prim.p1[0])).max(0.0), (local[1].abs() - f64::from(prim.p1[1])).max(0.0)];
            outside[0].hypot(outside[1])
        }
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

/// One entry of the hit index: a handle and the number of one chunk of its primitives or triangles.
pub(crate) type Entry = (u32, u32);

/// A uniform grid over the boxes of the chunks of a scene's handles, so that a point query tests only the primitives
/// that lie near it, also inside a large zone fill. Entries can be stale after a handle changes; the exact test of the
/// primitives decides.
pub(crate) struct HitIndex {
    origin: [i64; 2],
    cell: i64,
    dims: [i64; 2],
    cells: Vec<Vec<Entry>>,
    /// The entries whose boxes span more than `BIG_ITEM_CELLS` cells, with their boxes.
    big: Vec<(Entry, (V2, V2))>,
    built: usize,
    added: usize,
}

impl HitIndex {
    pub(crate) fn build(boxes: Vec<(Entry, (V2, V2))>) -> HitIndex {
        let (lo, hi) = boxes.iter().map(|&(_, b)| b).reduce(join).unwrap_or((V2::ZERO, V2::ZERO));
        let span = (i64::from(hi.x) - i64::from(lo.x)).max(i64::from(hi.y) - i64::from(lo.y)).max(1);
        let side = ((boxes.len() as f64).sqrt().ceil() as i64).clamp(1, MAX_CELLS_PER_SIDE);
        let cell = (span / side).max(1) + 1;
        let dims = [(i64::from(hi.x) - i64::from(lo.x)) / cell + 1, (i64::from(hi.y) - i64::from(lo.y)) / cell + 1];
        let cells = vec![Vec::new(); (dims[0] * dims[1]) as usize];
        let mut index = HitIndex { origin: [i64::from(lo.x), i64::from(lo.y)], cell, dims, cells, big: Vec::new(), built: boxes.len(), added: 0 };
        for (entry, b) in boxes {
            index.place(entry, b);
        }
        let placed: usize = index.cells.iter().map(Vec::len).sum();
        let big_tris = index.big.iter().filter(|e| e.0.1 >> 31 == 1).count();
        eprintln!("kelvin-timing: index {} entries, {} placed, {} big ({} of triangles), cell {} nm, dims {:?}", index.built, placed, index.big.len(), big_tris, index.cell, index.dims);
        index
    }

    fn range(&self, lo: V2, hi: V2) -> ([i64; 2], [i64; 2]) {
        let at = |v: i32, axis: usize| ((i64::from(v) - self.origin[axis]) / self.cell).clamp(0, self.dims[axis] - 1);
        ([at(lo.x, 0), at(lo.y, 1)], [at(hi.x, 0), at(hi.y, 1)])
    }

    /// Adds a box after the build; false once the added boxes outnumber the built ones, so that the caller builds the
    /// index again without the stale entries.
    pub(crate) fn add(&mut self, entry: Entry, b: (V2, V2)) -> bool {
        self.place(entry, b);
        self.added += 1;
        self.added <= self.built.max(1024)
    }

    fn place(&mut self, entry: Entry, (lo, hi): (V2, V2)) {
        let (a, b) = self.range(lo, hi);
        if (b[0] - a[0] + 1) * (b[1] - a[1] + 1) > BIG_ITEM_CELLS {
            self.big.push((entry, (lo, hi)));
            return;
        }
        for y in a[1]..=b[1] {
            for x in a[0]..=b[0] {
                self.cells[(y * self.dims[0] + x) as usize].push(entry);
            }
        }
    }

    /// The entries whose boxes may meet `lo`..`hi`, each once, in order.
    pub(crate) fn query(&self, lo: V2, hi: V2) -> Vec<Entry> {
        let (a, b) = self.range(lo, hi);
        let meets = |&&(_, (a, b)): &&(Entry, (V2, V2))| a.x <= hi.x && b.x >= lo.x && a.y <= hi.y && b.y >= lo.y;
        let mut out: Vec<Entry> = self.big.iter().filter(meets).map(|&(entry, _)| entry).collect();
        for y in a[1]..=b[1] {
            for x in a[0]..=b[0] {
                out.extend_from_slice(&self.cells[(y * self.dims[0] + x) as usize]);
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}
