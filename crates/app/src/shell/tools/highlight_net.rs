// Port of KiCad 10.0.8 eeschema/tools/sch_editor_control.cpp (HighlightNetCursor: a picker that highlights the connection under each click until Escape).

use rune::{Drag, Phase};

use super::select;
use super::Active;
use crate::shell::{State, View, sch_highlight};

pub fn start(s: &mut State) {
    if matches!(s.ui.view, View::Schematic) {
        s.tools.select.cancel();
        s.tools.active = Some(Active::HighlightNets);
    }
}

pub fn primary(s: &mut State, d: &Drag) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
        sch_highlight::highlight_net_at(s, [d.x, d.y]);
    }
}
