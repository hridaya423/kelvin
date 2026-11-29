// Port of KiCad 10.0.8 pcbnew/drc/drc_interactive_courtyard_clearance.cpp (UpdateConflicts: the courtyards in conflict are
// shaded while footprints move) and of the LAYER_CONFLICTS_SHADOW part of pcbnew/pcb_painter.cpp, over the engine query
// pcb.courtyard_conflicts.

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::settings::layer_ids::LAYER_CONFLICTS_SHADOW;
use rune::{El, Shape, Tx, canvas};
use serde_json::json;

use super::super::{BOARD, State, View};
use super::{editor, screen};

pub fn shades(s: &State, ids: &[Kiid], offset: (i64, i64), highlight_moved: bool) -> Vec<Vec<V2>> {
    if s.ui.view != View::Board || !s.ui.pcbnew.editing_show_courtyard_collisions {
        return Vec::new();
    }
    let Some(engine) = s.engine.as_ref() else { return Vec::new() };
    let Some((_, board)) = engine.design().board.as_ref() else { return Vec::new() };
    let footprints: Vec<String> = ids.iter().filter(|id| board.footprints.iter().any(|footprint| footprint.uuid == **id)).map(Kiid::to_string).collect();
    if footprints.is_empty() {
        return Vec::new();
    }
    let args = json!({ "items": footprints, "offset": [offset.0, offset.1], "highlight_moved": highlight_moved });
    let Ok(output) = engine.query("pcb.courtyard_conflicts", &args) else { return Vec::new() };
    let point = |value: &serde_json::Value| V2::new(value[0].as_i64().unwrap_or(0) as i32, value[1].as_i64().unwrap_or(0) as i32);
    output["conflicts"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|conflict| conflict["outlines"].as_array().into_iter().flatten())
        .map(|outline| outline.as_array().into_iter().flatten().map(point).collect())
        .collect()
}

pub fn init(s: &State, ids: &[Kiid]) {
    shades(s, ids, (0, 0), true);
}

pub fn overlay(s: &State, shades: &[Vec<V2>]) -> Vec<El> {
    let Some(color) = s.element_color(LAYER_CONFLICTS_SHADOW).filter(|_| !shades.is_empty()) else { return Vec::new() };
    let mut shape = Shape::new();
    for outline in shades {
        shape = shape.fill(outline.iter().map(|&point| screen(s, editor(s).mirror(s, point))).collect::<Vec<_>>(), color);
    }
    vec![canvas(shape).key("courtyard-conflicts").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))]
}

pub fn conflicting_pair(s: &State) -> Option<(Kiid, V2, V2)> {
    let engine = s.engine.as_ref()?;
    let footprints = &engine.design().pcb().footprints;
    let conflicts = |moving: Kiid, offset: V2| {
        let args = json!({ "items": [moving.to_string()], "offset": [offset.x, offset.y], "highlight_moved": false });
        engine.query("pcb.courtyard_conflicts", &args).is_ok_and(|output| output["conflicts"].as_array().is_some_and(|found| !found.is_empty()))
    };
    let candidates: Vec<_> = footprints.iter().take(12).collect();
    candidates.iter().find_map(|a| candidates.iter().find(|b| a.uuid != b.uuid && conflicts(a.uuid, b.pos - a.pos)).map(|b| (a.uuid, a.pos, b.pos)))
}

pub fn scene(s: &mut State) {
    s.ui.view = View::Board;
    let Some((moving, from, onto)) = conflicting_pair(s) else { return };
    s.set_selection(std::iter::once(moving).collect());
    let reach = f64::from((onto.x - from.x).abs().max((onto.y - from.y).abs()).max(6_000_000));
    s.canvases[BOARD].jump_to(([f64::from(from.x + onto.x) / 2.0, f64::from(from.y + onto.y) / 2.0], 300.0 / reach));
    s.ui.pointer = Some(screen(s, from));
    super::start_move(s);
    let target = screen(s, onto);
    super::moved(s, target, &mut Tx::default());
}
