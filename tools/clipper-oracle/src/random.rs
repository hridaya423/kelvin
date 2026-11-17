use kelvin_engine::geom::clipper::{MAX_COORD, Path64, Point64};

use crate::wire::*;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }

    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next_u64() % ((hi - lo) as u64 + 1)) as i64
    }

    pub fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u64) as usize]
    }
}

const SCALES: [i64; 8] = [8, 20, 100, 10_000, 1_000_000, 1_000_000_000, 1_000_000_000_000_000, MAX_COORD / 2];

fn z_for(rng: &mut Rng, mode: u64, i: usize) -> i64 {
    match mode {
        0 => 0,
        1 => i as i64 + 1,
        _ => rng.range(0, 4),
    }
}

/// A random polygon or polyline, often degenerate on purpose.
pub fn shape(rng: &mut Rng, scale: i64, zmode: u64) -> Path64 {
    let n = rng.range(1, 24) as usize;
    let mut p = Path64::new();
    match rng.below(10) {
        0 | 1 => {
            for _ in 0..n.max(3) {
                p.push(Point64::new(rng.range(-scale, scale), rng.range(-scale, scale)));
            }
        }
        2 => {
            let g = rng.range(2, 9);
            let step = (scale / g).max(1);
            for _ in 0..n.max(3) {
                p.push(Point64::new(rng.range(-g, g) * step, rng.range(-g, g) * step));
            }
        }
        3 => {
            let x0 = rng.range(-scale, scale / 2);
            let y0 = rng.range(-scale, scale / 2);
            let w = rng.range(0, scale);
            let h = rng.range(0, scale);
            p = vec![Point64::new(x0, y0), Point64::new(x0 + w, y0), Point64::new(x0 + w, y0 + h), Point64::new(x0, y0 + h)];
            if rng.chance(50) {
                p.reverse();
            }
        }
        4 | 5 => {
            let cx = rng.range(-scale / 2, scale / 2) as f64;
            let cy = rng.range(-scale / 2, scale / 2) as f64;
            let r = (rng.range(1, scale.max(2)) as f64).max(1.0);
            let star = rng.chance(40);
            let m = n.max(3);
            let rot = rng.f64() * 6.283;
            for i in 0..m {
                let a = rot + i as f64 * std::f64::consts::TAU / m as f64;
                let rr = if star && i % 2 == 1 { r * 0.4 } else { r };
                p.push(Point64::new((cx + rr * a.cos()).round() as i64, (cy + rr * a.sin()).round() as i64));
            }
            if rng.chance(50) {
                p.reverse();
            }
        }
        6 => {
            let mut x = rng.range(-scale, scale) / 2;
            let mut y = rng.range(-scale, scale) / 2;
            let step = (scale / 4).max(1);
            for _ in 0..n.max(3) {
                p.push(Point64::new(x, y));
                if rng.chance(50) {
                    x += rng.range(-step, step);
                } else {
                    y += rng.range(-step, step);
                }
            }
        }
        7 => {
            let (dx, dy) = (rng.range(-scale, scale), rng.range(-scale, scale));
            let x0 = rng.range(-scale, scale) / 2;
            let y0 = rng.range(-scale, scale) / 2;
            for _ in 0..n {
                let t = rng.range(-4, 4);
                p.push(Point64::new(x0 + dx / 4 * t, y0 + dy / 4 * t));
            }
        }
        8 => {
            let base = shape(rng, scale, 0);
            for pt in base {
                p.push(pt);
                if rng.chance(30) {
                    p.push(pt);
                }
            }
        }
        _ => {
            for _ in 0..n {
                p.push(Point64::new(rng.range(-scale, scale), rng.range(-scale, scale)));
            }
        }
    }
    for (i, pt) in p.iter_mut().enumerate() {
        pt.x = pt.x.clamp(-MAX_COORD, MAX_COORD);
        pt.y = pt.y.clamp(-MAX_COORD, MAX_COORD);
        pt.z = z_for(rng, zmode, i);
    }
    p
}

fn shapes(rng: &mut Rng, scale: i64, zmode: u64, max: i64) -> Vec<Path64> {
    let n = rng.range(0, max);
    (0..n).map(|_| shape(rng, scale, zmode)).collect()
}

fn put_paths(w: &mut Writer, ps: &[Path64]) {
    w.put_paths(ps);
}

pub fn boolean_case(rng: &mut Rng) -> Vec<i64> {
    let scale = rng.pick(&SCALES);
    let zmode = rng.below(3);
    let mut w = Writer::default();
    w.put(OP_BOOLEAN);
    w.put(rng.range(0, 4));
    w.put(rng.range(0, 3));
    let mut flags = 0;
    if rng.chance(70) {
        flags |= F_PRESERVE;
    }
    if rng.chance(20) {
        flags |= F_REVERSE;
    }
    if rng.chance(50) {
        flags |= F_TREE;
    }
    if rng.chance(50) {
        flags |= F_ZCB;
    }
    w.put(flags);
    w.put(rng.pick(&[64, 64, 0, 3, 8]));
    let subj = shapes(rng, scale, zmode, 5);
    let open = if rng.chance(25) { shapes(rng, scale, zmode, 4) } else { Vec::new() };
    let clip = shapes(rng, scale, zmode, 5);
    put_paths(&mut w, &subj);
    put_paths(&mut w, &open);
    put_paths(&mut w, &clip);
    w.w
}

pub fn offset_case(rng: &mut Rng) -> Vec<i64> {
    let scale = rng.pick(&SCALES[..7]);
    let zmode = rng.below(3);
    let mut w = Writer::default();
    w.put(OP_OFFSET);
    let ng = rng.range(1, 3);
    w.put(ng);
    for _ in 0..ng {
        w.put(rng.range(0, 3));
        let et = rng.range(0, 4);
        w.put(et);
        let mut paths = shapes(rng, scale, zmode, 4);
        if et == 0 && rng.chance(5) {
            paths.push(Path64::new());
        }
        put_paths(&mut w, &paths);
    }
    let unit = (scale as f64 / 10.0).max(1.0);
    let delta = match rng.below(6) {
        0 => rng.f64() - 0.5,
        1 => (rng.f64() * 4.0 - 2.0) * 3.0,
        _ => (rng.f64() * 2.0 - 1.0) * unit * rng.pick(&[0.01, 0.1, 0.5, 1.0, 3.0]),
    };
    let delta = if rng.chance(30) { delta.round() } else { delta };
    let abs = delta.abs().max(1.0);
    let seg = rng.pick(&[6.0, 8.0, 16.0, 32.0, 64.0, 360.0]);
    let arc_tol = match rng.below(5) {
        0 => 0.0,
        1 => abs * (1.0 - (std::f64::consts::PI / seg).cos()),
        2 => abs * 0.01,
        3 => abs * rng.f64() * 0.5,
        _ => abs * 2.0,
    };
    w.put_f(delta);
    w.put_f(rng.pick(&[0.0, 1.0, 1.5, 2.0, 3.0, 10.0]));
    w.put_f(arc_tol);
    let mut flags = 0;
    if rng.chance(30) {
        flags |= F_PRESERVE;
    }
    if rng.chance(20) {
        flags |= F_REVERSE;
    }
    if rng.chance(40) {
        flags |= F_TREE;
    }
    if rng.chance(50) {
        flags |= F_ZCB;
    }
    if rng.chance(10) {
        flags |= F_DELTA_CB;
    }
    w.put(flags);
    w.w
}

pub fn rectclip_case(rng: &mut Rng) -> Vec<i64> {
    let scale = rng.pick(&SCALES);
    let zmode = rng.below(3);
    let mut w = Writer::default();
    w.put(OP_RECTCLIP);
    let l = rng.range(-scale, scale / 2);
    let t = rng.range(-scale, scale / 2);
    let r = if rng.chance(5) { l } else { l + rng.range(0, scale) };
    let b = t + rng.range(0, scale);
    w.put(l);
    w.put(t);
    w.put(r);
    w.put(b);
    w.put(rng.chance(30) as i64);
    let paths = shapes(rng, scale, zmode, 5);
    put_paths(&mut w, &paths);
    w.w
}

pub fn minkowski_case(rng: &mut Rng) -> Vec<i64> {
    let scale = rng.pick(&SCALES[..6]);
    let mut w = Writer::default();
    w.put(OP_MINKOWSKI);
    w.put(rng.chance(50) as i64);
    w.put(rng.chance(60) as i64);
    let mut pattern = shape(rng, (scale / 10).max(2), 0);
    pattern.truncate(8);
    w.put_path(&pattern);
    let zmode = rng.below(3);
    let path = shape(rng, scale, zmode);
    w.put_path(&path);
    w.w
}

pub fn simplify_case(rng: &mut Rng) -> Vec<i64> {
    let scale = rng.pick(&SCALES[..7]);
    let mut w = Writer::default();
    w.put(OP_SIMPLIFY);
    w.put_f(rng.f64() * scale as f64 * rng.pick(&[0.0, 0.001, 0.05, 0.3]));
    w.put(rng.chance(50) as i64);
    let paths = shapes(rng, scale, 1, 4);
    put_paths(&mut w, &paths);
    w.w
}

fn shape_d(rng: &mut Rng, scale: f64) -> Vec<(f64, f64, i64)> {
    let base = shape(rng, 1_000_000, 1);
    let frac = rng.chance(70);
    base.iter()
        .map(|p| {
            let (mut x, mut y) = (p.x as f64 / 1e6 * scale, p.y as f64 / 1e6 * scale);
            if frac {
                x += rng.f64() * 0.01;
                y -= rng.f64() * 0.01;
            }
            (x, y, p.z)
        })
        .collect()
}

fn put_paths_d(w: &mut Writer, rng: &mut Rng, scale: f64, max: i64) {
    let n = rng.range(0, max);
    w.put(n);
    for _ in 0..n {
        let p = shape_d(rng, scale);
        w.put(p.len() as i64);
        for (x, y, z) in p {
            w.put_f(x);
            w.put_f(y);
            w.put(z);
        }
    }
}

pub fn boolean_d_case(rng: &mut Rng) -> Vec<i64> {
    let scale = rng.pick(&[1.0, 10.0, 1000.0, 1e6, 1e12, 1e20]);
    let mut w = Writer::default();
    w.put(OP_BOOLEAN_D);
    w.put(rng.range(0, 4));
    w.put(rng.range(0, 3));
    w.put(if rng.chance(3) { rng.pick(&[9, -9, 12]) } else { rng.range(-2, 8) });
    let mut flags = 0;
    if rng.chance(70) {
        flags |= F_PRESERVE;
    }
    if rng.chance(20) {
        flags |= F_REVERSE;
    }
    if rng.chance(50) {
        flags |= F_TREE;
    }
    if rng.chance(50) {
        flags |= F_ZCB;
    }
    w.put(flags);
    put_paths_d(&mut w, rng, scale, 4);
    let open = if rng.chance(25) { 3 } else { 0 };
    put_paths_d(&mut w, rng, scale, open);
    put_paths_d(&mut w, rng, scale, 4);
    w.w
}

pub fn inflate_d_case(rng: &mut Rng) -> Vec<i64> {
    let scale = rng.pick(&[1.0, 10.0, 1000.0, 1e5]);
    let mut w = Writer::default();
    w.put(OP_INFLATE_D);
    put_paths_d(&mut w, rng, scale, 3);
    w.put_f(if rng.chance(5) { 0.0 } else { (rng.f64() * 2.0 - 1.0) * scale * 0.2 });
    w.put(rng.range(0, 3));
    w.put(rng.range(0, 4));
    w.put_f(rng.pick(&[0.0, 2.0, 4.0]));
    w.put(if rng.chance(3) { 9 } else { rng.range(0, 4) });
    w.put_f(rng.pick(&[0.0, 0.0, 0.01, 0.1]) * scale);
    w.w
}

pub fn sort_case(rng: &mut Rng) -> Vec<i64> {
    let mut w = Writer::default();
    w.put(OP_SORT);
    let n = rng.pick(&[0, 1, 2, 5, 31, 32, 33, 40, 41, 100, 500, 3000]) as i64;
    let n = if rng.chance(50) { rng.range(0, n) } else { n };
    let keys = rng.pick(&[1, 2, 3, 10, 1000]);
    w.put(n);
    let mode = rng.below(4);
    for i in 0..n {
        let (y, x) = match mode {
            0 => (i / 3, i % 2),
            1 => (-i / 4, -(i % 3)),
            _ => (rng.range(0, keys), rng.range(0, keys)),
        };
        w.put(y);
        w.put(x);
    }
    w.w
}

pub fn random_case(rng: &mut Rng) -> (&'static str, Vec<i64>) {
    match rng.below(100) {
        0..45 => ("boolean", boolean_case(rng)),
        45..75 => ("offset", offset_case(rng)),
        75..83 => ("rectclip", rectclip_case(rng)),
        83..87 => ("minkowski", minkowski_case(rng)),
        87..90 => ("simplify", simplify_case(rng)),
        90..95 => ("boolean_d", boolean_d_case(rng)),
        95..98 => ("inflate_d", inflate_d_case(rng)),
        _ => ("sort", sort_case(rng)),
    }
}
