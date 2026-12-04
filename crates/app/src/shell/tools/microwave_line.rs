// Port of KiCad 10.0.8 pcbnew/microwave/microwave_tool.cpp MICROWAVE_TOOL::drawMicrowaveInductor (the first click or the start of a drag sets the origin, the second click or the end of the drag sets the end and asks for the inductor between the two points, the tool starts again) with the preview of common/preview_items/centreline_rect_item.cpp (a rectangle of aspect 0.5 along the centre line).

use kelvin_engine::geom::V2;
use kelvin_engine::geom::geometry_utils::get_vector_snapped45;
use rune::{Color, Drag, El, LineCap, Mods, Phase, Shape, canvas};

use super::super::State;
use super::grid::{self, Anchor, Snapper};
use super::{Active, screen, world};

const ASPECT: f64 = 0.5;
const DRAG_SLOP: f32 = 4.0;
const COMMAND: &str = "board.add_microwave_inductor";

#[derive(Default)]
pub struct Line {
    origin: Option<V2>,
    end: V2,
    snapper: Snapper,
    cursor: Option<(V2, Option<Anchor>)>,
}

impl Line {
    pub fn started(&self) -> bool {
        self.origin.is_some()
    }

    pub fn cancel(&mut self) {
        self.origin = None;
    }

    fn set_end(&mut self, at: V2, mods: Mods) {
        let Some(origin) = self.origin else { return };
        self.end = if mods.shift { origin + get_vector_snapped45(at - origin, false) } else { at };
    }
}

pub fn start(s: &mut State) {
    if s.ui.view != super::super::View::Board || matches!(s.tools.active, Some(Active::MicrowaveLine(_))) {
        return;
    }
    s.tools.select.cancel();
    s.tools.active = Some(Active::MicrowaveLine(Line::default()));
}

fn snap(s: &mut State, point: [f32; 2], mods: Mods) -> V2 {
    let at = world(s, point);
    let Some(Active::MicrowaveLine(line)) = s.tools.active.as_mut() else { return at };
    let mut snapper = line.snapper.clone();
    let (pos, anchor) = grid::best_snap(s, at, mods, &mut snapper, &|_| true);
    if let Some(Active::MicrowaveLine(line)) = s.tools.active.as_mut() {
        line.snapper = snapper;
        line.cursor = Some((pos, anchor));
    }
    pos
}

pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    match d.phase {
        Phase::Down => {}
        Phase::Move if d.dx.hypot(d.dy) <= DRAG_SLOP => {}
        Phase::Move => {
            let at = snap(s, [d.x, d.y], mods);
            let Some(Active::MicrowaveLine(line)) = s.tools.active.as_mut() else { return };
            if line.started() {
                line.set_end(at, mods);
            } else {
                begin(line, at);
            }
        }
        Phase::Up if d.cancelled() => {}
        Phase::Up => click(s, [d.x, d.y], mods),
    }
}

pub fn click(s: &mut State, point: [f32; 2], mods: Mods) {
    let at = snap(s, point, mods);
    let Some(Active::MicrowaveLine(line)) = s.tools.active.as_mut() else { return };
    if line.started() {
        line.set_end(at, mods);
        finish(s);
    } else {
        begin(line, at);
    }
}

fn begin(line: &mut Line, at: V2) {
    line.origin = Some(at);
    line.end = at;
}

pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let at = snap(s, point, mods);
    if let Some(Active::MicrowaveLine(line)) = s.tools.active.as_mut() {
        line.set_end(at, mods);
    }
    true
}

fn finish(s: &mut State) {
    let Some(Active::MicrowaveLine(line)) = s.tools.active.as_mut() else { return };
    let Some(origin) = line.origin.take() else { return };
    let end = line.end;
    let (origin, end) = (super::editor(s).mirror(s, origin), super::editor(s).mirror(s, end));
    s.ui.palette_open = true;
    super::super::palette::open_form(s, COMMAND);
    if let Some(form) = s.palette.form.as_mut() {
        form.fill("start", &format!("{}, {}", origin.x, origin.y));
        form.fill("end", &format!("{}, {}", end.x, end.y));
    }
    super::super::palette::form::check(s);
}

pub fn cancel(s: &mut State) {
    match s.tools.active.as_mut() {
        Some(Active::MicrowaveLine(line)) if line.started() => line.cancel(),
        _ => s.tools.active = None,
    }
}

pub fn status(line: &Line) -> &'static str {
    if line.started() {
        "Draw Microwave Lines · click the end of the line · Esc starts again"
    } else {
        "Draw Microwave Lines · click the start of the line · Esc ends"
    }
}

fn outline(origin: V2, end: V2) -> [[f64; 2]; 4] {
    let start = [f64::from(origin.x), f64::from(origin.y)];
    let mut along = [f64::from(end.x - origin.x), f64::from(end.y - origin.y)];
    if along == [0.0, 0.0] {
        along[0] = 1.0;
    }
    let side = [-along[1] * ASPECT, along[0] * ASPECT];
    let first = [start[0] + side[0] / 2.0, start[1] + side[1] / 2.0];
    let second = [first[0] + along[0], first[1] + along[1]];
    let third = [second[0] - side[0], second[1] - side[1]];
    let fourth = [third[0] - along[0], third[1] - along[1]];
    [first, second, third, fourth]
}

pub fn overlay(s: &State, line: &Line) -> Vec<El> {
    let mut out = Vec::new();
    out.extend(grid::guides(s, &line.snapper));
    if let Some((_, Some(anchor))) = line.cursor {
        out.push(grid::marker(s, anchor));
    }
    let Some(origin) = line.origin else { return out };
    let stroke = Color { a: 1.0, ..s.theme.c.accent };
    let fill = Color { a: 0.3, ..s.theme.c.accent };
    let corners: Vec<[f32; 2]> = outline(origin, line.end).iter().map(|point| screen(s, V2::new(point[0].round() as i32, point[1].round() as i32))).collect();
    let shape = Shape::new().fill(corners.clone(), fill).line(screen(s, origin), screen(s, line.end), 1.0, LineCap::Butt, stroke).stroke_with(corners, true, 1.0, LineCap::Butt, stroke);
    out.push(canvas(shape).key("microwave-line").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_rectangle_runs_along_the_centre_line_at_half_its_length() {
        let corners = outline(V2::new(0, 0), V2::new(4_000_000, 0));
        assert_eq!(corners, [[0.0, 1_000_000.0], [4_000_000.0, 1_000_000.0], [4_000_000.0, -1_000_000.0], [0.0, -1_000_000.0]]);
    }
}
