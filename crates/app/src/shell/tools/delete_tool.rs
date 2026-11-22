// Port of KiCad 10.0.8 eeschema/tools/sch_tool_base.h (SCH_TOOL_BASE::InteractiveDelete: a picker that deletes the one item under each click, until Escape).

use rune::{Drag, Phase};

use super::select::{self, ACCURACY_PIXELS, Modifiers};
use super::{Active, editor, per_point, world};
use crate::shell::keymap::Action;
use crate::shell::{State, View};

pub fn start(s: &mut State) {
    if matches!(s.ui.view, View::Schematic | View::Symbol) {
        s.tools.select.cancel();
        s.set_selection(Default::default());
        s.tools.active = Some(Active::Delete);
    }
}

pub fn primary(s: &mut State, d: &Drag) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
        delete_at(s, [d.x, d.y]);
    }
}

pub fn delete_at(s: &mut State, point: [f32; 2]) -> bool {
    let at = world(s, point);
    let picked = editor(s).point(s, at, ACCURACY_PIXELS * per_point(s), Modifiers::default());
    let [only] = picked.kept.as_slice() else { return false };
    s.set_selection([only.id].into_iter().collect());
    s.run(Action::Delete);
    true
}
