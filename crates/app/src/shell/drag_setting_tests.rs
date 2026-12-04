use std::collections::HashSet;
use std::path::Path;

use super::{BOARD, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_left_button_drag_setting_decides_whether_a_drag_moves_an_object_or_draws_the_selection_rectangle() {
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    s.fit(View::Board, false);
    let (first, second_at) = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        let first = board.footprints[0].uuid;
        let second = board.footprints.iter().skip(1).find(|f| (f.pos.x - board.footprints[0].pos.x).abs() > 20_000_000).unwrap();
        (first, second.pos)
    };
    let on_second = super::tools::screen(&s, second_at);
    s.set_selection(HashSet::from([first]));
    let before = s.selected.clone();

    s.ui.common.input_mouse_left = -1;
    assert!(!super::tools::select::drag_moves(&mut s, on_second), "drag selected: an object that is not selected does not move");
    assert_eq!(s.selected, before);

    s.ui.common.input_mouse_left = 0;
    assert!(!super::tools::select::drag_moves(&mut s, on_second), "draw selection rectangle: no object moves");

    s.ui.common.input_mouse_left = -2;
    assert!(super::tools::select::drag_moves(&mut s, on_second), "drag any object: the object under the pointer moves");
    assert!(!s.selected.is_empty() && s.selected != before, "and the object under the pointer is the selection, not the first one");

    s.set_selection(HashSet::new());
    s.ui.common.input_mouse_left = 0;
    assert!(!super::tools::select::drag_moves(&mut s, on_second), "draw selection rectangle: also over an object, nothing selected");
    s.ui.common.input_mouse_left = -1;
    assert!(super::tools::select::drag_moves(&mut s, on_second), "drag selected: with nothing selected the object under the pointer moves");
}
