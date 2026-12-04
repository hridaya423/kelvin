use std::path::Path;

use super::{State, View, chooser, chooser_online, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn typed(s: &mut State, filter: &str) {
    s.chooser.as_mut().unwrap().filter = rune::TextEdit::new(filter);
    chooser::search_again(s);
}

fn action(s: &State) -> Option<(&'static str, bool)> {
    chooser_online::action(s.chooser.as_ref().unwrap())
}

#[test]
fn a_pasted_number_is_one_enter_from_an_import_and_library_rows_keep_the_cursor() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    kelvin_engine::offline::forbid_network();
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    chooser::open(&mut s, false);

    typed(&mut s, "LM358");
    assert!(s.chooser.as_ref().unwrap().hit().is_some(), "a library row stays under the cursor");
    assert_eq!(action(&s), None);
    assert_eq!(s.chooser.as_ref().unwrap().online.rows(), 1, "the search waits below for a press");

    typed(&mut s, "C7777777");
    assert_eq!(action(&s), Some(("Import", true)));
    chooser::pick(&mut s, None);
    assert_eq!(action(&s), Some(("Try again", true)), "offline, the row says why and offers the way back");
    assert!(s.chooser.is_some() && s.parts_job.is_none());

    typed(&mut s, "ab");
    assert_eq!(s.chooser.as_ref().unwrap().online.rows(), 0, "two letters ask nothing");
}
