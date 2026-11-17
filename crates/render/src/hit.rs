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
