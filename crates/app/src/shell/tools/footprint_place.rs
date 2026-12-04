// Port of KiCad 10.0.8 pcbnew/tools/board_editor_control.cpp BOARD_EDITOR_CONTROL::PlaceFootprint (a click opens the footprint chooser, the chosen footprint follows the cursor on the front side at orientation 0 with no nets, a click places it as one "Place Footprint" step and the tool waits for the next click, Esc puts a footprint back and a second Esc ends the tool).

use kelvin_engine::geom::V2;
use rune::{Drag, Mods, Phase, TextEdit};

use super::super::keymap::Action;
use super::super::{State, View};
use super::grid::{self, Snapper};
use super::select::DRAG_SLOP;
use super::{Active, screen, world};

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
    let at = match s.ui.pointer.or(s.ui.pointer_held) {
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

pub fn placing_status(s: &State) -> String {
    let name = s.keymap.binding(Action::PlaceFootprint).name.trim_end_matches("...").to_owned();
    format!("{name} · click to place · Esc puts it back")
}

pub fn status(s: &State) -> String {
    let name = s.keymap.binding(Action::PlaceFootprint).name.trim_end_matches("...").to_owned();
    format!("{name} · click to choose a footprint · Esc ends")
}

pub fn scene(s: &mut State, state: &str) {
    s.ui.view = View::Board;
    if state == "recent" {
        s.tools.footprint_history = ["Resistor_SMD:R_0603_1608Metric", "Capacitor_SMD:C_0805_2012Metric"].map(str::to_owned).to_vec();
    }
    start(s);
    if state == "recent" || state == "unselected" {
        return;
    }
    if state == "browse" {
        super::super::chooser::browse_scene(s, "Resistor_SMD");
        return;
    }
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.filter = TextEdit::new(if state == "chooser3d" { "TO-92_Inline" } else { "r_0603" });
    }
    super::super::chooser::search_again(s);
    if state == "chooser3d" {
        super::super::chooser::show_3d(s, true);
    }
    if state == "follow" {
        let [x, y] = s.canvases[super::super::BOARD].center;
        s.canvases[super::super::BOARD].points_per_nm *= 4.0;
        s.ui.pointer = Some(screen(s, V2::new(x as i32, y as i32)));
        super::super::chooser::pick(s, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kelvin_engine::pcb::footprint::Footprint;

    fn footprints(s: &State) -> Vec<Footprint> {
        s.engine.as_ref().unwrap().design().pcb().footprints.iter().map(|footprint| Footprint::clone(footprint)).collect()
    }

    #[test]
    fn a_click_places_the_chosen_footprint_in_one_undo_step_and_escape_puts_one_back() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = View::Board;
        let before = footprints(&s).len();
        s.run(Action::PlaceFootprint);
        assert!(s.chooser.as_ref().is_some_and(|chooser| chooser.footprints), "the tool opens the footprint chooser");
        s.chooser.as_mut().unwrap().filter = TextEdit::new("r_0603");
        super::super::super::chooser::search_again(&mut s);
        let hit = s.chooser.as_ref().unwrap().hit().map(|hit| hit.lib_id.clone()).expect("the stock libraries hold R_0603");
        super::super::super::chooser::pick(&mut s, None);
        assert!(s.chooser.is_none() && super::super::moving(&s), "the chosen footprint follows the cursor");
        assert_eq!(footprints(&s).len(), before + 1);
        s.tools.active = None;
        s.history_apply(false).unwrap();
        s.run(Action::PlaceFootprint);
        s.chooser = None;
        s.ui.pointer = Some([700.0, 400.0]);
        chosen(&mut s, hit);
        let placed = footprints(&s).len();
        super::super::cancel(&mut s);
        assert_eq!(footprints(&s).len(), placed - 1, "Esc puts the footprint back");
        assert!(matches!(s.tools.active, Some(Active::PlaceFootprint(_))), "the tool waits for a click");
        let hit = "Resistor_SMD:R_0603_1608Metric".to_owned();
        chosen(&mut s, hit);
        let before = footprints(&s).len();
        let point = s.ui.pointer.unwrap();
        super::super::edit::moved(&mut s, [point[0] + 60.0, point[1] + 30.0], Mods::default());
        super::super::edit::commit(&mut s);
        assert_eq!(footprints(&s).len(), before, "the click places the footprint once");
        assert!(matches!(s.tools.active, Some(Active::PlaceFootprint(_))), "the tool waits for the next click");
        s.history_apply(false).unwrap();
        assert_eq!(footprints(&s).len(), before - 1, "one undo step");
    }
}
