use rune::{Color, El, LineCap, Shape, TextStyle, canvas, el, memo, row, text};

use super::board::circle;
use crate::theme::Colors;

const DATA: &str = include_str!("placeholder/sheet.txt");
const MM: f32 = 10_000.0;
const K: f32 = 7.0;
const VIEW: [i32; 4] = [880_000, 640_000, 2_200_000, 1_470_000];
const CAP: f32 = 0.72;
const PIN_TEXT: f32 = 1.27;
const NAME_TEXT: f32 = 3.81;
const NAME_LIFT: i32 = 19_816;
const FILE_DROP: i32 = 5_846;

type P = [i32; 2];

struct Pin {
    at: P,
    left: bool,
    name: String,
}

struct SheetBox {
    at: P,
    size: P,
    name: String,
    file: String,
    pins: Vec<Pin>,
}

struct Label {
    at: P,
    name: String,
}

pub struct Drawing {
    sheets: Vec<SheetBox>,
    wires: Vec<[P; 2]>,
    buses: Vec<[P; 2]>,
    junctions: Vec<P>,
    labels: Vec<Label>,
}

fn ints(fields: &[&str]) -> Vec<i32> {
    fields.iter().map(|f| f.parse().expect("placeholder sheet coordinate")).collect()
}

impl Drawing {
    pub fn load() -> Drawing {
        let mut d = Drawing { sheets: Vec::new(), wires: Vec::new(), buses: Vec::new(), junctions: Vec::new(), labels: Vec::new() };
        for line in DATA.lines() {
            let f: Vec<&str> = line.splitn(5, ' ').collect();
            match f[0] {
                "sheet" => {
                    let f: Vec<&str> = line.split(' ').collect();
                    let n = ints(&f[1..5]);
                    d.sheets.push(SheetBox { at: [n[0], n[1]], size: [n[2], n[3]], name: f[5].into(), file: f[6].into(), pins: Vec::new() });
                }
                "pin" => {
                    let n = ints(&f[1..4]);
                    let pin = Pin { at: [n[0], n[1]], left: n[2] == 180, name: f[4].into() };
                    d.sheets.last_mut().expect("a pin follows its sheet").pins.push(pin);
                }
                "wire" | "bus" => {
                    let n = ints(&f[1..5]);
                    let segment = [[n[0], n[1]], [n[2], n[3]]];
                    if f[0] == "wire" { d.wires.push(segment) } else { d.buses.push(segment) }
                }
                "junction" => {
                    let n = ints(&f[1..3]);
                    d.junctions.push([n[0], n[1]]);
                }
                "label" => {
                    let f: Vec<&str> = line.splitn(4, ' ').collect();
                    let n = ints(&f[1..3]);
                    d.labels.push(Label { at: [n[0], n[1]], name: f[3].into() });
                }
                other => panic!("unknown placeholder sheet record {other}"),
            }
        }
        d
    }
}

fn pt(p: P) -> [f32; 2] {
    [(p[0] - VIEW[0]) as f32 / MM * K, (p[1] - VIEW[1]) as f32 / MM * K]
}

fn mm(v: f32) -> f32 {
    v * K
}

fn type_for(height_mm: f32, weight: f32) -> TextStyle {
    let px = (mm(height_mm) / CAP).round();
    TextStyle::new(px, weight).lh(px + 4.0)
}

fn overbar(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some(i) = rest.find("~{") {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 2..];
        let end = tail.find('}').expect("an overbar closes");
        for ch in tail[..end].chars() {
            out.push(ch);
            out.push('\u{305}');
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

fn pin_shape(s: Shape, p: &Pin, color: Color) -> Shape {
    let [x, y] = pt(p.at);
    let h = mm(PIN_TEXT);
    let dir = if p.left { 1.0 } else { -1.0 };
    let pts = vec![[x, y - h / 2.0], [x + dir * h / 2.0, y - h / 2.0], [x + dir * h, y], [x + dir * h / 2.0, y + h / 2.0], [x, y + h / 2.0]];
    s.stroke_with(pts, true, 1.0, LineCap::Butt, color)
}

fn lines(d: &Drawing, c: &Colors) -> Shape {
    let mut s = Shape::new();
    for b in &d.sheets {
        let [x, y] = pt(b.at);
        let [x2, y2] = pt([b.at[0] + b.size[0], b.at[1] + b.size[1]]);
        s = s.fill(vec![[x, y], [x2, y], [x2, y2], [x, y2]], c.ink.alpha(0.025));
        s = s.stroke_with(vec![[x, y], [x2, y], [x2, y2], [x, y2]], true, 1.0, LineCap::Butt, c.ink.alpha(0.5));
        for p in &b.pins {
            s = pin_shape(s, p, c.ink_muted);
        }
    }
    for w in &d.wires {
        s = s.line(pt(w[0]), pt(w[1]), mm(0.1524).max(1.0), LineCap::Round, c.wire);
    }
    for w in &d.buses {
        s = s.line(pt(w[0]), pt(w[1]), mm(0.3048), LineCap::Round, c.bus);
    }
    for j in &d.junctions {
        s = s.fill(circle(pt(*j), mm(0.4572), 16), c.bus);
    }
    s
}

fn texts(d: &Drawing, c: &Colors) -> Vec<El> {
    let small = type_for(PIN_TEXT, 400.0);
    let big = type_for(NAME_TEXT, 600.0);
    let mut out = Vec::new();
    for b in &d.sheets {
        let [x, _] = pt(b.at);
        let name_bottom = pt([b.at[0], b.at[1] - NAME_LIFT])[1];
        out.push(text(b.name.clone()).font(big).color(c.ink).absolute(x, name_bottom - big.line_height * 0.86));
        out.push(text(b.file.clone()).font(small).color(c.ink_muted).absolute(x, pt([0, b.at[1] + b.size[1] + FILE_DROP])[1]));
        for p in &b.pins {
            let [px, py] = pt(p.at);
            let label = text(overbar(&p.name)).font(small).color(c.ink);
            let inset = mm(PIN_TEXT) + mm(0.5);
            let y = py - small.line_height / 2.0;
            out.push(if p.left {
                el().absolute(px + inset, y).child(label)
            } else {
                row().absolute(x, y).w(px - inset - x).justify_end().child(label)
            });
        }
    }
    for l in &d.labels {
        let [lx, ly] = pt(l.at);
        out.push(text(overbar(&l.name)).font(small).color(c.ink).absolute(lx, ly - small.line_height));
    }
    out
}

pub fn view(d: &Drawing, c: &Colors) -> El {
    let [w, h] = pt([VIEW[2], VIEW[3]]);
    let art = memo("sheet.lines", (c.ink, c.ink_muted, c.wire, c.bus), || canvas(lines(d, c)).size(w, h).cache()).absolute(0.0, 0.0);
    el().key("sheet").size(w, h).child(art).children(texts(d, c))
}
