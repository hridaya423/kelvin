// Port of KiCad 10.0.8 pcbnew/tools/board_editor_control.cpp (DrillOrigin, DoSetDrillOrigin): one click sets the drill and place file origin and the tool ends; the reset action sets it to 0, 0. pcbnew/tools/pcb_control.cpp (GridResetOrigin): the grid origin goes back to 0, 0.

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use rune::{Drag, Mods, Phase};
use serde_json::json;

use super::{Active, select, world};
use crate::shell::{State, View};

pub fn start(s: &mut State) {
    if s.ui.view == View::Board && s.engine.is_some() && s.tools.active.is_none() {
        s.tools.select.cancel();
        s.tools.active = Some(Active::DrillOrigin);
    }
}

pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
        click(s, [d.x, d.y], mods);
    }
}

pub fn click(s: &mut State, point: [f32; 2], mods: Mods) {
    let at = super::pick::snapped(s, world(s, point), mods);
    set(s, at);
    s.tools.active = None;
}

pub fn set(s: &mut State, at: V2) {
    s.engine_call(Call { command: "board.set_origin".into(), args: json!({ "type": "drill", "point": [at.x, at.y] }) });
}

pub fn reset_grid(s: &mut State) {
    if s.ui.view == View::Board {
        s.engine_call(Call { command: "board.set_origin".into(), args: json!({ "type": "grid", "point": [0, 0] }) });
    }
}
