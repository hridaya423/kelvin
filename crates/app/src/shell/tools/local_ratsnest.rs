// Port of KiCad 10.0.8 pcbnew/tools/board_inspection_tool.cpp (LocalRatsnestTool: a picker that toggles the ratsnest of the pad or the footprint under each click and restores all of them when it ends).

use kelvin_engine::kiid::Kiid;
use rune::{Drag, Phase};

use super::select::{self, ACCURACY_PIXELS, Modifiers};
use super::{Active, editor, per_point, world};
use crate::shell::{State, View};

pub fn start(s: &mut State) {
    if matches!(s.ui.view, View::Board) {
        s.tools.select.cancel();
        s.tools.active = Some(Active::LocalRatsnest);
    }
}

pub fn primary(s: &mut State, d: &Drag) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
        let at = world(s, [d.x, d.y]);
        let picked = editor(s).point(s, at, ACCURACY_PIXELS * per_point(s), Modifiers::default());
        let ids: Vec<Kiid> = picked.kept.iter().map(|candidate| candidate.id).collect();
        s.local_ratsnest_click(&ids);
    }
}

pub fn cancel(s: &mut State) {
    s.tools.active = None;
    s.local_ratsnest_end();
}
