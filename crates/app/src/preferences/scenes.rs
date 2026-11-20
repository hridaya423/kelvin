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

pub fn invalid(s: &mut State) {
    page(s, 4);
    s.preferences.as_mut().expect("open").edits[15] = rune::TextEdit::new("wide");
    s.preferences_edited(15);
}
