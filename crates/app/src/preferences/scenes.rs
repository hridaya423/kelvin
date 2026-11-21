use rune::TextEdit;

use crate::shell::State;

fn page(s: &mut State, index: usize) {
    s.open_preferences();
    s.preferences_page(index);
}

pub fn open(s: &mut State) {
    page(s, 0);
}

pub fn mouse(s: &mut State) {
    page(s, 1);
}

pub fn pcb(s: &mut State) {
    page(s, 2);
}

pub fn display(s: &mut State) {
    page(s, 3);
}

pub fn editing(s: &mut State) {
    page(s, 4);
}

pub fn symbol_display(s: &mut State) {
    page(s, 5);
}

pub fn symbol_editing(s: &mut State) {
    page(s, 6);
}

pub fn invalid(s: &mut State) {
    page(s, 0);
    s.preferences.as_mut().expect("open").edits[4][15] = TextEdit::new("wide");
    s.preferences_edited(4, 15);
}

pub fn search(s: &mut State) {
    page(s, 0);
    s.preferences.as_mut().expect("open").filter = TextEdit::new("grid");
}
