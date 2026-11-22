// Port of KiCad 10.0.8 pcbnew/tools/pcb_control.cpp (PCB_CONTROL::InteractiveDelete: a picker that deletes the one item under each click, nothing when the click meets none or several, until Esc ends the tool).

use rune::{Drag, Phase};

use super::select::{self, ACCURACY_PIXELS, Modifiers};
use super::{Active, editor, per_point, world};
use crate::shell::keymap::Action;
use crate::shell::State;

pub fn start(s: &mut State) {
    if s.tools.active.is_none() && super::editing(s) {
        s.tools.select.cancel();
        s.set_selection(Default::default());
        s.tools.active = Some(Active::DeleteTool);
    }
}

pub fn primary(s: &mut State, d: &Drag) {
    if !(matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP) {
        return;
    }
    click(s, [d.x, d.y]);
}

pub fn click(s: &mut State, point: [f32; 2]) {
    let at = world(s, point);
    let picked = editor(s).point(s, at, ACCURACY_PIXELS * per_point(s), Modifiers::default());
    let [only] = picked.kept.as_slice() else { return };
    s.set_selection([only.id].into_iter().collect());
    s.run(Action::Delete);
    s.set_selection(Default::default());
}
