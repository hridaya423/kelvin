use std::path::Path;

use rune::Tx;

use super::{State, open};

use crate::test_ref::pic_project as pic_path;

fn editor() -> State {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    s.open_fp_fields();
    s
}

fn choose_layer(s: &mut State, row: usize, name: &str, tx: &mut Tx) {
    s.fp_fields_begin(row, 7, None, tx);
    let index = s.fp_fields.as_ref().unwrap().pick.as_ref().expect("the layer cell opens its list").choices.iter().position(|choice| choice.label == name).expect("the layer is in the list");
    s.fp_fields_choose(index, tx);
}

fn fields(s: &State) -> Vec<(String, String)> {
    s.footprint_editor.board.as_ref().unwrap().footprints[0].fields.iter().map(|field| (field.name(), field.text.base.text.clone())).collect()
}

#[test]
fn the_fields_table_adds_edits_and_deletes_fields_and_ok_writes_them_as_one_undo_step() {
    let mut s = editor();
    let before = fields(&s);
    assert_eq!(s.fp_fields.as_ref().map(|t| t.rows.len()), Some(before.len()));
    let mut tx = Tx::default();
    s.fp_fields_begin(1, 1, Some("TO-92 test"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    s.fp_fields_add(&mut tx);
    s.fp_fields_commit(0, 1, &mut tx);
    s.fp_fields_begin(before.len(), 1, Some("Acme"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    choose_layer(&mut s, before.len(), "B.Fab", &mut tx);
    assert_eq!(s.fp_fields.as_ref().unwrap().rows[before.len()].cells[13], "true", "a back layer mirrors the text, as KiCad does");
    s.fp_fields_ok();
    assert!(s.fp_fields.is_none(), "OK closes the table");
    let after = fields(&s);
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(after[1].1, "TO-92 test");
    assert_eq!(after.last().unwrap().1, "Acme");
    s.run(super::keymap::Action::Undo);
    assert_eq!(fields(&s), before, "one undo step takes the table back");
}

#[test]
fn a_mandatory_field_is_not_deleted_and_its_name_does_not_open_and_cancel_changes_nothing() {
    let mut s = editor();
    let before = fields(&s);
    let mut tx = Tx::default();
    s.fp_fields_begin(0, 0, None, &mut tx);
    assert!(s.fp_fields.as_ref().unwrap().cell.is_none(), "a mandatory name stays");
    s.fp_fields_delete();
    assert!(s.fp_fields.as_ref().unwrap().status.as_ref().is_some_and(|(text, error)| *error && text.contains("mandatory")));
    assert_eq!(s.fp_fields.as_ref().unwrap().rows.len(), before.len());
    s.fp_fields_begin(1, 5, Some("9"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    assert!(!s.fp_fields_apply(), "a thickness that the text size cannot take is refused");
    assert!(s.fp_fields.as_ref().unwrap().status.as_ref().is_some_and(|(text, _)| text.contains("thickness")));
    s.close_fp_fields();
    assert_eq!(fields(&s), before);
}

#[test]
fn a_reference_with_a_space_is_refused_with_the_message_of_the_field_validator_and_the_table_stays_open() {
    let mut s = editor();
    let before = fields(&s);
    let mut tx = Tx::default();
    s.fp_fields_begin(0, 1, Some("R 1"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    assert!(!s.fp_fields_apply());
    assert!(s.fp_fields.as_ref().unwrap().status.as_ref().is_some_and(|(text, error)| *error && text.contains("The reference designator cannot contain space character(s).")));
    s.close_fp_fields();
    assert_eq!(fields(&s), before);
}

