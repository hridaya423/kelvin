use std::path::Path;

use super::keymap::Action;
use super::{State, tools};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn drawings(s: &State) -> usize {
    s.footprint_editor.board.as_ref().map_or(0, |board| board.footprints[0].drawings.len())
}

#[test]
fn the_footprint_editor_draws_shapes_into_the_open_footprint_and_refuses_zones_and_undo_takes_them_out() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
    let before = drawings(&s);
    assert!(before > 0, "the footprint has its own graphics");

    s.run(Action::DrawZone);
    assert!(!tools::drawing_tool(&s), "a footprint holds no filled zone tool here");
    s.run(Action::DrawRectangle);
    assert!(tools::drawing_tool(&s), "the rectangle tool starts in the footprint editor");
    s.run(Action::ClearSelection);

    tools::draw_scene(&mut s, "rectangle", "commit");
    tools::draw_scene(&mut s, "circle", "commit");
    assert_eq!(drawings(&s), before + 2);
    let board_drawings = s.engine.as_ref().unwrap().design().pcb().drawings.len();
    s.engine.as_mut().unwrap().undo().unwrap();
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().drawings.len(), board_drawings, "the board gets nothing");
}
