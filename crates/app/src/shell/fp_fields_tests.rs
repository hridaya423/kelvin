use std::path::Path;

use rune::Tx;

use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn editor() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    s.open_fp_fields();
    Some(s)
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
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let before = fields(&s);
    let mut tx = Tx::default();
    s.fp_fields_begin(0, 1, Some("R 1"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    assert!(!s.fp_fields_apply());
    assert!(s.fp_fields.as_ref().unwrap().status.as_ref().is_some_and(|(text, error)| *error && text.contains("The reference designator cannot contain space character(s).")));
    s.close_fp_fields();
    assert_eq!(fields(&s), before);
}

#[test]
fn the_layer_cell_is_a_read_only_list_of_all_layers_and_the_orientation_cell_a_combobox_of_four_angles() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let mut tx = Tx::default();
    s.fp_fields_begin(1, 7, Some("x"), &mut tx);
    let table = s.fp_fields.as_ref().unwrap();
    assert!(table.cell.is_none(), "the layer cell takes no typed text");
    let pick = table.pick.as_ref().expect("the layer list is open");
    let current = table.rows[1].cells[7].clone();
    assert_eq!(pick.index.map(|index| pick.choices[index].value.clone()), Some(current.clone()), "the list opens on the layer of the field");
    assert!(pick.choices.len() > 40 && pick.choices.iter().any(|choice| choice.label == "User.9"));
    s.fp_fields_cancel(&mut tx);
    assert!(s.fp_fields.as_ref().unwrap().pick.is_none() && s.fp_fields.as_ref().unwrap().rows[1].cells[7] == current, "Escape closes the list and keeps the layer");

    s.fp_fields_begin(1, 8, None, &mut tx);
    let table = s.fp_fields.as_ref().unwrap();
    assert!(table.cell.is_some(), "the orientation cell is a text box with a list");
    let labels: Vec<&str> = table.pick.as_ref().unwrap().choices.iter().map(|choice| choice.label.as_str()).collect();
    assert_eq!(labels, ["0°", "90°", "-90°", "180°"]);
    let opened = s.fp_fields.as_ref().unwrap().pick.as_ref().unwrap().index.expect("the current angle is in the list");
    crate::fp_fields::pick::step(&mut s, 1, &mut tx);
    let table = s.fp_fields.as_ref().unwrap();
    assert_eq!(table.edit.text, table.pick.as_ref().unwrap().choices[(opened + 1).min(3)].value, "the arrow key puts the next angle in the box");
    s.fp_fields_choose(3, &mut tx);
    let table = s.fp_fields.as_ref().unwrap();
    assert!(table.cell.is_none() && table.pick.is_none());
    assert_eq!(table.rows[1].cells[8], "180");
    s.fp_fields_begin(1, 8, Some("45"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    assert_eq!(s.fp_fields.as_ref().unwrap().rows[1].cells[8], "45", "the combobox still takes another angle typed in");
}
