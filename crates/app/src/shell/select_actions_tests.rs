use std::path::Path;

use super::keymap::Action;
use super::{State, View};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board_state() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

#[test]
fn select_all_takes_every_footprint_and_every_loose_item_of_the_board_and_unselect_all_clears_the_selection() {
    let Some(mut s) = board_state() else { return };
    let (footprints, tracks, zones) = {
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        (board.footprints.iter().map(|f| f.uuid).collect::<Vec<_>>(), board.tracks.iter().map(|t| t.uuid()).collect::<Vec<_>>(), board.zones.iter().map(|z| z.uuid).collect::<Vec<_>>())
    };
    assert!(!footprints.is_empty() && !tracks.is_empty(), "the board has footprints and tracks");
    s.run(Action::SelectAll);
    assert!(footprints.iter().all(|id| s.selected.contains(id)), "every footprint is selected");
    assert!(tracks.iter().all(|id| s.selected.contains(id)), "every track is selected");
    assert!(zones.iter().all(|id| s.selected.contains(id)), "every zone is selected");
    assert!(s.selected.len() >= footprints.len() + tracks.len() + zones.len());
    s.run(Action::UnselectAll);
    assert!(s.selected.is_empty(), "unselect all clears the selection");
    assert!(s.doc.selection.is_none(), "the inspector has nothing to describe");
}
