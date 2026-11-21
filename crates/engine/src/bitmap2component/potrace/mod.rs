// Port of KiCad 10.0.8 thirdparty/potrace/src/potracelib.cpp, curve.cpp and include/potracelib.h, curve.h, bitmap.h (the types, the bitmap and potrace_trace).

mod curve_fit;
mod decompose;
mod trace;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Curveto,
    Corner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Plus,
    Minus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnPolicy {
    Black,
    White,
    Left,
    Right,
    Minority,
    Majority,
    Random,
}

#[derive(Clone, Debug)]
pub struct Params {
    pub turdsize: i32,
    pub turnpolicy: TurnPolicy,
    pub alphamax: f64,
    pub opticurve: bool,
    pub opttolerance: f64,
}

impl Default for Params {
    fn default() -> Params {
        Params { turdsize: 2, turnpolicy: TurnPolicy::Minority, alphamax: 1.0, opticurve: true, opttolerance: 0.2 }
    }
}

#[derive(Clone, Debug)]
pub struct Bitmap {
    pub w: i32,
    pub h: i32,
    bits: Vec<bool>,
}

impl Bitmap {
    pub fn new(w: i32, h: i32) -> Bitmap {
        Bitmap { w, h, bits: vec![false; (w.max(0) as usize) * (h.max(0) as usize)] }
    }

    pub fn get(&self, x: i32, y: i32) -> bool {
        x >= 0 && x < self.w && y >= 0 && y < self.h && self.bits[(y as usize) * (self.w as usize) + x as usize]
    }

    pub fn set(&mut self, x: i32, y: i32, value: bool) {
        if x >= 0 && x < self.w && y >= 0 && y < self.h {
            self.bits[(y as usize) * (self.w as usize) + x as usize] = value;
        }
    }

    pub(crate) fn clear(&mut self) {
        self.bits.fill(false);
    }
}

#[derive(Clone, Debug, Default)]
pub struct PrivCurve {
    pub tag: Vec<Option<Tag>>,
    pub c: Vec<[DPoint; 3]>,
    pub vertex: Vec<DPoint>,
    pub alpha: Vec<f64>,
    pub alpha0: Vec<f64>,
    pub beta: Vec<f64>,
}

impl PrivCurve {
    pub fn new(n: usize) -> PrivCurve {
        PrivCurve { tag: vec![None; n], c: vec![[DPoint::default(); 3]; n], vertex: vec![DPoint::default(); n], alpha: vec![0.0; n], alpha0: vec![0.0; n], beta: vec![0.0; n] }
    }

    pub fn n(&self) -> usize {
        self.tag.len()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sums {
    pub x: f64,
    pub y: f64,
    pub x2: f64,
    pub xy: f64,
    pub y2: f64,
}

#[derive(Clone, Debug)]
pub struct PrivPath {
    pub(crate) pt: Vec<(i32, i32)>,
    pub(crate) area: i32,
    pub(crate) sign: Sign,
    pub(crate) lon: Vec<i32>,
    pub(crate) x0: i32,
    pub(crate) y0: i32,
    pub(crate) sums: Vec<Sums>,
    pub(crate) po: Vec<i32>,
    pub(crate) curve: PrivCurve,
    pub(crate) ocurve: PrivCurve,
}

impl PrivPath {
    pub(crate) fn new(pt: Vec<(i32, i32)>, area: i32, sign: Sign) -> PrivPath {
        PrivPath { pt, area, sign, lon: Vec::new(), x0: 0, y0: 0, sums: Vec::new(), po: Vec::new(), curve: PrivCurve::default(), ocurve: PrivCurve::default() }
    }
}

#[derive(Clone, Debug)]
pub struct Curve {
    pub tag: Vec<Tag>,
    pub c: Vec<[DPoint; 3]>,
}

#[derive(Clone, Debug)]
pub struct TracedPath {
    pub area: i32,
    pub sign: Sign,
    pub curve: Curve,
}

pub fn trace(params: &Params, bm: &Bitmap) -> Vec<TracedPath> {
    let mut paths = decompose::bm_to_pathlist(bm, params);
    for p in &mut paths {
        trace::process_path(p, params);
    }
    paths
        .into_iter()
        .map(|p| {
            let final_curve = if params.opticurve { p.ocurve } else { p.curve };
            TracedPath { area: p.area, sign: p.sign, curve: Curve { tag: final_curve.tag.iter().map(|tag| tag.unwrap_or(Tag::Corner)).collect(), c: final_curve.c } }
        })
        .collect()
}
