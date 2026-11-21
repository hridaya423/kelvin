// Port of KiCad 10.0.8 thirdparty/potrace/src/trace.cpp (stages 4 and 5: smoothing, corner analysis and curve optimization).

use super::trace::{cyclic, ddenom, dpara, interval, mod_n, sign_f};
use super::{DPoint, PrivCurve, PrivPath, Tag};

const COS179: f64 = -0.999847695156;

fn cprod(p0: DPoint, p1: DPoint, p2: DPoint, p3: DPoint) -> f64 {
    let (x1, y1, x2, y2) = (p1.x - p0.x, p1.y - p0.y, p3.x - p2.x, p3.y - p2.y);
    x1 * y2 - x2 * y1
}

fn iprod(p0: DPoint, p1: DPoint, p2: DPoint) -> f64 {
    let (x1, y1, x2, y2) = (p1.x - p0.x, p1.y - p0.y, p2.x - p0.x, p2.y - p0.y);
    x1 * x2 + y1 * y2
}

fn iprod1(p0: DPoint, p1: DPoint, p2: DPoint, p3: DPoint) -> f64 {
    let (x1, y1, x2, y2) = (p1.x - p0.x, p1.y - p0.y, p3.x - p2.x, p3.y - p2.y);
    x1 * x2 + y1 * y2
}

fn ddist(p: DPoint, q: DPoint) -> f64 {
    ((p.x - q.x) * (p.x - q.x) + (p.y - q.y) * (p.y - q.y)).sqrt()
}

fn bezier(t: f64, p0: DPoint, p1: DPoint, p2: DPoint, p3: DPoint) -> DPoint {
    let s = 1.0 - t;
    DPoint {
        x: s * s * s * p0.x + 3.0 * (s * s * t) * p1.x + 3.0 * (t * t * s) * p2.x + t * t * t * p3.x,
        y: s * s * s * p0.y + 3.0 * (s * s * t) * p1.y + 3.0 * (t * t * s) * p2.y + t * t * t * p3.y,
    }
}

fn tangent(p0: DPoint, p1: DPoint, p2: DPoint, p3: DPoint, q0: DPoint, q1: DPoint) -> f64 {
    let a_ = cprod(p0, p1, q0, q1);
    let b_ = cprod(p1, p2, q0, q1);
    let c_ = cprod(p2, p3, q0, q1);
    let a = a_ - 2.0 * b_ + c_;
    let b = -2.0 * a_ + 2.0 * b_;
    let c = a_;
    let d = b * b - 4.0 * a * c;
    if a == 0.0 || d < 0.0 {
        return -1.0;
    }
    let s = d.sqrt();
    let r1 = (-b + s) / (2.0 * a);
    let r2 = (-b - s) / (2.0 * a);
    if (0.0..=1.0).contains(&r1) {
        r1
    } else if (0.0..=1.0).contains(&r2) {
        r2
    } else {
        -1.0
    }
}

pub(super) fn reverse(curve: &mut PrivCurve) {
    curve.vertex.reverse();
}

pub(super) fn smooth(curve: &mut PrivCurve, alphamax: f64) {
    let m = curve.n() as i32;
    for i in 0..m {
        let j = mod_n(i + 1, m) as usize;
        let k = mod_n(i + 2, m) as usize;
        let iu = i as usize;
        let p4 = interval(0.5, curve.vertex[k], curve.vertex[j]);
        let denom = ddenom(curve.vertex[iu], curve.vertex[k]);
        let mut alpha;
        if denom != 0.0 {
            let mut dd = dpara(curve.vertex[iu], curve.vertex[j], curve.vertex[k]) / denom;
            dd = dd.abs();
            alpha = if dd > 1.0 { 1.0 - 1.0 / dd } else { 0.0 };
            alpha /= 0.75;
        } else {
            alpha = 4.0 / 3.0;
        }
        curve.alpha0[j] = alpha;
        if alpha >= alphamax {
            curve.tag[j] = Some(Tag::Corner);
            curve.c[j][1] = curve.vertex[j];
            curve.c[j][2] = p4;
        } else {
            if alpha < 0.55 {
                alpha = 0.55;
            } else if alpha > 1.0 {
                alpha = 1.0;
            }
            let p2 = interval(0.5 + 0.5 * alpha, curve.vertex[iu], curve.vertex[j]);
            let p3 = interval(0.5 + 0.5 * alpha, curve.vertex[k], curve.vertex[j]);
            curve.tag[j] = Some(Tag::Curveto);
            curve.c[j][0] = p2;
            curve.c[j][1] = p3;
            curve.c[j][2] = p4;
        }
        curve.alpha[j] = alpha;
        curve.beta[j] = 0.5;
    }
}

#[derive(Clone, Copy, Default)]
struct Opti {
    pen: f64,
    c: [DPoint; 2],
    t: f64,
    s: f64,
    alpha: f64,
}

fn opti_penalty(curve: &PrivCurve, i: i32, j: i32, opttolerance: f64, convc: &[i32], areac: &[f64]) -> Option<Opti> {
    let m = curve.n() as i32;
    if i == j {
        return None;
    }
    let mut k = i;
    let i1 = mod_n(i + 1, m);
    let mut k1 = mod_n(k + 1, m);
    let conv = convc[k1 as usize];
    if conv == 0 {
        return None;
    }
    let vertex = &curve.vertex;
    let d = ddist(vertex[i as usize], vertex[i1 as usize]);
    k = k1;
    while k != j {
        k1 = mod_n(k + 1, m);
        let k2 = mod_n(k + 2, m);
        if convc[k1 as usize] != conv {
            return None;
        }
        if sign_f(cprod(vertex[i as usize], vertex[i1 as usize], vertex[k1 as usize], vertex[k2 as usize])) != conv {
            return None;
        }
        if iprod1(vertex[i as usize], vertex[i1 as usize], vertex[k1 as usize], vertex[k2 as usize]) < d * ddist(vertex[k1 as usize], vertex[k2 as usize]) * COS179 {
            return None;
        }
        k = k1;
    }
    let p0 = curve.c[mod_n(i, m) as usize][2];
    let mut p1 = vertex[mod_n(i + 1, m) as usize];
    let mut p2 = vertex[mod_n(j, m) as usize];
    let p3 = curve.c[mod_n(j, m) as usize][2];
    let mut area = areac[j as usize] - areac[i as usize];
    area -= dpara(vertex[0], curve.c[i as usize][2], curve.c[j as usize][2]) / 2.0;
    if i >= j {
        area += areac[m as usize];
    }
    let a1 = dpara(p0, p1, p2);
    let a2 = dpara(p0, p1, p3);
    let a3 = dpara(p0, p2, p3);
    let a4 = a1 + a3 - a2;
    if a2 == a1 {
        return None;
    }
    let t = a3 / (a3 - a4);
    let s = a2 / (a2 - a1);
    let a = a2 * t / 2.0;
    if a == 0.0 {
        return None;
    }
    let r = area / a;
    let alpha = 2.0 - (4.0 - r / 0.3).sqrt();
    let mut res = Opti { c: [interval(t * alpha, p0, p1), interval(s * alpha, p3, p2)], alpha, t, s, pen: 0.0 };
    p1 = res.c[0];
    p2 = res.c[1];
    res.pen = 0.0;
    k = mod_n(i + 1, m);
    while k != j {
        k1 = mod_n(k + 1, m);
        let t = tangent(p0, p1, p2, p3, vertex[k as usize], vertex[k1 as usize]);
        if t < -0.5 {
            return None;
        }
        let pt = bezier(t, p0, p1, p2, p3);
        let d = ddist(vertex[k as usize], vertex[k1 as usize]);
        if d == 0.0 {
            return None;
        }
        let d1 = dpara(vertex[k as usize], vertex[k1 as usize], pt) / d;
        if d1.abs() > opttolerance {
            return None;
        }
        if iprod(vertex[k as usize], vertex[k1 as usize], pt) < 0.0 || iprod(vertex[k1 as usize], vertex[k as usize], pt) < 0.0 {
            return None;
        }
        res.pen += d1 * d1;
        k = k1;
    }
    k = i;
    while k != j {
        k1 = mod_n(k + 1, m);
        let t = tangent(p0, p1, p2, p3, curve.c[k as usize][2], curve.c[k1 as usize][2]);
        if t < -0.5 {
            return None;
        }
        let pt = bezier(t, p0, p1, p2, p3);
        let d = ddist(curve.c[k as usize][2], curve.c[k1 as usize][2]);
        if d == 0.0 {
            return None;
        }
        let mut d1 = dpara(curve.c[k as usize][2], curve.c[k1 as usize][2], pt) / d;
        let mut d2 = dpara(curve.c[k as usize][2], curve.c[k1 as usize][2], vertex[k1 as usize]) / d;
        d2 *= 0.75 * curve.alpha[k1 as usize];
        if d2 < 0.0 {
            d1 = -d1;
            d2 = -d2;
        }
        if d1 < d2 - opttolerance {
            return None;
        }
        if d1 < d2 {
            res.pen += (d1 - d2) * (d1 - d2);
        }
        k = k1;
    }
    Some(res)
}

pub(super) fn opticurve(pp: &mut PrivPath, opttolerance: f64) {
    let m = pp.curve.n() as i32;
    let mu = m as usize;
    let mut pt = vec![0i32; mu + 1];
    let mut pen = vec![0.0f64; mu + 1];
    let mut len = vec![0i32; mu + 1];
    let mut opt = vec![Opti::default(); mu + 1];
    let mut convc = vec![0i32; mu];
    let mut areac = vec![0.0f64; mu + 1];
    let curve = &pp.curve;
    for i in 0..m {
        convc[i as usize] = if curve.tag[i as usize] == Some(Tag::Curveto) {
            sign_f(dpara(curve.vertex[mod_n(i - 1, m) as usize], curve.vertex[i as usize], curve.vertex[mod_n(i + 1, m) as usize]))
        } else {
            0
        };
    }
    let mut area = 0.0;
    areac[0] = 0.0;
    let p0 = curve.vertex[0];
    for i in 0..m {
        let i1 = mod_n(i + 1, m) as usize;
        if curve.tag[i1] == Some(Tag::Curveto) {
            let alpha = curve.alpha[i1];
            area += 0.3 * alpha * (4.0 - alpha) * dpara(curve.c[i as usize][2], curve.vertex[i1], curve.c[i1][2]) / 2.0;
            area += dpara(p0, curve.c[i as usize][2], curve.c[i1][2]) / 2.0;
        }
        areac[(i + 1) as usize] = area;
    }
    pt[0] = -1;
    pen[0] = 0.0;
    len[0] = 0;
    for j in 1..=m {
        let ju = j as usize;
        pt[ju] = j - 1;
        pen[ju] = pen[ju - 1];
        len[ju] = len[ju - 1] + 1;
        let mut i = j - 2;
        while i >= 0 {
            let Some(o) = opti_penalty(curve, i, mod_n(j, m), opttolerance, &convc, &areac) else { break };
            let iu = i as usize;
            if len[ju] > len[iu] + 1 || (len[ju] == len[iu] + 1 && pen[ju] > pen[iu] + o.pen) {
                pt[ju] = i;
                pen[ju] = pen[iu] + o.pen;
                len[ju] = len[iu] + 1;
                opt[ju] = o;
            }
            i -= 1;
        }
    }
    let om = len[mu] as usize;
    let mut ocurve = PrivCurve::new(om);
    let mut s = vec![0.0f64; om];
    let mut t = vec![0.0f64; om];
    let mut j = m;
    for i in (0..om).rev() {
        let jm = mod_n(j, m) as usize;
        if pt[j as usize] == j - 1 {
            ocurve.tag[i] = curve.tag[jm];
            ocurve.c[i] = curve.c[jm];
            ocurve.vertex[i] = curve.vertex[jm];
            ocurve.alpha[i] = curve.alpha[jm];
            ocurve.alpha0[i] = curve.alpha0[jm];
            ocurve.beta[i] = curve.beta[jm];
            s[i] = 1.0;
            t[i] = 1.0;
        } else {
            let o = opt[j as usize];
            ocurve.tag[i] = Some(Tag::Curveto);
            ocurve.c[i][0] = o.c[0];
            ocurve.c[i][1] = o.c[1];
            ocurve.c[i][2] = curve.c[jm][2];
            ocurve.vertex[i] = interval(o.s, curve.c[jm][2], curve.vertex[jm]);
            ocurve.alpha[i] = o.alpha;
            ocurve.alpha0[i] = o.alpha;
            s[i] = o.s;
            t[i] = o.t;
        }
        j = pt[j as usize];
    }
    for i in 0..om {
        let i1 = mod_n(i as i32 + 1, om as i32) as usize;
        ocurve.beta[i] = s[i] / (s[i] + t[i1]);
    }
    pp.ocurve = ocurve;
}
