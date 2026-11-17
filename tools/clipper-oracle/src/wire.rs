use std::time::Instant;

use kelvin_engine::geom::clipper::*;

unsafe extern "C" {
    fn oracle_run(input: *const i64, output: *mut *const i64) -> i64;
}

pub const OP_BOOLEAN: i64 = 1;
pub const OP_OFFSET: i64 = 2;
pub const OP_RECTCLIP: i64 = 3;
pub const OP_MINKOWSKI: i64 = 4;
pub const OP_SIMPLIFY: i64 = 5;
pub const OP_BOOLEAN_D: i64 = 6;
pub const OP_INFLATE_D: i64 = 7;
pub const OP_SORT: i64 = 8;

pub const F_PRESERVE: i64 = 1;
pub const F_REVERSE: i64 = 2;
pub const F_TREE: i64 = 4;
pub const F_ZCB: i64 = 8;
pub const F_DELTA_CB: i64 = 16;

/// Output of one case: elapsed nanoseconds and the result words that both sides must agree on.
pub struct Outcome {
    pub ns: i64,
    pub words: Vec<i64>,
}

pub fn run_cpp(input: &[i64]) -> Outcome {
    let mut out: *const i64 = std::ptr::null();
    let len = unsafe { oracle_run(input.as_ptr(), &mut out) };
    assert!(len > 0, "oracle rejected the input");
    let words = unsafe { std::slice::from_raw_parts(out, len as usize) }.to_vec();
    Outcome { ns: words[0], words: words[1..].to_vec() }
}

#[derive(Default)]
pub struct Writer {
    pub w: Vec<i64>,
}

impl Writer {
    pub fn put(&mut self, v: i64) {
        self.w.push(v);
    }

    pub fn put_f(&mut self, v: f64) {
        self.w.push(v.to_bits() as i64);
    }

    pub fn put_path(&mut self, p: &[Point64]) {
        self.put(p.len() as i64);
        for pt in p {
            self.put(pt.x);
            self.put(pt.y);
            self.put(pt.z);
        }
    }

    pub fn put_paths(&mut self, ps: &[Path64]) {
        self.put(ps.len() as i64);
        for p in ps {
            self.put_path(p);
        }
    }

    pub fn put_path_d(&mut self, p: &[PointD]) {
        self.put(p.len() as i64);
        for pt in p {
            self.put_f(pt.x);
            self.put_f(pt.y);
            self.put(pt.z);
        }
    }

    pub fn put_paths_d(&mut self, ps: &[PathD]) {
        self.put(ps.len() as i64);
        for p in ps {
            self.put_path_d(p);
        }
    }

    fn put_tree(&mut self, tree: &PolyTree64, idx: usize) {
        self.put_path(tree.polygon(idx));
        self.put(tree.count(idx) as i64);
        for &c in tree.childs(idx) {
            self.put_tree(tree, c);
        }
    }

    fn put_tree_d(&mut self, tree: &PolyTreeD, idx: usize) {
        self.put_path_d(tree.polygon(idx));
        self.put(tree.count(idx) as i64);
        for &c in tree.childs(idx) {
            self.put_tree_d(tree, c);
        }
    }
}

struct Reader<'a> {
    w: &'a [i64],
    i: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> i64 {
        self.i += 1;
        self.w[self.i - 1]
    }

    fn next_f(&mut self) -> f64 {
        f64::from_bits(self.next() as u64)
    }

    fn path(&mut self) -> Path64 {
        let n = self.next();
        (0..n)
            .map(|_| {
                let (x, y, z) = (self.next(), self.next(), self.next());
                Point64::new_z(x, y, z)
            })
            .collect()
    }

    fn paths(&mut self) -> Paths64 {
        let n = self.next();
        (0..n).map(|_| self.path()).collect()
    }

    fn paths_d(&mut self) -> PathsD {
        let n = self.next();
        (0..n)
            .map(|_| {
                let m = self.next();
                (0..m)
                    .map(|_| {
                        let (x, y, z) = (self.next_f(), self.next_f(), self.next());
                        PointD::new_z(x, y, z)
                    })
                    .collect()
            })
            .collect()
    }
}

fn clip_type(v: i64) -> ClipType {
    [ClipType::NoClip, ClipType::Intersection, ClipType::Union, ClipType::Difference, ClipType::Xor][v as usize]
}

fn fill_rule(v: i64) -> FillRule {
    [FillRule::EvenOdd, FillRule::NonZero, FillRule::Positive, FillRule::Negative][v as usize]
}

pub fn join_type(v: i64) -> JoinType {
    [JoinType::Square, JoinType::Bevel, JoinType::Round, JoinType::Miter][v as usize]
}

pub fn end_type(v: i64) -> EndType {
    [EndType::Polygon, EndType::Joined, EndType::Butt, EndType::Square, EndType::Round][v as usize]
}

struct ZHash {
    count: u64,
}

impl ZHash {
    fn hash(&mut self, a: i64, b: i64, c: i64, d: i64, x: i64, y: i64, z: &mut i64) {
        self.count += 1;
        let h = (a as u64)
            .wrapping_mul(3)
            .wrapping_add((b as u64).wrapping_mul(5))
            .wrapping_add((c as u64).wrapping_mul(7))
            .wrapping_add((d as u64).wrapping_mul(11))
            .wrapping_add((x as u64).wrapping_mul(13))
            .wrapping_add((y as u64).wrapping_mul(17))
            .wrapping_add((*z as u64).wrapping_mul(19))
            .wrapping_add(self.count.wrapping_mul(1000003));
        *z = (h & 0xFFFF_FFFF_FFFF) as i64;
    }
}

fn bits(d: f64) -> i64 {
    d.to_bits() as i64
}

fn run_boolean(r: &mut Reader, out: &mut Writer) -> i64 {
    let ct = clip_type(r.next());
    let fr = fill_rule(r.next());
    let flags = r.next();
    let pip = r.next();
    let subj = r.paths();
    let open_subj = r.paths();
    let clip = r.paths();

    let zh = std::cell::RefCell::new(ZHash { count: 0 });
    let t0 = Instant::now();
    let mut c = Clipper64::new();
    c.set_preserve_collinear(flags & F_PRESERVE != 0);
    c.set_reverse_solution(flags & F_REVERSE != 0);
    c.set_pip_index_threshold(pip as usize);
    if flags & F_ZCB != 0 {
        c.set_z_callback(Some(Box::new(|e1b: &Point64, e1t: &Point64, e2b: &Point64, e2t: &Point64, pt: &mut Point64| {
            zh.borrow_mut().hash(e1b.z, e1t.z, e2b.z, e2t.z, pt.x, pt.y, &mut pt.z);
        })));
    }
    c.add_subject(&subj);
    c.add_open_subject(&open_subj);
    c.add_clip(&clip);
    let mut open = Paths64::new();
    let mut tree = PolyTree64::new();
    let mut closed = Paths64::new();
    let ok = if flags & F_TREE != 0 {
        c.execute_tree(ct, fr, &mut tree, &mut open)
    } else {
        c.execute(ct, fr, &mut closed, &mut open)
    };
    let ns = t0.elapsed().as_nanos() as i64;
    drop(c);

    out.put(ok as i64);
    if flags & F_TREE != 0 {
        out.put_tree(&tree, PolyTree64::ROOT);
    } else {
        out.put_paths(&closed);
    }
    out.put_paths(&open);
    out.put(zh.borrow().count as i64);
    ns
}

fn run_offset(r: &mut Reader, out: &mut Writer) -> i64 {
    let ng = r.next();
    let groups: Vec<(JoinType, EndType, Paths64)> =
        (0..ng).map(|_| (join_type(r.next()), end_type(r.next()), r.paths())).collect();
    let delta = r.next_f();
    let miter = r.next_f();
    let arc_tol = r.next_f();
    let flags = r.next();

    let zh = std::cell::RefCell::new(ZHash { count: 0 });
    let t0 = Instant::now();
    let mut co = ClipperOffset::new(miter, arc_tol, flags & F_PRESERVE != 0, flags & F_REVERSE != 0);
    for (jt, et, paths) in &groups {
        co.add_paths(paths, *jt, *et);
    }
    if flags & F_ZCB != 0 {
        co.set_z_callback(Some(Box::new(|e1b: &Point64, e1t: &Point64, e2b: &Point64, e2t: &Point64, pt: &mut Point64| {
            zh.borrow_mut().hash(e1b.z, e1t.z, e2b.z, e2t.z, pt.x, pt.y, &mut pt.z);
        })));
    }
    if flags & F_DELTA_CB != 0 {
        let base = delta;
        co.set_delta_callback(Some(Box::new(move |path: &Path64, _norms: &PathD, j: usize, k: usize| {
            let m = ((path[j].x ^ path[k].y) & 3) + ((j + k) % 2) as i64;
            base * (0.5 + 0.25 * m as f64)
        })));
    }
    let mut tree = PolyTree64::new();
    let mut sol = Paths64::new();
    if flags & F_TREE != 0 {
        co.execute_tree(delta, &mut tree);
    } else {
        co.execute(delta, &mut sol);
    }
    let ns = t0.elapsed().as_nanos() as i64;
    drop(co);

    if flags & F_TREE != 0 {
        out.put_tree(&tree, PolyTree64::ROOT);
    } else {
        out.put_paths(&sol);
    }
    out.put(zh.borrow().count as i64);
    ns
}

fn run_rectclip(r: &mut Reader, out: &mut Writer) -> i64 {
    let rect = Rect64::new(r.next(), r.next(), r.next(), r.next());
    let lines = r.next();
    let paths = r.paths();
    let t0 = Instant::now();
    let sol = if lines != 0 { rect_clip_lines(&rect, &paths) } else { rect_clip(&rect, &paths) };
    let ns = t0.elapsed().as_nanos() as i64;
    out.put_paths(&sol);
    ns
}

fn run_minkowski(r: &mut Reader, out: &mut Writer) -> i64 {
    let sum = r.next();
    let closed = r.next() != 0;
    let pattern = r.path();
    let path = r.path();
    let t0 = Instant::now();
    let sol = if sum != 0 { minkowski_sum(&pattern, &path, closed) } else { minkowski_diff(&pattern, &path, closed) };
    let ns = t0.elapsed().as_nanos() as i64;
    out.put_paths(&sol);
    ns
}

fn run_simplify(r: &mut Reader, out: &mut Writer) -> i64 {
    let eps = r.next_f();
    let closed = r.next() != 0;
    let paths = r.paths();
    let t0 = Instant::now();
    let sol = simplify_paths(&paths, eps, closed);
    let ns = t0.elapsed().as_nanos() as i64;
    out.put_paths(&sol);
    ns
}

fn run_boolean_d(r: &mut Reader, out: &mut Writer) -> i64 {
    let ct = clip_type(r.next());
    let fr = fill_rule(r.next());
    let precision = r.next() as i32;
    let flags = r.next();
    let subj = r.paths_d();
    let open_subj = r.paths_d();
    let clip = r.paths_d();

    let zh = std::cell::RefCell::new(ZHash { count: 0 });
    let t0 = Instant::now();
    let result = (|| -> Result<(bool, PolyTreeD, PathsD, PathsD), ClipperError> {
        let mut c = ClipperD::new(precision)?;
        c.clipper().set_preserve_collinear(flags & F_PRESERVE != 0);
        c.clipper().set_reverse_solution(flags & F_REVERSE != 0);
        if flags & F_ZCB != 0 {
            c.set_z_callback(Some(Box::new(|e1b: &PointD, e1t: &PointD, e2b: &PointD, e2t: &PointD, pt: &mut PointD| {
                zh.borrow_mut().hash(e1b.z ^ bits(e1b.x), e1t.z ^ bits(e1t.y), e2b.z, e2t.z, bits(pt.x), bits(pt.y), &mut pt.z);
            })));
        }
        c.add_subject(&subj)?;
        c.add_open_subject(&open_subj)?;
        c.add_clip(&clip)?;
        let mut open = PathsD::new();
        let mut closed = PathsD::new();
        let mut tree = PolyTreeD::new();
        let ok = if flags & F_TREE != 0 {
            c.execute_tree(ct, fr, &mut tree, &mut open)
        } else {
            c.execute(ct, fr, &mut closed, &mut open)
        };
        Ok((ok, tree, closed, open))
    })();
    let ns = t0.elapsed().as_nanos() as i64;
    match result {
        Ok((ok, tree, closed, open)) => {
            out.put(0);
            out.put(ok as i64);
            if flags & F_TREE != 0 {
                out.put_tree_d(&tree, PolyTreeD::ROOT);
            } else {
                out.put_paths_d(&closed);
            }
            out.put_paths_d(&open);
            out.put(zh.borrow().count as i64);
        }
        Err(e) => {
            out.put(1);
            out.put(e.to_string().len() as i64);
        }
    }
    ns
}

fn run_inflate_d(r: &mut Reader, out: &mut Writer) -> i64 {
    let paths = r.paths_d();
    let delta = r.next_f();
    let jt = join_type(r.next());
    let et = end_type(r.next());
    let miter = r.next_f();
    let precision = r.next() as i32;
    let arc_tol = r.next_f();
    let t0 = Instant::now();
    let result = inflate_paths_d(&paths, delta, jt, et, miter, precision, arc_tol);
    let ns = t0.elapsed().as_nanos() as i64;
    match result {
        Ok(sol) => {
            out.put(0);
            out.put_paths_d(&sol);
        }
        Err(e) => {
            out.put(1);
            out.put(e.to_string().len() as i64);
        }
    }
    ns
}

fn run_sort(r: &mut Reader, out: &mut Writer) -> i64 {
    let n = r.next();
    let mut v: Vec<(i64, i64, i64)> = (0..n).map(|i| (r.next(), r.next(), i)).collect();
    let t0 = Instant::now();
    msvc_sort_for_oracle(&mut v, |a, b| if a.0 == b.0 { a.1 < b.1 } else { a.0 > b.0 });
    let ns = t0.elapsed().as_nanos() as i64;
    for s in &v {
        out.put(s.2);
    }
    ns
}

pub fn run_rust(input: &[i64]) -> Outcome {
    let mut r = Reader { w: input, i: 0 };
    let mut out = Writer::default();
    let ns = match r.next() {
        OP_BOOLEAN => run_boolean(&mut r, &mut out),
        OP_OFFSET => run_offset(&mut r, &mut out),
        OP_RECTCLIP => run_rectclip(&mut r, &mut out),
        OP_MINKOWSKI => run_minkowski(&mut r, &mut out),
        OP_SIMPLIFY => run_simplify(&mut r, &mut out),
        OP_BOOLEAN_D => run_boolean_d(&mut r, &mut out),
        OP_INFLATE_D => run_inflate_d(&mut r, &mut out),
        OP_SORT => run_sort(&mut r, &mut out),
        op => panic!("unknown op {op}"),
    };
    Outcome { ns, words: out.w }
}
