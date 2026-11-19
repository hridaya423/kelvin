// Port of KiCad 10.0.8 eeschema/tools/symbol_editor_drawing_tools.cpp (DrawShape: a rectangle and a circle take two
// points, an arc three, lines as many as the user clicks, a double click or Enter ends them; PlacePin and PlaceText
// place one item at the snapped cursor), with the preview items that those tools show. The tool stays after each item,
// as KiCad's does; Escape drops the points, and a second Escape leaves it.

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use rune::{Drag, El, Key, LineCap, Phase, Shape, Tx, canvas};
use serde_json::json;

use super::super::keymap::Action;
use super::super::{State, View};
use super::grid::{self, Anchor, Snapper};
use super::{Active, screen, world};

const DRAG_SLOP: f32 = 4.0;
/// The length of a new pin, 100 mils, in internal units, and the default line width, 10 mils, that the preview draws.
const PIN_LENGTH: i32 = 25_400;
const ARC_STEPS: usize = 48;
const LINE_WIDTH: f64 = 2_540.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pin,
    Rectangle,
    Circle,
    Arc,
    Polyline,
    Text,
}

impl Kind {
    pub fn action(self) -> Action {
        match self {
            Kind::Pin => Action::PlacePin,
            Kind::Rectangle => Action::SymbolRectangle,
            Kind::Circle => Action::SymbolCircle,
            Kind::Arc => Action::SymbolArc,
            Kind::Polyline => Action::SymbolLines,
            Kind::Text => Action::PlaceText,
        }
    }

    /// The points that end the item; a polyline has no count and ends on a double click or Enter.
    fn points(self) -> Option<usize> {
        match self {
            Kind::Pin | Kind::Text => Some(1),
            Kind::Rectangle | Kind::Circle => Some(2),
            Kind::Arc => Some(3),
            Kind::Polyline => None,
        }
    }
}

pub struct Draw {
    kind: Kind,
    points: Vec<V2>,
    cursor: Option<(V2, Option<Anchor>)>,
    snapper: Snapper,
}

impl Draw {
    pub fn new(kind: Kind) -> Draw {
        Draw { kind, points: Vec::new(), cursor: None, snapper: Snapper::default() }
    }

    /// A tool in a given state, for the snapshot scenes.
    pub fn rigged(kind: Kind, points: Vec<V2>, cursor: V2) -> Draw {
        Draw { kind, points, cursor: Some((cursor, None)), snapper: Snapper::default() }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Whether an item is under way, so that Escape drops it before it leaves the tool.
    pub fn drawing(&self) -> bool {
        !self.points.is_empty()
    }

    /// What the next click does, for the status strip.
    pub fn hint(&self) -> &'static str {
        match (self.kind, self.points.len()) {
            (Kind::Pin, _) => "click to place a pin; it faces the body",
            (Kind::Text, _) => "click where the text goes",
            (Kind::Rectangle, 0) => "click the first corner",
            (Kind::Rectangle, _) => "click the opposite corner",
            (Kind::Circle, 0) => "click the centre",
            (Kind::Circle, _) => "click a point on the circle",
            (Kind::Arc, 0) => "click the start",
            (Kind::Arc, 1) => "click a point on the arc",
            (Kind::Arc, _) => "click the end",
            (Kind::Polyline, 0) => "click the first point",
            (Kind::Polyline, _) => "click the next point; double-click or press Enter to end",
        }
    }
}

/// The tool that the key or the menu starts, in the symbol view with a symbol that has a drawing to change.
pub fn start(s: &mut State, kind: Kind) {
    if s.ui.view != View::Symbol || s.symbol_editor.open.is_none() {
        return;
    }
    if let Some(reason) = s.symbol_drawing_locked() {
        s.toast("The drawing is not editable", reason, false);
        return;
    }
    s.tools.select.cancel();
    s.tools.active = Some(Active::SymbolDraw(Draw::new(kind)));
}

fn snap(s: &mut State, point: [f32; 2], mods: rune::Mods) -> V2 {
    let at = world(s, point);
    let Some(Active::SymbolDraw(d)) = s.tools.active.as_mut() else { return at };
    let mut snapper = d.snapper;
    let (pos, anchor) = grid::best_snap(s, at, mods, &mut snapper, &|_| true);
    if let Some(Active::SymbolDraw(d)) = s.tools.active.as_mut() {
        d.snapper = snapper;
        d.cursor = Some((pos, anchor));
    }
    pos
}

pub fn moved(s: &mut State, point: [f32; 2], mods: rune::Mods) -> bool {
    snap(s, point, mods);
    true
}

/// A click adds a point; a press and a drag of a rectangle or a circle ends it on the release. A double click ends lines.
pub fn primary(s: &mut State, d: &Drag, tx: &mut Tx) {
    let at = snap(s, [d.x, d.y], tx.mods());
    let Some(Active::SymbolDraw(draw)) = s.tools.active.as_mut() else { return };
    let dragged = d.dx.hypot(d.dy) > DRAG_SLOP;
    let two_point = draw.kind.points() == Some(2);
    match d.phase {
        Phase::Down => {
            if draw.points.last() != Some(&at) {
                draw.points.push(at);
            }
        }
        Phase::Move => {}
        Phase::Up if d.cancelled() => {}
        Phase::Up if two_point && dragged && draw.points.len() == 1 => draw.points.push(at),
        Phase::Up if draw.kind == Kind::Polyline && d.clicks >= 2 => {
            finish(s, tx);
            return;
        }
        Phase::Up => return,
    }
    if draw.kind.points() == Some(draw.points.len()) {
        finish(s, tx);
    }
}

/// Enter ends lines.
pub fn on_key(s: &mut State, key: &Key, tx: &mut Tx) -> bool {
    let Some(Active::SymbolDraw(draw)) = &s.tools.active else { return false };
    if *key != Key::Enter || draw.kind != Kind::Polyline {
        return false;
    }
    finish(s, tx);
    true
}

/// Escape drops the points of the item under way, else leaves the tool.
pub fn cancel(s: &mut State) {
    match s.tools.active.as_mut() {
        Some(Active::SymbolDraw(draw)) if draw.drawing() => draw.points.clear(),
        _ => s.tools.active = None,
    }
}

fn library(p: V2) -> [i64; 2] {
    [i64::from(p.x) * 100, i64::from(p.y) * 100]
}

/// The direction from the connection point of a new pin to the body: toward the middle of the drawing.
fn facing(s: &State, at: V2) -> &'static str {
    let Some((lo, hi)) = s.symbol_editor.extent else { return "right" };
    let (dx, dy) = (at.x - (lo.x + hi.x) / 2, at.y - (lo.y + hi.y) / 2);
    match (dx.abs() >= dy.abs(), dx < 0, dy < 0) {
        (true, true, _) => "right",
        (true, false, _) => "left",
        (false, _, true) => "down",
        (false, _, false) => "up",
    }
}

/// The points collected so far become one engine command; the tool keeps running.
fn finish(s: &mut State, tx: &mut Tx) {
    let Some(Active::SymbolDraw(draw)) = s.tools.active.as_mut() else { return };
    let (kind, points) = (draw.kind, std::mem::take(&mut draw.points));
    if kind != Kind::Text {
        commit(s, kind, points);
        return;
    }
    if let Some(&at) = points.first() {
        s.open_symbol_form("lib_text.add", tx);
        if let Some(form) = s.palette.form.as_mut() {
            form.preset_point("at", library(at));
        }
    }
}

/// Adds the item that `points` describe to the open symbol and selects it.
pub(super) fn commit(s: &mut State, kind: Kind, mut points: Vec<V2>) {
    if kind == Kind::Polyline {
        points.dedup();
    }
    if points.len() < 2 && !matches!(kind, Kind::Pin | Kind::Text) {
        return;
    }
    let id = Kiid::random();
    let nm: Vec<[i64; 2]> = points.iter().map(|&p| library(p)).collect();
    let done = match kind {
        Kind::Pin => {
            let (unit, body_style) = (s.symbol_editor.unit, s.symbol_editor.body_style);
            let number = s.symbol_editor.next_pin.clone();
            let orientation = facing(s, points[0]);
            s.symbol_call("lib_pin.add", json!({ "id": id.to_string(), "at": nm[0], "number": number, "orientation": orientation, "unit": unit, "body_style": body_style }))
        }
        Kind::Text => false,
        shape => {
            let name = match shape {
                Kind::Rectangle => "rectangle",
                Kind::Circle => "circle",
                Kind::Arc => "arc",
                _ => "polyline",
            };
            s.symbol_call("lib_shape.add", json!({ "id": id.to_string(), "kind": name, "points": nm }))
        }
    };
    if done {
        s.select_symbol_part(id);
    }
}

fn arc(a: V2, m: V2, b: V2) -> Vec<[f64; 2]> {
    let (ax, ay, mx, my, bx, by) = (f64::from(a.x), f64::from(a.y), f64::from(m.x), f64::from(m.y), f64::from(b.x), f64::from(b.y));
    let d = 2.0 * (ax * (my - by) + mx * (by - ay) + bx * (ay - my));
    if d.abs() < 1e-6 {
        return vec![[ax, ay], [mx, my], [bx, by]];
    }
    let (a2, m2, b2) = (ax * ax + ay * ay, mx * mx + my * my, bx * bx + by * by);
    let cx = (a2 * (my - by) + m2 * (by - ay) + b2 * (ay - my)) / d;
    let cy = (a2 * (bx - mx) + m2 * (ax - bx) + b2 * (mx - ax)) / d;
    let radius = (ax - cx).hypot(ay - cy);
    let angle = |x: f64, y: f64| (y - cy).atan2(x - cx);
    let norm = |t: f64| t.rem_euclid(std::f64::consts::TAU);
    let start = angle(ax, ay);
    let to_end = norm(angle(bx, by) - start);
    let sweep = if norm(angle(mx, my) - start) <= to_end { to_end } else { to_end - std::f64::consts::TAU };
    (0..=ARC_STEPS).map(|k| {
        let t = start + sweep * k as f64 / ARC_STEPS as f64;
        [cx + radius * t.cos(), cy + radius * t.sin()]
    }).collect()
}

/// The item under way as the preview shows it, in canvas points.
fn preview(s: &State, draw: &Draw, cursor: V2) -> Shape {
    let c = &s.theme.c;
    let width = (LINE_WIDTH * super::canvas(s).points_per_nm).max(2.0) as f32;
    let color = c.accent.alpha(0.8);
    let line = |shape: Shape, a: V2, b: V2| shape.line(screen(s, a), screen(s, b), width, LineCap::Round, color);
    let world = |p: [f64; 2]| screen(s, V2::new(p[0].round() as i32, p[1].round() as i32));
    let mut shape = Shape::new();
    let mut points = draw.points.clone();
    points.push(cursor);
    match (draw.kind, draw.points.as_slice()) {
        (Kind::Rectangle, [first]) => {
            let corners = [*first, V2::new(cursor.x, first.y), cursor, V2::new(first.x, cursor.y)];
            shape = shape.stroke_with(corners.iter().map(|&p| screen(s, p)).collect::<Vec<_>>(), true, width, LineCap::Round, color);
        }
        (Kind::Circle, [centre]) => {
            let radius = f64::from(centre.x - cursor.x).hypot(f64::from(centre.y - cursor.y));
            let ring: Vec<[f32; 2]> = (0..=ARC_STEPS).map(|k| {
                let t = std::f64::consts::TAU * k as f64 / ARC_STEPS as f64;
                world([f64::from(centre.x) + radius * t.cos(), f64::from(centre.y) + radius * t.sin()])
            }).collect();
            shape = shape.stroke_with(ring, false, width, LineCap::Round, color);
        }
        (Kind::Arc, [start, mid]) => {
            shape = shape.stroke_with(arc(*start, *mid, cursor).into_iter().map(world).collect::<Vec<_>>(), false, width, LineCap::Round, color);
        }
        (Kind::Arc | Kind::Polyline, [_, ..]) => {
            for pair in points.windows(2) {
                shape = line(shape, pair[0], pair[1]);
            }
        }
        (Kind::Pin, _) => {
            let reach = match facing(s, cursor) {
                "right" => V2::new(PIN_LENGTH, 0),
                "left" => V2::new(-PIN_LENGTH, 0),
                "down" => V2::new(0, PIN_LENGTH),
                _ => V2::new(0, -PIN_LENGTH),
            };
            shape = line(shape, cursor, cursor + reach);
        }
        _ => {}
    }
    shape
}

/// The preview and the snap marker; with no cursor yet, nothing.
pub fn overlay(s: &State, draw: &Draw) -> Vec<El> {
    let Some((cursor, anchor)) = draw.cursor else { return Vec::new() };
    let c = &s.theme.c;
    let p = screen(s, cursor);
    let arm = 9.0;
    let cross = Shape::new().line([p[0] - arm, p[1]], [p[0] + arm, p[1]], 1.0, LineCap::Butt, c.accent).line([p[0], p[1] - arm], [p[0], p[1] + arm], 1.0, LineCap::Butt, c.accent);
    let mut out = vec![canvas(preview(s, draw, cursor)).key("draw-preview").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)), canvas(cross).key("draw-cursor").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))];
    out.extend(anchor.map(|a| grid::marker(s, a)));
    out
}
