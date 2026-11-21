use std::path::Path;

use super::clipboard::Clip;
use super::{State, open, select_footprints};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    Some(s)
}

fn footprints(s: &State) -> usize {
    s.engine.as_ref().unwrap().design().pcb().footprints.len()
}

#[test]
fn a_copied_footprint_pastes_as_a_new_selected_footprint_and_a_cut_removes_the_original() {
    let Some(mut s) = board() else { return };
    let before = footprints(&s);
    select_footprints(&mut s, &["U1"]);
    let text = s.selection_text().expect("the selection copies");
    assert!(text.starts_with("(footprint"), "{text}");
    s.paste_text(&text);
    assert_eq!(footprints(&s), before + 1);
    assert_eq!(s.shown_selection().len(), 1, "the pasted footprint is selected");
    s.request_clipboard(Clip::Cut);
    s.take_clipboard(&mut rune::Tx::default());
    assert_eq!(footprints(&s), before);
}

#[test]
fn an_empty_selection_copies_nothing() {
    let Some(mut s) = board() else { return };
    assert!(s.selection_text().is_none());
}
