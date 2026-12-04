// Port of KiCad 10.0.8 pcbnew/tools/edit_tool.cpp: EDIT_TOOL::pickReferencePoint, as moveWithReference (edit_tool_move_fct.cpp 950) and copyWithReference (edit_tool.cpp 3579) use it: one click picks a point, snapped to the grid or to an item; the move then starts with that point as the grip of the selection, the copy puts the selection on the clipboard with that point at the origin.

use rune::{Drag, El, Mods, Phase};

use super::grid::{self, Anchor, Snapper};
use super::select::{self, Modifiers};
use super::{Active, edit, pick, world};
use crate::shell::State;
use crate::shell::clipboard::Clip;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Move,
    Copy,
}

pub struct Reference {
    then: Then,
    hover: bool,
    mark: Option<Anchor>,
}

pub fn start(s: &mut State, then: Then) {
    if !super::editing(s) || s.tools.active.is_some() {
        return;
    }
    s.tools.select.cancel();
    let hover = s.shown_selection().is_empty();
    if hover && let Some(point) = s.ui.pointer {
        select::select_point_where(s, point, Modifiers::default(), |_, _| true);
        if s.tools.select.clarify.is_some() {
            return;
        }
    }
    if s.shown_selection().is_empty() {
        return;
    }
    s.tools.active = Some(Active::Reference(Reference { then, hover, mark: None }));
}

pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
        click(s, [d.x, d.y], mods);
    }
}

pub fn click(s: &mut State, point: [f32; 2], mods: Mods) {
    let Some(Active::Reference(r)) = s.tools.active.take() else { return };
    let at = pick::snapped(s, world(s, point), mods);
    match r.then {
        Then::Move => edit::start_with_reference(s, point, at, r.hover),
        Then::Copy => s.request_clipboard(Clip::CopyAt { at: super::editor(s).mirror(s, at), clear: r.hover }),
    }
}

pub fn cancel(s: &mut State) {
    let Some(Active::Reference(r)) = s.tools.active.take() else { return };
    if r.hover {
        s.set_selection(Default::default());
    }
}

pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let at = world(s, point);
    let (pos, anchor) = grid::best_snap(s, at, mods, &mut Snapper::default(), &|_| true);
    let Some(Active::Reference(r)) = &mut s.tools.active else { return false };
    let mark = Anchor { pos, types: anchor.map_or(0, |anchor| anchor.types) };
    let changed = r.mark != Some(mark);
    r.mark = Some(mark);
    changed
}

pub fn overlay(s: &State, r: &Reference) -> Vec<El> {
    pick::mark_overlay(s, r.mark)
}

pub fn hint(r: &Reference) -> &'static str {
    match r.then {
        Then::Move => "Select reference point for move · click a point · Esc cancels",
        Then::Copy => "Select reference point for the copy · click a point · Esc cancels",
    }
}
