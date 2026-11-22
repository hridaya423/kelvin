use std::path::Path;

use kelvin_engine::geom::V2;
use kelvin_engine::pcb::track::BoardTrack;

use super::keymap::Action;
use super::tools::{self, Active};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_click_and_double_click_actions_select_at_the_cursor_and_open_the_inspector_and_a_running_tool_keeps_them() {
    if !Path::new(PIC).is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.set_view(View::Board);
    let at = s.engine.as_ref().unwrap().design().pcb().tracks.iter().find_map(|track| match track {
        BoardTrack::Track(track) => Some(V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2)),
        _ => None,
    }).expect("the board has a track");
    s.canvases[super::BOARD].jump_to(([f64::from(at.x), f64::from(at.y)], 2e-5));
    s.ui.pointer = Some(tools::screen(&s, at));
    s.ui.inspector_open = false;

    s.run(Action::CursorClick);
    assert!(!s.selected.is_empty(), "the click selects the item at the cursor");
    assert!(!s.ui.inspector_open);
    s.run(Action::CursorDblClick);
    assert!(s.ui.inspector_open, "the double click opens the properties of the selection");

    s.set_selection(Default::default());
    s.tools.active = Some(Active::Delete);
    s.run(Action::CursorClick);
    assert!(s.selected.is_empty(), "a running tool owns the click");
}
