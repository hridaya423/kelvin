use super::{open_new, run, save_as, take_save_as};
use crate::shell::keymap::Action;
use crate::shell::State;

#[test]
fn the_editor_without_a_file_starts_with_the_empty_sheet_and_save_asks_for_the_file_name_and_names_the_sheet() {
    let mut s = State::blank();
    open_new(&mut s);
    assert!(s.ds.as_ref().expect("the editor is open").path.as_os_str().is_empty(), "the sheet has no name");
    assert!(run(&mut s, Action::Save));
    assert!(take_save_as(&mut s, &mut rune::Tx::default()), "Save asks for the file name");
    assert!(!take_save_as(&mut s, &mut rune::Tx::default()), "once");
    let dir = std::env::temp_dir().join(format!("kelvin-ds-new-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    save_as(&mut s, &dir.join("mine"));
    let file = dir.join("mine.kicad_wks");
    assert!(file.is_file(), "the sheet is written with the extension");
    assert_eq!(s.ds.as_ref().unwrap().path, file);
    assert_eq!(s.doc.project, "mine");
    assert!(run(&mut s, Action::Save));
    assert!(!take_save_as(&mut s, &mut rune::Tx::default()), "a named sheet saves without a question");
    let _ = std::fs::remove_dir_all(&dir);
}
