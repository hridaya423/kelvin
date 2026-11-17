use rune::{Color, El, LineCap, Shape, canvas, el, memo};

use super::model::{Document, LayerId, Severity};
use crate::theme::{Colors, LayerPalette, motion};

const DATA: &str = include_str!("placeholder/board.txt");
const SIZE: [i32; 2] = [58_420, 22_860];
const MARGIN: i32 = 3_000;
const ORIGIN_NM: [i32; 2] = [119_100_000, 93_550_000];
const ZONE_ALPHA: f32 = 0.26;
const INACTIVE: f32 = 0.42;

pub struct Track {
    pub layer: u8,
    pub width: i32,
    pub net: u16,
    pub pts: Vec<[i32; 2]>,
}

pub struct Via {
    pub size: i32,
    pub at: [i32; 2],
}

pub struct Zone {
    pub layer: u8,
    pub pts: Vec<[i32; 2]>,
}

pub struct Silk {
    pub layer: u8,
    pub width: i32,
    pub pts: Vec<[i32; 2]>,
}

pub struct Courtyard {
    pub reference: String,
    pub back: bool,
    pub min: [i32; 2],
    pub max: [i32; 2],
}

pub struct Pad {
    pub layer: u8,
    pub size: [i32; 2],
    pub rot: f32,
    pub rratio: f32,
    pub drill: i32,
    pub net: u16,
    pub at: [i32; 2],
    pub reference: String,
}

pub struct Board {
    pub nets: Vec<String>,
    pub tracks: Vec<Track>,
    pub vias: Vec<Via>,
    pub zones: Vec<Zone>,
    pub silk: Vec<Silk>,
    pub courtyards: Vec<Courtyard>,
    pub pads: Vec<Pad>,
    pub edge: Vec<Vec<[i32; 2]>>,
}

fn pairs(values: &[&str]) -> Vec<[i32; 2]> {
    values.chunks_exact(2).map(|p| [p[0].parse().expect("x"), p[1].parse().expect("y")]).collect()
}

impl Board {
    pub fn load() -> Board {
        let mut b = Board {
            nets: vec![String::new()],
            tracks: Vec::new(),
            vias: Vec::new(),
            zones: Vec::new(),
            silk: Vec::new(),
            courtyards: Vec::new(),
            pads: Vec::new(),
            edge: Vec::new(),
        };
        for line in DATA.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let n = |i: usize| f[i].parse::<i32>().expect("integer field");
            match f[0] {
                "N" => b.nets.push(f[2..].join(" ").replace("{slash}", "/")),
                "T" => b.tracks.push(Track { layer: n(1) as u8, width: n(2), net: n(3) as u16, pts: pairs(&f[4..]) }),
                "V" => b.vias.push(Via { size: n(1), at: [n(4), n(5)] }),
                "Z" => b.zones.push(Zone { layer: n(1) as u8, pts: pairs(&f[3..]) }),
                "S" => b.silk.push(Silk { layer: n(1) as u8, width: n(2), pts: pairs(&f[3..]) }),
                "F" => b.courtyards.push(Courtyard {
                    reference: f[1].into(),
                    back: n(2) == 2,
                    min: [n(3), n(4)],
                    max: [n(5), n(6)],
                }),
                "P" => b.pads.push(Pad {
                    layer: n(1) as u8,
                    size: [n(2), n(3)],
                    rot: f[4].parse().expect("rotation"),
                    rratio: f[5].parse().expect("ratio"),
                    drill: n(6),
                    net: n(7) as u16,
                    at: [n(8), n(9)],
                    reference: f[10].into(),
                }),
                "E" => b.edge.push(pairs(&f[2..])),
                tag => panic!("unknown placeholder record {tag}"),
            }
        }
        b
    }

    pub fn net(&self, name: &str) -> Option<u16> {
        self.nets.iter().position(|n| n == name).map(|i| i as u16)
    }

    pub fn courtyard(&self, reference: &str) -> Option<&Courtyard> {
        self.courtyards.iter().find(|c| c.reference == reference)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub struct Frame {
    pub zoom: u32,
}

impl Frame {
    pub fn k(self) -> f32 {
        self.zoom as f32 / 1000.0 / 1000.0
    }

    pub fn size(self) -> [f32; 2] {
        [(SIZE[0] + 2 * MARGIN) as f32 * self.k(), (SIZE[1] + 2 * MARGIN) as f32 * self.k()]
    }

    pub fn pt(self, p: [i32; 2]) -> [f32; 2] {
        [(p[0] + MARGIN) as f32 * self.k(), (p[1] + MARGIN) as f32 * self.k()]
    }

    pub fn pt_f(self, p: [f32; 2]) -> [f32; 2] {
        [(p[0] + MARGIN as f32) * self.k(), (p[1] + MARGIN as f32) * self.k()]
    }

    pub fn nm(self, v: kelvin_engine::geom::V2) -> [f32; 2] {
        self.pt_f([(v.x - ORIGIN_NM[0]) as f32 / 1000.0, (v.y - ORIGIN_NM[1]) as f32 / 1000.0])
    }

    fn w(self, um: i32) -> f32 {
        (um as f32 * self.k()).max(0.5)
    }
}

pub fn circle(center: [f32; 2], r: f32, steps: usize) -> Vec<[f32; 2]> {
    (0..steps)
        .map(|i| {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            [center[0] + r * a.cos(), center[1] + r * a.sin()]
        })
        .collect()
}

fn pad_outline(p: &Pad) -> Vec<[f32; 2]> {
    let (hw, hh) = (p.size[0] as f32 / 2.0, p.size[1] as f32 / 2.0);
    let r = (p.rratio * 2.0 * hw.min(hh)).min(hw.min(hh));
    let mut pts = Vec::new();
    for (cx, cy, start) in [(hw - r, hh - r, 0.0), (r - hw, hh - r, 90.0), (r - hw, r - hh, 180.0), (hw - r, r - hh, 270.0)] {
        let steps = if r > 0.0 { 5 } else { 1 };
        for i in 0..steps {
            let a = (start + 90.0 * i as f32 / (steps - 1).max(1) as f32).to_radians();
            pts.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    let (s, c) = (-p.rot).to_radians().sin_cos();
    pts.into_iter()
        .map(|[x, y]| [p.at[0] as f32 + x * c - y * s, p.at[1] as f32 + x * s + y * c])
        .collect()
}

fn scan_fill(mut s: Shape, ring: &[[f32; 2]], color: Color) -> Shape {
    const STEP: f32 = 0.5;
    let (lo, hi) = ring.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
    let mut y = (lo / STEP).floor() * STEP + STEP / 2.0;
    let mut xs = Vec::new();
    while y < hi {
        xs.clear();
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if (a[1] <= y) != (b[1] <= y) {
                xs.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
            }
        }
        xs.sort_by(f32::total_cmp);
        let (top, bottom) = (y - STEP / 2.0 - 0.25, y + STEP / 2.0 + 0.25);
        for span in xs.chunks_exact(2) {
            s = s.fill(vec![[span[0], top], [span[1], top], [span[1], bottom], [span[0], bottom]], color);
        }
        y += STEP;
    }
    s
}

fn copper(board: &Board, f: Frame, layer: u8, color: Color, under: Color, hidden: &[u16]) -> Shape {
    let zone = under.mix(color, ZONE_ALPHA).alpha(1.0);
    let mut s = Shape::new();
    for z in board.zones.iter().filter(|z| z.layer == layer) {
        s = scan_fill(s, &z.pts.iter().map(|&p| f.pt(p)).collect::<Vec<_>>(), zone);
    }
    for t in board.tracks.iter().filter(|t| t.layer == layer && !hidden.contains(&t.net)) {
        s = s.stroke(t.pts.iter().map(|&p| f.pt(p)).collect::<Vec<_>>(), f.w(t.width), color);
    }
    let outer = layer == LayerId::F_CU.0 || layer == LayerId::B_CU.0;
    for p in board.pads.iter().filter(|p| outer && (p.layer == layer || p.layer == 255)) {
        s = s.fill(pad_outline(p).into_iter().map(|q| f.pt_f(q)).collect::<Vec<_>>(), color);
    }
    s
}

fn vias_and_holes(board: &Board, f: Frame, via: Color, hole: Color) -> Shape {
    let mut s = Shape::new();
    for v in &board.vias {
        let c = f.pt(v.at);
        s = s.fill(circle(c, (v.size as f32 / 2.0 * f.k()).max(1.0), 14), via);
        s = s.fill(circle(c, (v.size as f32 * 0.22 * f.k()).max(0.5), 10), hole);
    }
    for p in board.pads.iter().filter(|p| p.drill > 0) {
        s = s.fill(circle(f.pt(p.at), p.drill as f32 / 2.0 * f.k(), 18), hole);
    }
    s
}

fn silk(board: &Board, f: Frame, layer: u8, color: Color) -> Shape {
    let mut s = Shape::new();
    for line in board.silk.iter().filter(|l| l.layer == layer) {
        s = s.stroke(line.pts.iter().map(|&p| f.pt(p)).collect::<Vec<_>>(), f.w(line.width), color);
    }
    s
}

fn courtyards(board: &Board, f: Frame, back: bool, color: Color) -> Shape {
    let mut s = Shape::new();
    for c in board.courtyards.iter().filter(|c| c.back == back) {
        let [a, b] = [f.pt(c.min), f.pt(c.max)];
        s = s.stroke_with(vec![a, [b[0], a[1]], b, [a[0], b[1]]], true, 1.0, LineCap::Butt, color);
    }
    s
}

fn edge(board: &Board, f: Frame, color: Color) -> Shape {
    let mut s = Shape::new();
    for piece in &board.edge {
        s = s.stroke(piece.iter().map(|&p| f.pt(p)).collect::<Vec<_>>(), 1.25, color);
    }
    s
}

fn body(f: Frame, color: Color) -> Shape {
    let r = 2_540.0;
    let (w, h) = (SIZE[0] as f32, SIZE[1] as f32);
    let mut pts = Vec::new();
    for (cx, cy, start) in [(w - r, h - r, 0.0f32), (r, h - r, 90.0), (r, r, 180.0), (w - r, r, 270.0)] {
        for i in 0..=8 {
            let a = (start + 90.0 * i as f32 / 8.0).to_radians();
            pts.push(f.pt_f([cx + r * a.cos(), cy + r * a.sin()]));
        }
    }
    Shape::new().fill(pts, color)
}

pub struct Look<'a> {
    pub palette: LayerPalette,
    pub frame: Frame,
    pub hidden_nets: &'a [u16],
    pub ghost_nets: &'a [u16],
    pub selected: Option<&'a str>,
    pub selected_violation: Option<u32>,
    pub high_contrast: bool,
}

fn plate(id: String, f: Frame, version: impl std::hash::Hash, opacity: f32, build: impl FnOnce() -> Shape) -> El {
    let [w, h] = f.size();
    memo(id, (f, version), || canvas(build()).size(w, h).cache()).absolute(0.0, 0.0).layer_opacity(opacity)
}

fn copper_order(active: LayerId) -> Vec<LayerId> {
    let mut order: Vec<LayerId> = std::iter::once(LayerId::B_CU).chain((1..=6).rev().map(LayerId::inner)).chain([LayerId::F_CU]).collect();
    order.retain(|&l| l != active);
    order.push(active);
    order
}

pub fn view(board: &Board, doc: &Document, look: &Look, c: &Colors) -> El {
    let f = look.frame;
    let p = look.palette;
    let [w, h] = f.size();
    let visible = |id: LayerId| doc.layer(id).filter(|l| l.visible).map(|l| l.opacity as f32 / 100.0);
    let mut plates = vec![plate("board.body".into(), f, (c.substrate, p), 1.0, || body(f, p.background(c.substrate)))];
    if let Some(o) = visible(LayerId::B_SILKS) {
        plates.push(plate("board.bsilk".into(), f, p, o * INACTIVE, || silk(board, f, LayerId::B_SILKS.0, p.color(LayerId::B_SILKS))));
    }
    for id in copper_order(doc.active_layer) {
        let Some(o) = visible(id) else { continue };
        let dim = if id == doc.active_layer { 1.0 } else if look.high_contrast { 0.12 } else { INACTIVE };
        let color = p.color(id);
        let under = p.background(c.substrate);
        plates.push(plate(format!("board.cu{}", id.0), f, (p, under, look.hidden_nets), o * dim, || copper(board, f, id.0, color, under, look.hidden_nets)));
    }
    let hole = p.background(c.ground);
    plates.push(plate("board.vias".into(), f, (p, c.ground), 1.0, || vias_and_holes(board, f, p.via(), hole)));
    if let Some(o) = visible(LayerId::F_SILKS) {
        let dim = if doc.active_layer == LayerId::F_CU { 1.0 } else { INACTIVE };
        plates.push(plate("board.fsilk".into(), f, p, o * dim, || silk(board, f, LayerId::F_SILKS.0, p.color(LayerId::F_SILKS))));
    }
    for (id, back) in [(LayerId::F_CRTYD, false), (LayerId::B_CRTYD, true)] {
        if let Some(o) = visible(id) {
            plates.push(plate(format!("board.crtyd{}", id.0), f, p, o, || courtyards(board, f, back, p.color(id))));
        }
    }
    if let Some(o) = visible(LayerId::EDGE_CUTS) {
        plates.push(plate("board.edge".into(), f, p, o, || edge(board, f, p.color(LayerId::EDGE_CUTS))));
    }
    if !look.ghost_nets.is_empty() {
        plates.push(plate("board.ghost".into(), f, (c.accent, look.ghost_nets), 1.0, || ghost(board, f, look.ghost_nets, c)));
    }
    if let Some(cy) = look.selected.and_then(|r| board.courtyard(r)) {
        plates.push(selection(f, cy, c));
    }
    for v in &doc.violations {
        plates.push(marker(f.nm(v.at), v.severity, look.selected_violation == Some(v.id), c).key(format!("marker{}", v.id)));
    }
    el().key("board").size(w, h).children(plates)
}

fn ghost(board: &Board, f: Frame, nets: &[u16], c: &Colors) -> Shape {
    let mut s = Shape::new();
    let tracks: Vec<&Track> = board.tracks.iter().filter(|t| nets.contains(&t.net)).collect();
    for t in &tracks {
        s = s.stroke(t.pts.iter().map(|&p| f.pt(p)).collect::<Vec<_>>(), f.w(t.width) + 5.0, c.accent.alpha(0.16));
    }
    for t in &tracks {
        s = s.stroke(t.pts.iter().map(|&p| f.pt(p)).collect::<Vec<_>>(), f.w(t.width), c.accent);
    }
    s
}

fn selection(f: Frame, cy: &Courtyard, c: &Colors) -> El {
    let [a, b] = [f.pt(cy.min), f.pt(cy.max)];
    el().absolute(a[0] - 3.0, a[1] - 3.0)
        .size(b[0] - a[0] + 6.0, b[1] - a[1] + 6.0)
        .radius(3.0)
        .fill(c.accent_wash)
        .border(1.0, c.accent)
}

fn marker(at: [f32; 2], severity: Severity, selected: bool, c: &Colors) -> El {
    let tone = match severity {
        Severity::Error => c.error,
        Severity::Warning => c.warning,
    };
    let d = 14.0;
    let ring = if selected { d + 10.0 } else { d };
    el().absolute(at[0] - ring / 2.0, at[1] - ring / 2.0)
        .size(ring, ring)
        .radius(ring / 2.0)
        .border(1.5, if selected { c.accent } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .center()
        .child(el().size(d, d).radius(d / 2.0).fill(c.ground.alpha(0.88)).border(1.5, tone).shadow(0.0, 6.0, c.ground.alpha(0.6)).center().child(el().size(4.0, 4.0).radius(2.0).fill(tone)))
}
