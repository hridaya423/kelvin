// Port of KiCad 10.0.8 pcbnew/tools/board_editor_control.cpp BOARD_EDITOR_CONTROL::PlaceFootprint (a click opens the footprint chooser, the chosen footprint follows the cursor on the front side at orientation 0 with no nets, a click places it as one "Place Footprint" step and the tool waits for the next click, Esc puts a footprint back and a second Esc ends the tool).

use kelvin_engine::geom::V2;
use rune::{Drag, Mods, Phase};

use super::super::keymap::Action;
use super::super::{State, View};
use super::grid::{self, Snapper};
use super::select::DRAG_SLOP;
use super::{Active, world};

pub struct PlaceFootprint;

pub fn action(s: &mut State, a: Action) -> bool {
    if a != Action::PlaceFootprint {
        return false;
    }
    start(s);
    true
}

pub fn start(s: &mut State) {
    if s.ui.view != View::Board || s.engine.is_none() {
        return;
    }
    super::selection_tool(s);
    s.set_selection(Default::default());
    wait(s);
    super::super::chooser::open_footprints(s);
}

pub fn wait(s: &mut State) {
    s.tools.active = Some(Active::PlaceFootprint(PlaceFootprint));
}

pub fn primary(s: &mut State, d: &Drag) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= DRAG_SLOP {
        s.ui.pointer = Some([d.x, d.y]);
        super::super::chooser::open_footprints(s);
    }
}

pub fn chosen(s: &mut State, lib_id: String) {
    let at = match s.ui.pointer {
        Some(point) => world(s, point),
        None => {
            let [x, y] = s.canvases[super::super::BOARD].center;
            V2::new(x as i32, y as i32)
        }
    };
    let (at, _) = grid::best_snap(s, at, Mods::default(), &mut Snapper::default(), &|_| true);
    if !super::edit::start_placing(s, lib_id, at) {
        wait(s);
    }
}

pub fn status(s: &State) -> String {
    let name = s.keymap.binding(Action::PlaceFootprint).name.trim_end_matches("...").to_owned();
    format!("{name} · click to choose a footprint · Esc ends")
}
