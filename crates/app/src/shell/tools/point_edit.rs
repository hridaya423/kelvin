// Port of KiCad 10.0.8 pcbnew/tools/pcb_point_editor.cpp (the grips of the selected shape or zone and the drag of one grip).

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::settings::pcbnew_settings::PcbnewSettings;
use kelvin_engine::action::grid_helper::GridHelperGrids;
use rune::{Drag, El, LineCap, Phase, Shape, Tx, canvas};
use serde_json::{Value, json};

use super::super::{State, View};
use super::grid::{self, Snapper};
use super::{board, screen, world};

const GRIP_RADIUS: f32 = 8.0;
const GRIP_SIZE: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grip {
    Point(usize),
    Line(usize),
}

pub struct PointEdit {
    id: Kiid,
    grip: Grip,
    started: bool,
    snapper: Snapper,
}

fn arc_mode(settings: &PcbnewSettings) -> &'static str {
    match settings.editing_arc_edit_mode {
        1 => "keep_endpoints_or_start_direction",
        2 => "keep_center_ends_adjust_angle",
        _ => "keep_center_adjust_angle_radius",
    }
}

fn editable(s: &State) -> Option<Kiid> {
    if s.ui.view != View::Board || s.tools.active.is_some() {
        return None;
    }
    let [id] = s.shown_selection()[..] else { return None };
    let board = &s.engine.as_ref()?.design().board.as_ref()?.1;
    let shape = board.drawings.iter().any(|drawing| matches!(drawing, Drawing::Shape(shape) if shape.uuid == id && !shape.locked));
    (shape || board.zones.iter().any(|zone| zone.uuid == id && !zone.locked)).then_some(id)
}

fn grips(s: &State) -> Vec<(Grip, V2)> {
    let Some(id) = editable(s) else { return Vec::new() };
    let Ok(listed) = s.engine.as_ref().expect("an editable item has an engine").query("board_item.edit_points", &json!({ "id": id.to_string() })) else { return Vec::new() };
    let point = |value: &Value| Some(V2::new(i32::try_from(value.get(0)?.as_i64()?).ok()?, i32::try_from(value.get(1)?.as_i64()?).ok()?));
    let points = listed["points"].as_array().into_iter().flatten().enumerate().filter_map(|(index, value)| Some((Grip::Point(index), point(value)?)));
    let lines = listed["lines"].as_array().into_iter().flatten().enumerate().filter_map(|(index, line)| Some((Grip::Line(index), point(&line["center"])?)));
    points.chain(lines).collect()
}

pub fn begin(s: &mut State, start: [f32; 2]) -> bool {
    let Some(id) = editable(s) else { return false };
    let near = |&(_, at): &(Grip, V2)| {
        let on_screen = screen(s, board::mirror(s, at));
        (on_screen[0] - start[0]).hypot(on_screen[1] - start[1]) <= GRIP_RADIUS
    };
    let Some((grip, _)) = grips(s).into_iter().find(near) else { return false };
    s.tools.select.point_edit = Some(PointEdit { id, grip, started: false, snapper: Snapper::default() });
    true
}

pub fn drag(s: &mut State, d: &Drag, tx: &mut Tx) {
    match d.phase {
        Phase::Down => {}
        Phase::Move => follow(s, [d.x, d.y], tx),
        Phase::Up => {
            let Some(edit) = s.tools.select.point_edit.take() else { return };
            if d.cancelled() && edit.started {
                let _ = s.history_apply(false);
            }
        }
    }
}

fn follow(s: &mut State, point: [f32; 2], tx: &mut Tx) {
    let Some(mut edit) = s.tools.select.point_edit.take() else { return };
    let id = edit.id;
    let (cursor, _) = grid::best_snap_on(s, world(s, point), tx.mods(), &mut edit.snapper, &|other| other != id, GridHelperGrids::Current);
    let to = board::mirror(s, cursor);
    let mut args = json!({ "id": id.to_string(), "to": [to.x, to.y], "arc_mode": arc_mode(&s.ui.pcbnew) });
    match edit.grip {
        Grip::Point(index) => args["point"] = json!(index),
        Grip::Line(index) => args["line"] = json!(index),
    }
    match s.engine_apply_with(Call { command: "board_item.move_point".into(), args }, edit.started) {
        Ok(applied) => {
            edit.started |= applied.is_some();
            s.tools.select.point_edit = Some(edit);
        }
        Err(error) => s.toast("Not done", error, false),
    }
}

pub fn overlay(s: &State) -> Vec<El> {
    let grips = grips(s);
    if grips.is_empty() {
        return Vec::new();
    }
    let c = &s.theme.c;
    let mut shape = Shape::new();
    for (_, at) in grips {
        let [x, y] = screen(s, board::mirror(s, at));
        let square = vec![[x - GRIP_SIZE, y - GRIP_SIZE], [x + GRIP_SIZE, y - GRIP_SIZE], [x + GRIP_SIZE, y + GRIP_SIZE], [x - GRIP_SIZE, y + GRIP_SIZE]];
        shape = shape.fill(square.clone(), c.panel).stroke_with(square, true, 1.5, LineCap::Round, c.accent);
    }
    vec![canvas(shape).key("point-grips").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))]
}
