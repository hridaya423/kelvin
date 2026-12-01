// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (PlaceVia and PlacePoint: the item that follows the cursor).

use rune::{El, Shape, canvas};

use super::draw::{Draw, circle, halo_stroke};
use super::{editor, screen};
use crate::shell::State;

pub fn point(s: &State, d: &Draw, mut out: Vec<El>) -> Vec<El> {
    if d.cursor.is_none() {
        return out;
    }
    let c = &s.theme.c;
    let scale = super::canvas(s).points_per_nm as f32;
    let centre = screen(s, editor(s).mirror(s, d.end));
    let arm = (1_000_000.0 / 2.0 * scale).max(5.0);
    let ink = rune::Color { a: 0.9, ..s.layer_color(s.doc.active_layer) };
    let halo = rune::Color { a: 0.7, ..c.ground };
    let mut shape = Shape::new();
    shape = halo_stroke(shape, vec![[centre[0] - arm, centre[1]], [centre[0] + arm, centre[1]]], false, 1.5, ink, halo);
    shape = halo_stroke(shape, vec![[centre[0], centre[1] - arm], [centre[0], centre[1] + arm]], false, 1.5, ink, halo);
    out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    out
}

const START_RING: f32 = 7.0;
const START_DOT: f32 = 2.5;

pub fn start_mark(s: &State, at: [f32; 2]) -> El {
    let c = &s.theme.c;
    let halo = rune::Color { a: 0.7, ..c.ground };
    let shape = Shape::new().fill(circle(at, START_DOT), c.accent);
    let shape = halo_stroke(shape, circle(at, START_RING), true, 1.5, c.accent, halo);
    canvas(shape).key("start-mark").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

pub fn via(s: &State, d: &Draw, mut out: Vec<El>) -> Vec<El> {
    if d.cursor.is_none() {
        return out;
    }
    let c = &s.theme.c;
    let scale = super::canvas(s).points_per_nm as f32;
    let (diameter, drill) = d.via_size;
    let centre = screen(s, editor(s).mirror(s, d.end));
    let ink = rune::Color { a: 0.9, ..c.accent };
    let halo = rune::Color { a: 0.7, ..c.ground };
    let ring = circle(centre, (diameter as f32 / 2.0 * scale).max(3.0));
    let hole = circle(centre, (drill as f32 / 2.0 * scale).max(1.5));
    let mut shape = Shape::new().fill(ring.clone(), rune::Color { a: 0.3, ..c.accent });
    shape = halo_stroke(shape, ring, true, 1.5, ink, halo);
    shape = halo_stroke(shape, hole, true, 1.0, ink, halo);
    out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    out
}
