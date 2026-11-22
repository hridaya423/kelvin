use std::path::Path;

use super::keymap::Action;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn repair_board_says_when_the_board_has_no_problem_and_the_menu_entry_runs_it() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.run(Action::RepairBoard);
    assert!(s.ui.toasts.iter().any(|toast| toast.title == "Repair Board" && toast.detail == "No board problems found."), "{:?}", s.ui.toasts.iter().map(|t| &t.title).collect::<Vec<_>>());
}
