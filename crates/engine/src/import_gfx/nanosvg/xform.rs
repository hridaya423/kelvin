// Port of KiCad 10.0.8 thirdparty/nanosvg/nanosvg.cpp (nsvg__xform*, nsvg__evalBezier, nsvg__curveBounds).

pub(super) type Xform = [f32; 6];

pub(super) const IDENTITY: Xform = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

pub(super) fn set_translation(tx: f32, ty: f32) -> Xform {
    [1.0, 0.0, 0.0, 1.0, tx, ty]
}

pub(super) fn set_scale(sx: f32, sy: f32) -> Xform {
    [sx, 0.0, 0.0, sy, 0.0, 0.0]
}

pub(super) fn set_skew_x(a: f32) -> Xform {
    [1.0, 0.0, a.tan(), 1.0, 0.0, 0.0]
}

pub(super) fn set_skew_y(a: f32) -> Xform {
    [1.0, a.tan(), 0.0, 1.0, 0.0, 0.0]
}

pub(super) fn set_rotation(a: f32) -> Xform {
    let (cs, sn) = (a.cos(), a.sin());
    [cs, sn, -sn, cs, 0.0, 0.0]
}

pub(super) fn multiply(t: &mut Xform, s: &Xform) {
    let t0 = t[0] * s[0] + t[1] * s[2];
    let t2 = t[2] * s[0] + t[3] * s[2];
    let t4 = t[4] * s[0] + t[5] * s[2] + s[4];
    t[1] = t[0] * s[1] + t[1] * s[3];
    t[3] = t[2] * s[1] + t[3] * s[3];
    t[5] = t[4] * s[1] + t[5] * s[3] + s[5];
    t[0] = t0;
    t[2] = t2;
    t[4] = t4;
}

pub(super) fn premultiply(t: &mut Xform, s: &Xform) {
    let mut s2 = *s;
    multiply(&mut s2, t);
    *t = s2;
}

pub(super) fn point(x: f32, y: f32, t: &Xform) -> (f32, f32) {
    (x * t[0] + y * t[2] + t[4], x * t[1] + y * t[3] + t[5])
}

pub(super) fn vec(x: f32, y: f32, t: &Xform) -> (f32, f32) {
    (x * t[0] + y * t[2], x * t[1] + y * t[3])
}

const EPSILON: f64 = 1e-12;

fn pt_in_bounds(pt: (f32, f32), bounds: &[f32; 4]) -> bool {
    pt.0 >= bounds[0] && pt.0 <= bounds[2] && pt.1 >= bounds[1] && pt.1 <= bounds[3]
}

fn eval_bezier(t: f64, p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
    let it = 1.0 - t;
    it * it * it * p0 + 3.0 * it * it * t * p1 + 3.0 * it * t * t * p2 + t * t * t * p3
}

pub(super) fn curve_bounds(curve: &[f32]) -> [f32; 4] {
    let (v0, v1, v2, v3) = ([curve[0], curve[1]], [curve[2], curve[3]], [curve[4], curve[5]], [curve[6], curve[7]]);
    let mut bounds = [v0[0].min(v3[0]), v0[1].min(v3[1]), v0[0].max(v3[0]), v0[1].max(v3[1])];
    if pt_in_bounds((v1[0], v1[1]), &bounds) && pt_in_bounds((v2[0], v2[1]), &bounds) {
        return bounds;
    }
    for i in 0..2 {
        let (p0, p1, p2, p3) = (f64::from(v0[i]), f64::from(v1[i]), f64::from(v2[i]), f64::from(v3[i]));
        let a = -3.0 * p0 + 9.0 * p1 - 9.0 * p2 + 3.0 * p3;
        let b = 6.0 * p0 - 12.0 * p1 + 6.0 * p2;
        let c = 3.0 * p1 - 3.0 * p0;
        let mut roots = Vec::new();
        if a.abs() < EPSILON {
            if b.abs() > EPSILON {
                let t = -c / b;
                if t > EPSILON && t < 1.0 - EPSILON {
                    roots.push(t);
                }
            }
        } else {
            let b2ac = b * b - 4.0 * c * a;
            if b2ac > EPSILON {
                for sign in [1.0, -1.0] {
                    let t = (-b + sign * b2ac.sqrt()) / (2.0 * a);
                    if t > EPSILON && t < 1.0 - EPSILON {
                        roots.push(t);
                    }
                }
            }
        }
        for t in roots {
            let v = eval_bezier(t, p0, p1, p2, p3) as f32;
            bounds[i] = bounds[i].min(v);
            bounds[2 + i] = bounds[2 + i].max(v);
        }
    }
    bounds
}
