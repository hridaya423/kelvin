use std::path::Path;

use kelvin_engine::pcb::track::BoardTrack;

use super::keymap::Action;
use super::tools::Active;
use super::{State, open};

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

fn loaded() -> (State, kelvin_engine::kiid::Kiid) {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = super::View::Board;
    let id = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        board
            .footprints
            .iter()
            .find(|footprint| footprint.pads.iter().any(|pad| board.tracks.iter().any(|t| matches!(t, BoardTrack::Track(t) if t.start == pad.pos || t.end == pad.pos)))).unwrap()
            .uuid
    };
    (s, id)
}

fn dragging(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Route(route)) if route.dragging())
}

fn positions(s: &State) -> Vec<(kelvin_engine::geom::V2, kelvin_engine::geom::V2)> {
    s.engine.as_ref().unwrap().design().pcb().tracks.iter().filter_map(|t| if let BoardTrack::Track(t) = t { Some((t.start, t.end)) } else { None }).collect()
}

#[test]
fn drag_with_a_selected_footprint_starts_the_router_drag_and_cancel_leaves_the_board_alone() {
    let (mut s, id) = loaded();
    let before = positions(&s);
    s.set_selection([id].into_iter().collect());
    s.ui.pointer = Some([400.0, 300.0]);
    s.run(Action::DragTrack45);
    assert!(dragging(&s), "D with a footprint selected starts the drag");
    super::tools::moved(&mut s, [420.0, 310.0], &mut rune::Tx::default());
    assert_eq!(positions(&s), before, "the preview does not change the design");
    super::tools::cancel(&mut s);
    assert!(s.tools.active.is_none());
    assert_eq!(positions(&s), before);
}

#[test]
fn a_footprint_drags_at_a_free_angle_as_it_does_in_any_other_mode() {
    let (mut s, id) = loaded();
    s.set_selection([id].into_iter().collect());
    s.ui.pointer = Some([400.0, 300.0]);
    s.run(Action::DragTrackFree);
    assert!(dragging(&s));
}
