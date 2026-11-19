// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (DrawLine, DrawRectangle, DrawCircle, DrawArc, drawShape and
// drawArc: the clicks, the cancel and delete-last-point steps, the width keys, the 45-degree limit of a rectangle and
// a circle), common/preview_items/two_point_assistant.cpp (the readout) and common/preview_items/arc_geom_manager.cpp
// (the arc posture), over the `board.add_*` commands of the engine.

use kelvin_engine::core::Call;
use kelvin_engine::core::pcb_draw::{arc_geometry, line_thickness};
use kelvin_engine::geom::V2;
use kelvin_engine::geom::geometry_utils::get_vector_snapped45;
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::layer::PcbLayerId;
use kelvin_engine::pcb::shape::{Shape as BoardShape, ShapeType};
use kelvin_engine::pcb::trigo::{EdaAngle, rotate_point_about};
use rune::{Drag, El, LineCap, Mods, Phase, Shape, canvas};
use serde_json::{Value, json};

use super::super::keymap::Action;
use super::super::model::LayerId;
use super::super::{State, View};
use super::grid::{self, Anchor, Snapper};
use super::measure::{ANGLE, dimension_label, readout, units};
use super::select::DRAG_SLOP;
use super::{Active, editor, screen, world};

/// `DRAWING_TOOL::WIDTH_STEP`: 0.1 mm.
const WIDTH_STEP: i32 = 100_000;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Line,
    Rectangle,
    Circle,
    Arc,
}

impl Kind {
    fn action(self) -> Action {
        match self {
            Kind::Line => Action::DrawLine,
            Kind::Rectangle => Action::DrawRectangle,
            Kind::Circle => Action::DrawCircle,
            Kind::Arc => Action::DrawArc,
        }
    }

    fn command(self) -> &'static str {
        match self {
            Kind::Line => "board.add_line",
            Kind::Rectangle => "board.add_rectangle",
            Kind::Circle => "board.add_circle",
            Kind::Arc => "board.add_arc",
        }
    }

    fn first(self) -> &'static str {
        match self {
            Kind::Line | Kind::Rectangle => "click the first point",
            Kind::Circle | Kind::Arc => "click the centre",
        }
    }
}

/// The state of the tool loop: the points that are placed (`twoPointMgr`'s origin, or the centre and the start of the
/// arc), the cursor, the segments of a line chain, and the posture of `ARC_GEOM_MANAGER`.
pub struct Draw {
    kind: Kind,
    snapper: Snapper,
    cursor: Option<(V2, Option<Anchor>)>,
    points: Vec<V2>,
    /// The end that follows the cursor, in the document's coordinates.
    end: V2,
    /// `aCommittedGraphics`: the segments of the chain that are committed.
    segments: Vec<(V2, V2)>,
    clockwise: bool,
    locked: bool,
    /// `m_stroke`'s width after the width keys, for the layer that it was set on.
    width: Option<(LayerId, i32)>,
}

impl Draw {
    pub fn new(kind: Kind) -> Draw {
        Draw { kind, snapper: Snapper::default(), cursor: None, points: Vec::new(), end: V2::ZERO, segments: Vec::new(), clockwise: false, locked: false, width: None }
    }

    pub fn started(&self) -> bool {
        !self.points.is_empty()
    }

    fn reset(&mut self) {
        self.points.clear();
        self.segments.clear();
        self.clockwise = false;
        self.locked = false;
    }
}

fn draw(s: &mut State) -> Option<&mut Draw> {
    match &mut s.tools.active {
        Some(Active::Draw(d)) => Some(d),
        _ => None,
    }
}

/// `PCB_ACTIONS::drawLine` and the other drawing actions: pushes the tool on the board. A drawing tool replaces the
/// tool that is on the stack.
pub fn start(s: &mut State, kind: Kind) {
    if s.ui.view != View::Board || s.engine.is_none() {
        return;
    }
    if let Some(d) = draw(s) {
        if d.kind != kind {
            *d = Draw::new(kind);
        }
        return;
    }
    super::selection_tool(s);
    s.tools.select.cancel();
    s.tools.active = Some(Active::Draw(Draw::new(kind)));
}

/// The layer that a shape commits on, and the width that it takes: `m_layer` and `m_stroke`.
fn layer(s: &State, d: &Draw) -> Option<(String, i32)> {
    let row = s.doc.layer(s.doc.active_layer)?;
    let base = || line_thickness(s.engine.as_ref().and_then(|e| e.project.as_ref()), PcbLayerId(i32::from(row.id.0)));
    let width = d.width.filter(|(id, _)| *id == row.id).map_or_else(base, |(_, width)| width);
    Some((row.name.clone(), width))
}

/// `drawShape`'s constraint of the end: a rectangle and a circle follow the cursor directly, and keep to 45 degrees
/// while Ctrl is held; a line and an arc follow `GetAngleSnapMode`, whose default is direct, and Ctrl ends the limit.
fn constrained(d: &Draw, at: V2, mods: Mods) -> V2 {
    match d.points.first() {
        Some(&origin) if matches!(d.kind, Kind::Rectangle | Kind::Circle) && mods.cmd => origin + get_vector_snapped45(at - origin, d.kind == Kind::Rectangle),
        _ => at,
    }
}

fn degrees(v: V2) -> f64 {
    EdaAngle::from_vector(f64::from(v.x), f64::from(v.y)).0.rem_euclid(360.0)
}

/// `ARC_GEOM_MANAGER::GetSubtended`.
fn subtended(start: f64, end: f64, clockwise: bool) -> f64 {
    let mut angle = end - start;
    if end <= start {
        angle += 360.0;
    }
    if clockwise {
        angle -= 360.0;
    }
    -angle
}

/// `ARC_GEOM_MANAGER::setEnd`: the posture follows the cursor until the arc is 90 degrees wide, then it stays.
fn follow_arc(d: &mut Draw) {
    let [origin, start] = d.points[..] else { return };
    let (start, end) = (degrees(start - origin), degrees(d.end - origin));
    if !d.locked {
        let mut ccw = end - start;
        if end <= start {
            ccw += 360.0;
        }
        let cw = (ccw - 360.0).abs();
        if ccw.min(cw) >= 90.0 {
            d.locked = true;
        } else {
            d.clockwise = cw < ccw;
        }
    } else if subtended(start, end, d.clockwise).abs() < 90.0 {
        d.locked = false;
    }
}

/// The pointer over the canvas: the cursor snaps and the end follows it.
pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let mut snapper = draw(s).map(|d| d.snapper).unwrap_or_default();
    let (cursor, anchor) = grid::best_snap(s, world(s, point), mods, &mut snapper, &|_| true);
    let at = editor(s).mirror(s, cursor);
    let Some(d) = draw(s) else { return false };
    d.snapper = snapper;
    d.cursor = Some((cursor, anchor));
    d.end = constrained(d, at, mods);
    if d.kind == Kind::Arc {
        follow_arc(d);
    }
    true
}

/// A click places a point; the click that completes a shape commits it. Dragging does nothing, as `drawShape` takes
/// clicks only.
pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    match d.phase {
        Phase::Down => {}
        Phase::Move => {
            moved(s, [d.x, d.y], mods);
        }
        Phase::Up if d.cancelled() => {}
        Phase::Up => {
            moved(s, [d.x, d.y], mods);
            if d.dx.hypot(d.dy) <= DRAG_SLOP {
                click(s, d.clicks >= 2);
            }
        }
    }
}

/// Whether an existing shape has an end at `at`: `grid.GetSnapped()` is a `PCB_SHAPE` there.
fn on_shape_end(s: &State, at: V2) -> bool {
    let Some((_, board)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()) else { return false };
    board.drawings.iter().any(|item| matches!(item, Drawing::Shape(shape) if shape.base.start == at || shape.base.end == at))
}

fn click(s: &mut State, double: bool) {
    let Some(d) = draw(s) else { return };
    let (kind, end) = (d.kind, d.end);
    let snapped = d.cursor.is_some_and(|(_, anchor)| anchor.is_some());
    let Some(&origin) = d.points.first() else {
        d.points.push(end);
        return;
    };
    match kind {
        Kind::Line => {
            if end == origin || double {
                d.reset();
                return;
            }
            let closing = snapped && on_shape_end(s, end);
            commit(s, json!({ "start": at_json(origin), "end": at_json(end) }));
            let Some(d) = draw(s) else { return };
            d.segments.push((origin, end));
            if closing {
                d.reset();
            } else {
                d.points = vec![end];
            }
        }
        Kind::Rectangle | Kind::Circle => {
            if end == origin {
                d.reset();
                return;
            }
            let args = if kind == Kind::Rectangle { json!({ "start": at_json(origin), "end": at_json(end) }) } else { json!({ "center": at_json(origin), "point": at_json(end) }) };
            d.reset();
            commit(s, args);
        }
        Kind::Arc if d.points.len() == 1 => {
            if end != origin {
                d.points.push(end);
                d.locked = false;
            }
        }
        Kind::Arc => {
            let start = d.points[1];
            if degrees(end - origin) == degrees(start - origin) {
                return;
            }
            let args = json!({ "center": at_json(origin), "start": at_json(start), "end": at_json(end), "clockwise": !d.clockwise });
            d.reset();
            commit(s, args);
        }
    }
}

fn at_json(p: V2) -> Value {
    json!([p.x, p.y])
}

/// `commit.Add( graphic ); commit.Push( ... )`: one command, one undo step, on the active layer.
fn commit(s: &mut State, mut args: Value) {
    let Some(Active::Draw(d)) = &s.tools.active else { return };
    let Some((name, width)) = layer(s, d) else { return };
    let kind = d.kind;
    let overridden = d.width.is_some_and(|(id, _)| id == s.doc.active_layer);
    args["layer"] = json!(name);
    if overridden {
        args["width"] = json!(width);
    }
    s.engine_call(Call { command: kind.command().into(), args });
}

/// Escape: a shape that is started ends and the tool stays; a second Escape leaves the tool.
pub fn cancel(s: &mut State) {
    match draw(s) {
        Some(d) if d.started() => d.reset(),
        _ => s.tools.active = None,
    }
}

/// `deleteLastPoint`: a line chain goes back one committed segment, an arc one point; a shape with nothing to take back
/// ends.
fn delete_last_point(s: &mut State) {
    let Some(d) = draw(s) else { return };
    if !d.started() {
        return;
    }
    match d.kind {
        Kind::Line if d.segments.last().is_some() => {
            let (origin, end) = d.segments.pop().expect("a segment was just seen");
            d.points = vec![origin];
            d.end = end;
            s.history(false);
        }
        Kind::Arc if d.points.len() > 1 => {
            d.points.pop();
            d.locked = false;
        }
        _ => d.reset(),
    }
}

/// The actions of the drawing tool. True when the tool took the action.
pub fn action(s: &mut State, a: Action) -> bool {
    let kind = match a {
        Action::DrawLine => Kind::Line,
        Action::DrawRectangle => Kind::Rectangle,
        Action::DrawCircle => Kind::Circle,
        Action::DrawArc => Kind::Arc,
        _ => return tool_action(s, a),
    };
    start(s, kind);
    true
}

fn tool_action(s: &mut State, a: Action) -> bool {
    let Some(d) = draw(s) else { return false };
    let (started, arc) = (d.started(), d.kind == Kind::Arc);
    match a {
        Action::DrawDeleteLastPoint | Action::RouteUndoSegment => delete_last_point(s),
        Action::Undo if started => d.reset(),
        Action::DrawArcPosture | Action::RouteSwitchPosture if arc => {
            d.clockwise = !d.clockwise;
            d.locked = true;
        }
        Action::DrawArcPosture | Action::RouteSwitchPosture => {}
        Action::DrawWidthUp | Action::DrawWidthDown => {
            let id = s.doc.active_layer;
            if let Some(Active::Draw(d)) = &s.tools.active
                && let Some((_, width)) = layer(s, d)
            {
                let next = if a == Action::DrawWidthUp { width + WIDTH_STEP } else { width - WIDTH_STEP };
                if next > 0 && (a == Action::DrawWidthUp || width > WIDTH_STEP) {
                    if let Some(d) = draw(s) {
                        d.width = Some((id, next));
                    }
                }
            }
        }
        _ => return false,
    }
    true
}

/// The tool name and what the next click does, for the status strip: the layer and the width are always in it.
pub fn status(s: &State, d: &Draw) -> String {
    let name = s.keymap.binding(d.kind.action()).name.clone();
    let Some((layer, width)) = self::layer(s, d) else { return name };
    let width = dimension_label("", f64::from(width), units(s), true);
    let next = match (d.kind, d.points.len()) {
        (_, 0) => d.kind.first(),
        (Kind::Line, _) => "click the next point · double-click or Esc to finish",
        (Kind::Rectangle, _) => "click the opposite corner",
        (Kind::Circle, _) => "click a point on the circle",
        (Kind::Arc, 1) => "click the start of the arc",
        (Kind::Arc, _) => "click the end of the arc · / switches the direction",
    };
    format!("{name} · {layer} · {width} · {next}")
}

/// A preview stroke over a dark halo, so that it reads over copper of its own colour.
fn halo_stroke(shape: Shape, points: Vec<[f32; 2]>, closed: bool, width: f32, ink: rune::Color, halo: rune::Color) -> Shape {
    shape.stroke_with(points.clone(), closed, width + 4.0, LineCap::Round, halo).stroke_with(points, closed, width, LineCap::Round, ink)
}

fn circle(center: [f32; 2], radius: f32) -> Vec<[f32; 2]> {
    let n = (radius.sqrt() * 8.0).clamp(32.0, 256.0) as usize;
    (0..n)
        .map(|k| {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        })
        .collect()
}

/// The arc that `updateArcFromConstructionMgr` writes, as document points from its start to its end.
fn arc_points(origin: V2, start: V2, end: V2, clockwise: bool) -> Option<Vec<V2>> {
    let (arc_start, arc_end) = arc_geometry(origin, start, end, clockwise).ok()?;
    let mut shape = BoardShape::new(ShapeType::Arc);
    (shape.base.arc_center, shape.base.start, shape.base.end) = (origin, arc_start, arc_end);
    let sweep = shape.base.arc_angle().0;
    let steps = 96;
    Some((0..=steps).map(|k| rotate_point_about(arc_start, origin, EdaAngle(-sweep * f64::from(k) / f64::from(steps)))).collect())
}

/// The preview of the shape and its readout, `TWO_POINT_ASSISTANT` and `ARC_ASSISTANT`.
pub fn overlay(s: &State, d: &Draw) -> Vec<El> {
    let c = &s.theme.c;
    let mut out = Vec::new();
    if let Some((_, Some(anchor))) = d.cursor {
        out.push(grid::marker(s, anchor));
    }
    let Some(&origin) = d.points.first() else { return out };
    let scale = super::canvas(s).points_per_nm as f32;
    let to_screen = |p: V2| screen(s, editor(s).mirror(s, p));
    let view = |p: V2| editor(s).mirror(s, p);
    let halo = rune::Color { a: 0.7, ..c.ground };
    let Some((_, width)) = layer(s, d) else { return out };
    let ink = rune::Color { a: 0.8, ..s.layer_color(s.doc.active_layer) };
    let stroke = (width as f32 * scale).max(1.0);
    let guide = rune::Color { a: 0.6, ..c.accent };
    let end = d.end;
    let mut shape = Shape::new();
    let strings: Vec<String>;
    let vector = end - origin;
    let (dx, dy) = (f64::from(vector.x), f64::from(vector.y));
    match d.kind {
        Kind::Line => {
            shape = halo_stroke(shape, vec![to_screen(origin), to_screen(end)], false, stroke, ink, halo);
            let angle = -dy.atan2(dx).to_degrees();
            strings = vec![dimension_label("l", dx.hypot(dy), units(s), true), dimension_label(ANGLE, angle, EdaUnits::Degrees, true)];
        }
        Kind::Rectangle => {
            let corners = [origin, V2::new(end.x, origin.y), end, V2::new(origin.x, end.y)].map(to_screen).to_vec();
            shape = halo_stroke(shape, corners, true, stroke, ink, halo);
            strings = vec![dimension_label("x", dx.abs(), units(s), true), dimension_label("y", dy.abs(), units(s), true)];
        }
        Kind::Circle => {
            let radius = (dx.hypot(dy) as f32) * scale;
            shape = halo_stroke(shape, circle(to_screen(origin), radius), true, stroke, ink, halo);
            shape = shape.line(to_screen(origin), to_screen(end), 1.0, LineCap::Butt, guide);
            strings = vec![dimension_label("r", dx.hypot(dy), units(s), true)];
        }
        Kind::Arc => {
            let first = d.points.get(1).copied();
            shape = shape.line(to_screen(origin), to_screen(first.unwrap_or(end)), 1.0, LineCap::Butt, guide);
            let Some(start) = first else {
                let radius = dx.hypot(dy);
                shape = shape.stroke_with(circle(to_screen(origin), radius as f32 * scale), true, 1.0, LineCap::Butt, guide);
                let first_angle = (-degrees(vector)).rem_euclid(360.0);
                let strings = vec![dimension_label("r", radius, units(s), true), dimension_label(ANGLE, first_angle, EdaUnits::Degrees, true)];
                out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
                out.push(readout(s, strings, view(origin), view(end), to_screen(end)));
                return out;
            };
            let radius = f64::from((start - origin).euclidean_norm());
            let reach = if dx == 0.0 && dy == 0.0 { 1.0 } else { radius / dx.hypot(dy) };
            let ray = origin + V2::new((dx * reach) as i32, (dy * reach) as i32);
            shape = shape.line(to_screen(origin), to_screen(ray), 1.0, LineCap::Butt, guide);
            if let Some(points) = arc_points(origin, start, end, d.clockwise) {
                shape = halo_stroke(shape, points.into_iter().map(to_screen).collect::<Vec<_>>(), false, stroke, ink, halo);
            }
            let (start_angle, end_angle) = (degrees(start - origin), degrees(end - origin));
            let sweep = subtended(start_angle, end_angle, d.clockwise);
            let first_angle = -(start_angle - if d.clockwise { 360.0 } else { 0.0 });
            let last_angle = (first_angle + sweep + 180.0).rem_euclid(360.0) - 180.0;
            strings = vec![dimension_label("sweep", sweep, EdaUnits::Degrees, true), dimension_label(ANGLE, last_angle, EdaUnits::Degrees, true)];
        }
    }
    out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    if vector != V2::ZERO {
        out.push(readout(s, strings, view(origin), view(end), to_screen(end)));
    }
    out
}

/// The scenes of the drawing tools, which bring a tool to the state that the scene names, on the silkscreen layer and
/// around the centre of the view: `idle` (pushed, waiting), `started` (a rectangle, a circle, an arc or a line chain
/// with its points placed and the end following the cursor), `arc-radius` (centre placed, the cursor sets the start),
/// and `commit` (the shape is committed).
pub fn scene(s: &mut State, kind: Kind, state: &str) {
    s.ui.view = View::Board;
    if let Some(row) = s.doc.layers.iter().find(|l| l.name == "F.Silkscreen") {
        s.doc.active_layer = row.id;
    }
    let mut d = Draw::new(kind);
    let centre = s.canvases[super::super::BOARD].center;
    let at = |x: f64, y: f64| V2::new((centre[0] + x * 1e6) as i32, (centre[1] + y * 1e6) as i32);
    match (state, kind) {
        ("idle", _) => {}
        ("arc-radius", _) => {
            d.points = vec![at(0.0, 0.0)];
            d.end = at(9.0, -6.0);
        }
        (_, Kind::Line) if state == "commit" => {
            d.points = vec![at(-12.0, 6.0)];
            d.end = at(10.0, -4.0);
        }
        (_, Kind::Line) => {
            d.points = vec![at(10.0, 8.0)];
            d.segments = vec![(at(-12.0, 6.0), at(-2.0, -4.0)), (at(-2.0, -4.0), at(10.0, 8.0))];
            d.end = at(18.0, -2.0);
        }
        (_, Kind::Rectangle) => {
            d.points = vec![at(-12.0, -8.0)];
            d.end = at(12.0, 8.0);
        }
        (_, Kind::Circle) => {
            d.points = vec![at(0.0, 0.0)];
            d.end = at(10.0, 6.0);
        }
        (_, Kind::Arc) => {
            d.points = vec![at(0.0, 0.0), at(10.0, 0.0)];
            d.end = at(-6.0, -8.0);
            d.clockwise = false;
        }
    }
    s.tools.active = Some(Active::Draw(d));
    if state == "commit" {
        click(s, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arc_keeps_its_posture_until_it_is_ninety_degrees_wide() {
        let mut d = Draw::new(Kind::Arc);
        d.points = vec![V2::new(0, 0), V2::new(1000, 0)];
        d.end = V2::new(0, -1000);
        follow_arc(&mut d);
        assert!(!d.clockwise && d.locked, "ninety degrees or more locks the posture that is set");
        d.locked = false;
        d.end = V2::new(1000, -300);
        follow_arc(&mut d);
        assert!(!d.locked);
    }

    #[test]
    fn a_rectangle_keeps_to_the_diagonal_with_ctrl() {
        let mut d = Draw::new(Kind::Rectangle);
        d.points = vec![V2::new(0, 0)];
        let mods = Mods { cmd: true, ..Mods::default() };
        assert_eq!(constrained(&d, V2::new(1000, 400), mods), V2::new(1000, 1000));
        assert_eq!(constrained(&d, V2::new(1000, 400), Mods::default()), V2::new(1000, 400));
    }
}
