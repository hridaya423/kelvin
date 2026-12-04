use std::path::Path;

use super::keymap::Action;
use super::tools::Active;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const PIC_BOARD: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pcb";

fn footprints(s: &State) -> usize {
    s.engine.as_ref().unwrap().design().pcb().footprints.len()
}

#[test]
fn append_board_asks_for_a_file_then_adds_its_items_selects_them_and_carries_them_with_the_cursor() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.run(Action::AppendBoard);
    assert!(s.take_append_board(&mut rune::Tx::default()), "the file dialog is requested");
    assert!(!s.take_append_board(&mut rune::Tx::default()), "once");
    let before = footprints(&s);
    s.ui.pointer = Some(super::tools::screen(&s, kelvin_engine::geom::V2::new(100_000_000, 80_000_000)));
    s.append_board_file(Path::new(PIC_BOARD));
    assert_eq!(footprints(&s), before * 2, "every footprint of the file is added");
    assert!(!s.shown_selection().is_empty(), "the added items are selected");
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "and move with the cursor");
}
