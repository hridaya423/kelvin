use std::path::Path;

use kelvin_engine::geom::V2;
use kelvin_engine::pcb::track::BoardTrack;

use super::keymap::Action;
use super::tools::Active;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn loaded() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

fn tracks(s: &State) -> usize {
    s.engine.as_ref().unwrap().design().pcb().tracks.len()
}

#[test]
fn the_interactive_delete_tool_deletes_the_track_under_each_click_on_the_board_and_ends_with_escape() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    s.run(Action::DeleteTool);
    assert!(matches!(s.tools.active, Some(Active::Delete)));
    assert!(super::tools::status(&s).unwrap_or_default().contains("click an item to delete it"));
    let before = tracks(&s);
    let at = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        board.tracks.iter().find_map(|track| match track {
            BoardTrack::Track(track) => Some(V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2)),
            _ => None,
        }).expect("the board has a track")
    };
    let point = super::tools::screen(&s, at);
    assert!(super::tools::delete_at_for_tests(&mut s, point), "the click meets one item");
    assert!(tracks(&s) < before, "the click deletes the item under it");
    assert!(matches!(s.tools.active, Some(Active::Delete)), "the tool stays active for the next click");
    super::tools::cancel(&mut s);
    assert!(s.tools.active.is_none());
}
