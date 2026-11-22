// Port of KiCad 10.0.8 pcbnew/tools/pcb_point_editor.cpp: PCB_POINT_EDITOR::Main (the handles of the one selected shape or zone follow the selection; a press on a handle drags it, snapped to the grid, and the release ends one edit; cancel puts the shape back).

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use rune::{Drag, El, LineCap, Mods, Phase, Shape, canvas};
use serde_json::{Value, json};

use super::grid::{self, Snapper};
use super::{Active, screen, world};
use super::board;
use crate::shell::{State, View};

const HANDLE_MARGIN: f64 = 8.0;
const HANDLE_HALF: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Point(usize),
    Line(usize),
}

pub struct PointEdit {
    id: Kiid,
    target: Target,
    steps: usize,
    snapper: Snapper,
}

fn editable_item(s: &State) -> Option<Kiid> {
    if s.ui.view != View::Board || board::host(s).is_none_or(|host| host.footprint_editor) {
        return None;
    }
    let mut ids = s.selected.iter();
    let id = *ids.next()?;
    ids.next().is_none().then_some(id)
}

fn position(value: &Value) -> Option<V2> {
    let pair = value.as_array()?;
    Some(V2::new(i32::try_from(pair.first()?.as_i64()?).ok()?, i32::try_from(pair.get(1)?.as_i64()?).ok()?))
}

pub fn handles(s: &State) -> Vec<(Target, V2)> {
    let Some(id) = editable_item(s) else { return Vec::new() };
    handles_of(s, id)
}

fn handles_of(s: &State, id: Kiid) -> Vec<(Target, V2)> {
    let Some(engine) = s.engine.as_ref() else { return Vec::new() };
    let Ok(found) = engine.query("board_item.edit_points", &json!({ "id": id.to_string() })) else { return Vec::new() };
    let points = found["points"].as_array().into_iter().flatten().filter_map(position).enumerate().map(|(index, at)| (Target::Point(index), at));
    let lines = found["lines"].as_array().into_iter().flatten().enumerate().filter_map(|(index, line)| Some((Target::Line(index), position(&line["center"])?)));
    points.chain(lines).collect()
}

pub fn hit(s: &State, point: [f32; 2]) -> Option<(Kiid, Target)> {
    let id = editable_item(s)?;
    let margin = HANDLE_MARGIN;
    handles_of(s, id)
        .into_iter()
        .map(|(target, at)| {
            let shown = screen(s, at);
            (target, f64::from(shown[0] - point[0]).hypot(f64::from(shown[1] - point[1])))
        })
        .filter(|(_, distance)| *distance <= margin)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(target, _)| (id, target))
}

pub fn begin(s: &mut State, press: [f32; 2]) -> bool {
    let Some((id, target)) = hit(s, press) else { return false };
    s.tools.active = Some(Active::PointEdit(PointEdit { id, target, steps: 0, snapper: Snapper::default() }));
    true
}

pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let Some(Active::PointEdit(edit)) = &s.tools.active else { return false };
    let (id, target, steps) = (edit.id, edit.target, edit.steps);
    let mut snapper = edit.snapper.clone();
    let kind = grid::selection_grid(s, &[id]);
    let (to, _) = grid::best_snap_on(s, world(s, point), mods, &mut snapper, &|other| other != id, kind);
    let arc_mode = match s.ui.pcbnew.editing_arc_edit_mode {
        1 => "keep_endpoints_or_start_direction",
        2 => "keep_center_ends_adjust_angle",
        _ => "keep_center_adjust_angle_radius",
    };
    let mut args = json!({ "id": id.to_string(), "to": [to.x, to.y], "arc_mode": arc_mode });
    match target {
        Target::Point(index) => args["point"] = json!(index),
        Target::Line(index) => args["line"] = json!(index),
    }
    let call = Call { command: "board_item.move_point".into(), args };
    let applied = if steps == 0 { s.engine_apply(call) } else { s.engine_apply_with(call, true) };
    match applied {
        Ok(_) => {
            if let Some(Active::PointEdit(edit)) = &mut s.tools.active {
                edit.snapper = snapper;
                edit.steps = steps + 1;
            }
            true
        }
        Err(message) => {
            s.tools.active = None;
            s.toast("Point editor", message, false);
            false
        }
    }
}

pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    match d.phase {
        Phase::Down => {}
        Phase::Move => {
            moved(s, [d.x, d.y], mods);
        }
        Phase::Up if d.cancelled() => cancel(s),
        Phase::Up => s.tools.active = None,
    }
}

pub fn cancel(s: &mut State) {
    let Some(Active::PointEdit(edit)) = s.tools.active.take() else { return };
    if edit.steps > 0 {
        let _ = s.history_apply(false);
    }
}

pub fn overlay(s: &State) -> Vec<El> {
    let handles = handles(s);
    if handles.is_empty() {
        return Vec::new();
    }
    let c = &s.theme.c;
    let mut shape = Shape::new();
    for (_, at) in handles {
        let [x, y] = screen(s, at);
        let square = vec![[x - HANDLE_HALF, y - HANDLE_HALF], [x + HANDLE_HALF, y - HANDLE_HALF], [x + HANDLE_HALF, y + HANDLE_HALF], [x - HANDLE_HALF, y + HANDLE_HALF]];
        shape = shape.fill(square.clone(), c.overlay).stroke_with(square, true, 1.5, LineCap::Butt, c.accent);
    }
    vec![canvas(shape).key("point-handles").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))]
}

pub fn scene(s: &mut State) {
    s.set_view(View::Board);
    let Some(middle) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.footprints.first().map(|footprint| footprint.pos)) else { return };
    let viewport = s.canvases[crate::shell::BOARD].viewport();
    let zoom = if viewport[0] > 0.0 { viewport[0] / 60_000_000.0 } else { 2e-5 };
    s.canvases[crate::shell::BOARD].jump_to(([f64::from(middle.x), f64::from(middle.y)], zoom));
    let call = Call { command: "board.add_rectangle".into(), args: json!({ "layer": "F.SilkS", "start": [middle.x - 8_000_000, middle.y - 5_000_000], "end": [middle.x + 8_000_000, middle.y + 5_000_000] }) };
    if s.engine_apply(call).is_err() {
        return;
    }
    s.set_selection(std::collections::HashSet::from([s.last_added[0]]));
    let corner = V2::new(middle.x + 8_000_000, middle.y + 5_000_000);
    if begin(s, screen(s, corner)) {
        moved(s, screen(s, V2::new(corner.x + 6_000_000, corner.y + 4_000_000)), Mods::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

    fn board_state() -> Option<State> {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return None;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
        Some(s)
    }

    fn drawn(s: &mut State, command: &str, args: Value) -> Kiid {
        let mut args = args;
        if args.get("layer").is_none() {
            args["layer"] = json!("F.SilkS");
        }
        s.engine_apply(Call { command: command.into(), args }).expect("the shape is added");
        let id = s.last_added[0];
        s.set_selection(HashSet::from([id]));
        id
    }

    fn points(s: &State, id: Kiid) -> Vec<V2> {
        handles_of(s, id).into_iter().filter_map(|(target, at)| matches!(target, Target::Point(_)).then_some(at)).collect()
    }

    fn center_view(s: &mut State, at: V2) {
        let index = crate::shell::BOARD;
        let (_, zoom) = s.canvases[index].destination();
        s.canvases[index].jump_to(([f64::from(at.x), f64::from(at.y)], zoom));
    }

    fn drag_point_by(s: &mut State, id: Kiid, index: usize, by: V2) -> V2 {
        let handle = points(s, id)[index];
        let wanted = handle + by;
        assert!(begin(s, screen(s, handle)), "a press on the handle begins the point edit");
        assert!(moved(s, screen(s, wanted), Mods::default()));
        points(s, id)[index]
    }

    #[test]
    fn dragging_a_point_of_a_rectangle_a_circle_a_line_an_arc_a_polygon_and_a_zone_moves_that_point_and_one_undo_restores_the_shape() {
        let Some(mut s) = board_state() else { return };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let grid = i32::try_from(s.grid()).expect("the grid fits");
        let step = V2::new(grid * 4, grid * 3);
        let at = |x: i32, y: i32| json!([origin.x + x * grid * 8, origin.y + y * grid * 8]);
        let cases = [
            ("board.add_rectangle", json!({ "start": at(0, 0), "end": at(4, 3) }), 2),
            ("board.add_circle", json!({ "center": at(0, 0), "point": at(3, 0) }), 1),
            ("board.add_line", json!({ "start": at(0, 0), "end": at(5, 1) }), 1),
            ("board.add_polygon", json!({ "points": [at(0, 0), at(4, 0), at(4, 4), at(0, 4)] }), 2),
            ("board.add_arc", json!({ "center": at(0, 0), "start": at(3, 0), "end": at(0, 3), "clockwise": false }), 0),
            ("board.add_zone", json!({ "layer": "F.Cu", "points": [at(0, 0), at(4, 0), at(4, 4), at(0, 4)] }), 2),
        ];
        for (command, args, index) in cases {
            let id = drawn(&mut s, command, args);
            let before = points(&s, id);
            assert!(before.len() > index, "{command} has the edit point {index}");
            let after = drag_point_by(&mut s, id, index, step);
            let reached = points(&s, id);
            assert_ne!(reached[index], before[index], "{command}: the point moved");
            assert!((after.x - (before[index].x + step.x)).abs() <= grid && (after.y - (before[index].y + step.y)).abs() <= grid, "{command}: the point follows the pointer, snapped to the grid");
            s.tools.active = None;
            s.history_apply(false).expect("one undo");
            assert_eq!(points(&s, id), before, "{command}: one undo puts the shape back");
        }
    }

    #[test]
    fn cancel_during_the_drag_puts_the_shape_back_and_only_one_selected_shape_has_handles() {
        let Some(mut s) = board_state() else { return };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let grid = i32::try_from(s.grid()).expect("the grid fits");
        let id = drawn(&mut s, "board.add_rectangle", json!({ "start": [origin.x, origin.y], "end": [origin.x + grid * 32, origin.y + grid * 24] }));
        let before = points(&s, id);
        drag_point_by(&mut s, id, 2, V2::new(grid * 4, grid * 4));
        assert_ne!(points(&s, id), before);
        cancel(&mut s);
        assert!(s.tools.active.is_none());
        assert_eq!(points(&s, id), before, "cancel restores the rectangle");

        s.set_selection(HashSet::new());
        assert!(handles(&s).is_empty(), "no selection, no handles");
        let other = drawn(&mut s, "board.add_line", json!({ "start": [origin.x, origin.y], "end": [origin.x + grid * 16, origin.y] }));
        s.set_selection(HashSet::from([id, other]));
        assert!(handles(&s).is_empty(), "two selected items have no handles");
    }

    #[test]
    fn cycle_arc_edit_mode_steps_through_the_three_modes_and_the_arc_handles_follow_the_mode() {
        use crate::shell::keymap::Action;
        let Some(mut s) = board_state() else { return };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let grid = i32::try_from(s.grid()).expect("the grid fits");
        let at = |x: i32, y: i32| json!([origin.x + x * grid * 8, origin.y + y * grid * 8]);
        let id = drawn(&mut s, "board.add_arc", json!({ "center": at(0, 0), "start": at(3, 0), "end": at(0, 3), "clockwise": false }));
        assert_eq!(s.ui.pcbnew.editing_arc_edit_mode, 0, "the default mode keeps the center and adjusts angle and radius");
        let mut order = Vec::new();
        let mut results = Vec::new();
        for _ in 0..3 {
            let before = points(&s, id);
            drag_point_by(&mut s, id, 0, V2::new(grid * 6, grid * 5));
            results.push(points(&s, id));
            s.tools.active = None;
            s.history_apply(false).expect("one undo");
            assert_eq!(points(&s, id), before);
            s.run(Action::CycleArcEditMode);
            order.push(s.ui.pcbnew.editing_arc_edit_mode);
        }
        assert_eq!(order, [2, 1, 0], "KiCad cycles center-and-radius, then endpoints, then back");
        assert!(results[0] != results[1] && results[1] != results[2] && results[0] != results[2], "each mode moves the arc differently");
    }
}
