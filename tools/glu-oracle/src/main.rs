//! Differential test of the Rust libtess port against the GLU tessellator of Windows (glu32.dll), which kicad-cli
//! calls through utils/idftools/vrml_layer.cpp.
//!
//! Usage: glu-oracle [--cases N] [--first K] [--seed S] [--verbose]

use std::ffi::c_void;

use kelvin_engine::pcb::export::vrml::libtess::{Data, PrimitiveKind, Tesselator, WindingRule};

const GLU_TESS_BEGIN_DATA: u32 = 100106;
const GLU_TESS_VERTEX_DATA: u32 = 100107;
const GLU_TESS_END_DATA: u32 = 100108;
const GLU_TESS_ERROR_DATA: u32 = 100109;
const GLU_TESS_COMBINE_DATA: u32 = 100111;
const GLU_TESS_WINDING_RULE: u32 = 100140;
const GLU_TESS_BOUNDARY_ONLY: u32 = 100141;
const COMBINED_BASE: usize = 1 << 40;

#[repr(C)]
struct GluTess {
    _private: [u8; 0],
}

type Callback = unsafe extern "system" fn();

#[link(name = "glu32")]
unsafe extern "system" {
    fn gluNewTess() -> *mut GluTess;
    fn gluDeleteTess(tess: *mut GluTess);
    fn gluTessCallback(tess: *mut GluTess, which: u32, callback: Option<Callback>);
    fn gluTessProperty(tess: *mut GluTess, which: u32, value: f64);
    fn gluTessNormal(tess: *mut GluTess, x: f64, y: f64, z: f64);
    fn gluTessBeginPolygon(tess: *mut GluTess, data: *mut c_void);
    fn gluTessBeginContour(tess: *mut GluTess);
    fn gluTessVertex(tess: *mut GluTess, coords: *mut f64, data: *mut c_void);
    fn gluTessEndContour(tess: *mut GluTess);
    fn gluTessEndPolygon(tess: *mut GluTess);
}

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Combine { coords: [u64; 3], data: [Option<Data>; 4], weights: [u32; 4] },
    Begin(u32),
    Vertex(Data),
    End,
    Error(u32),
}

#[derive(Default)]
struct Recorder {
    events: Vec<Event>,
    combines: usize,
}

fn encode(data: Data) -> *mut c_void {
    match data {
        Data::Client(i) => (i + 1) as *mut c_void,
        Data::Combined(k) => (COMBINED_BASE + k) as *mut c_void,
    }
}

fn decode(pointer: *mut c_void) -> Option<Data> {
    match pointer as usize {
        0 => None,
        p if p >= COMBINED_BASE => Some(Data::Combined(p - COMBINED_BASE)),
        p => Some(Data::Client(p - 1)),
    }
}

unsafe fn recorder<'a>(pointer: *mut c_void) -> &'a mut Recorder {
    unsafe { &mut *(pointer as *mut Recorder) }
}

unsafe extern "system" fn on_begin(kind: u32, rec: *mut c_void) {
    unsafe { recorder(rec) }.events.push(Event::Begin(kind));
}

unsafe extern "system" fn on_vertex(data: *mut c_void, rec: *mut c_void) {
    unsafe { recorder(rec) }.events.push(Event::Vertex(decode(data).expect("vertex data")));
}

unsafe extern "system" fn on_end(rec: *mut c_void) {
    unsafe { recorder(rec) }.events.push(Event::End);
}

unsafe extern "system" fn on_error(code: u32, rec: *mut c_void) {
    unsafe { recorder(rec) }.events.push(Event::Error(code));
}

unsafe extern "system" fn on_combine(
    coords: *const f64,
    data: *const *mut c_void,
    weights: *const f32,
    out: *mut *mut c_void,
    rec: *mut c_void,
) {
    let rec = unsafe { recorder(rec) };
    let (coords, data, weights) =
        unsafe { (std::slice::from_raw_parts(coords, 3), std::slice::from_raw_parts(data, 4), std::slice::from_raw_parts(weights, 4)) };
    rec.events.push(Event::Combine {
        coords: [coords[0].to_bits(), coords[1].to_bits(), coords[2].to_bits()],
        data: [decode(data[0]), decode(data[1]), decode(data[2]), decode(data[3])],
        weights: [weights[0].to_bits(), weights[1].to_bits(), weights[2].to_bits(), weights[3].to_bits()],
    });
    unsafe { *out = encode(Data::Combined(rec.combines)) };
    rec.combines += 1;
}

#[derive(Debug)]
struct Case {
    rule: WindingRule,
    boundary_only: bool,
    contours: Vec<Vec<[f64; 3]>>,
}

fn rule_code(rule: WindingRule) -> f64 {
    match rule {
        WindingRule::Odd => 100130.0,
        WindingRule::NonZero => 100131.0,
        WindingRule::Positive => 100132.0,
        WindingRule::Negative => 100133.0,
        WindingRule::AbsGeqTwo => 100134.0,
    }
}

fn callback(function: *const ()) -> Option<Callback> {
    Some(unsafe { std::mem::transmute::<*const (), Callback>(function) })
}

fn run_glu(case: &Case) -> Vec<Event> {
    let mut rec = Recorder::default();
    let mut coords: Vec<[f64; 3]> = case.contours.iter().flatten().copied().collect();
    unsafe {
        let tess = gluNewTess();
        gluTessCallback(tess, GLU_TESS_BEGIN_DATA, callback(on_begin as *const ()));
        gluTessCallback(tess, GLU_TESS_VERTEX_DATA, callback(on_vertex as *const ()));
        gluTessCallback(tess, GLU_TESS_END_DATA, callback(on_end as *const ()));
        gluTessCallback(tess, GLU_TESS_ERROR_DATA, callback(on_error as *const ()));
        gluTessCallback(tess, GLU_TESS_COMBINE_DATA, callback(on_combine as *const ()));
        gluTessProperty(tess, GLU_TESS_WINDING_RULE, rule_code(case.rule));
        gluTessProperty(tess, GLU_TESS_BOUNDARY_ONLY, if case.boundary_only { 1.0 } else { 0.0 });
        gluTessNormal(tess, 0.0, 0.0, 1.0);
        gluTessBeginPolygon(tess, &mut rec as *mut Recorder as *mut c_void);
        let mut index = 0;
        for contour in &case.contours {
            gluTessBeginContour(tess);
            for _ in contour {
                gluTessVertex(tess, coords[index].as_mut_ptr(), encode(Data::Client(index)));
                index += 1;
            }
            gluTessEndContour(tess);
        }
        gluTessEndPolygon(tess);
        gluDeleteTess(tess);
    }
    rec.events
}

fn kind_code(kind: PrimitiveKind) -> u32 {
    match kind {
        PrimitiveKind::LineLoop => 2,
        PrimitiveKind::Triangles => 4,
        PrimitiveKind::TriangleStrip => 5,
        PrimitiveKind::TriangleFan => 6,
    }
}

fn run_port(case: &Case) -> Vec<Event> {
    let mut tess = Tesselator::new();
    tess.winding_rule = case.rule;
    tess.boundary_only = case.boundary_only;
    tess.normal = [0.0, 0.0, 1.0];
    tess.begin_polygon();
    let mut index = 0;
    for contour in &case.contours {
        tess.begin_contour();
        for p in contour {
            tess.vertex(*p, index);
            index += 1;
        }
        tess.end_contour();
    }
    let output = tess.end_polygon();
    let mut events = Vec::new();
    for c in output.combined {
        events.push(Event::Combine {
            coords: c.coords.map(f64::to_bits),
            data: c.data,
            weights: c.weights.map(f32::to_bits),
        });
    }
    for p in output.primitives {
        events.push(Event::Begin(kind_code(p.kind)));
        events.extend(p.vertices.into_iter().map(Event::Vertex));
        events.push(Event::End);
    }
    events
}

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }

    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next_u64() % ((hi - lo) as u64 + 1)) as i64
    }

    fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn contour(rng: &mut Rng, grid: i64, scale: f64) -> Vec<[f64; 3]> {
    let cx = rng.range(-grid, grid);
    let cy = rng.range(-grid, grid);
    let mut points: Vec<[f64; 3]> = match rng.below(4) {
        0 => (0..rng.range(1, 14)).map(|_| [rng.range(-grid, grid) as f64 * scale, rng.range(-grid, grid) as f64 * scale, 0.0]).collect(),
        1 => {
            let (w, h) = (rng.range(1, grid), rng.range(1, grid));
            [(cx - w, cy - h), (cx + w, cy - h), (cx + w, cy + h), (cx - w, cy + h)]
                .map(|(x, y)| [x as f64 * scale, y as f64 * scale, 0.0])
                .to_vec()
        }
        _ => {
            let n = rng.range(3, 160);
            let r = rng.range(1, grid) as f64 * scale;
            let start = rng.f64() * std::f64::consts::TAU;
            let step = std::f64::consts::TAU / n as f64;
            (0..n)
                .map(|i| {
                    let a = start + step * i as f64;
                    [cx as f64 * scale + r * a.cos(), cy as f64 * scale + r * a.sin(), 0.0]
                })
                .collect()
        }
    };
    if rng.below(2) == 0 {
        points.reverse();
    }
    points
}

fn case(seed: u64, k: u64) -> Case {
    let mut rng = Rng(seed ^ k.wrapping_mul(0xD1B5_4A32_D192_ED03));
    let rules = [WindingRule::Positive, WindingRule::Negative, WindingRule::Odd, WindingRule::NonZero, WindingRule::AbsGeqTwo];
    let rule = rules[if rng.below(2) == 0 { rng.below(2) } else { rng.below(5) } as usize];
    let boundary_only = rng.below(2) == 0;
    let grid = [2, 5, 20, 1000, 1_000_000][rng.below(5) as usize];
    let scale = [1.0, 1e-6, 1e-6 / 2.54, 0.5][rng.below(4) as usize];
    let contours = (0..rng.range(1, 6)).map(|_| contour(&mut rng, grid, scale)).collect();
    Case { rule, boundary_only, contours }
}

fn main() {
    let (mut cases, mut first, mut seed, mut verbose) = (100_000u64, 0u64, 1u64, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--cases" => cases = args.next().unwrap().parse().unwrap(),
            "--first" => first = args.next().unwrap().parse().unwrap(),
            "--seed" => seed = args.next().unwrap().parse().unwrap(),
            "--verbose" => verbose = true,
            other => panic!("unknown argument {other}"),
        }
    }
    let (mut mismatches, mut combines, mut events) = (0u64, 0u64, 0u64);
    for k in first..first + cases {
        let case = case(seed, k);
        let glu = run_glu(&case);
        let port = std::panic::catch_unwind(|| run_port(&case));
        combines += glu.iter().filter(|e| matches!(e, Event::Combine { .. })).count() as u64;
        events += glu.len() as u64;
        let equal = matches!(&port, Ok(port) if *port == glu);
        if !equal {
            mismatches += 1;
            if mismatches <= 5 || verbose {
                println!("case {k}: rule {:?} boundary {} contours {:?}", case.rule, case.boundary_only, case.contours.iter().map(Vec::len).collect::<Vec<_>>());
                match &port {
                    Ok(port) => {
                        let i = port.iter().zip(&glu).position(|(a, b)| a != b).unwrap_or(port.len().min(glu.len()));
                        println!("  port {} events, glu {} events, first difference at {i}", port.len(), glu.len());
                        println!("  port {:?}", &port[i.saturating_sub(2)..(i + 3).min(port.len())]);
                        println!("  glu  {:?}", &glu[i.saturating_sub(2)..(i + 3).min(glu.len())]);
                    }
                    Err(_) => println!("  port panicked"),
                }
                if verbose {
                    println!("  {:?}", case.contours);
                }
            }
        }
    }
    println!("{cases} cases, {mismatches} mismatches, {events} glu events, {combines} combines");
    std::process::exit(i32::from(mismatches > 0));
}
