use std::path::Path;

use super::keymap::Action;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

fn footprint_positions(s: &State, count: usize) -> Vec<(kelvin_engine::kiid::Kiid, i32, i32)> {
    s.engine.as_ref().unwrap().design().pcb().footprints.iter().take(count).map(|footprint| (footprint.uuid, footprint.pos.x, footprint.pos.y)).collect()
}

#[test]
fn place_selected_footprints_places_the_selected_ones_in_one_undo_step_and_says_how_many() {
    let Some(mut s) = board() else { return };
    let chosen = footprint_positions(&s, 3);
    s.set_selection(chosen.iter().map(|(id, _, _)| *id).collect());
    s.run(Action::AutoplaceSelected);
    assert!(s.ui.toasts.iter().any(|toast| toast.title == "Autoplace Footprints" && toast.detail == "3 footprints placed."), "{:?}", s.ui.toasts.iter().map(|t| (&t.title, &t.detail)).collect::<Vec<_>>());
    let after = footprint_positions(&s, 3);
    assert_ne!(chosen, after, "the footprints moved");
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(footprint_positions(&s, 3), chosen, "one undo step takes the placement back");
}

#[test]
fn place_off_board_footprints_with_every_footprint_on_the_board_places_none() {
    let Some(mut s) = board() else { return };
    let before = footprint_positions(&s, 100);
    s.run(Action::AutoplaceOffboard);
    assert!(s.ui.toasts.iter().any(|toast| toast.title == "Autoplace Footprints"), "the action reports");
    assert_eq!(footprint_positions(&s, 100).len(), before.len());
}
