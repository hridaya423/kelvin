use rune::TextEdit;

use crate::shell::State;

pub fn open(s: &mut State) {
    s.open_configure_paths();
}

pub fn striped(s: &mut State) {
    s.ui.common.appearance_grid_striping = true;
    s.open_configure_paths();
}

pub fn error(s: &mut State) {
    s.open_configure_paths();
    s.configure_paths_add();
    let row = s.configure_paths.as_ref().expect("open").rows.len() - 1;
    super::edit_of(s, row, true).clone_from(&TextEdit::new("D:/libraries"));
    s.configure_paths_ok();
}
