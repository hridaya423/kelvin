use std::path::Path;

use rune::Tx;

use super::keymap::Action;
use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn footprint_editor() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    Some(s)
}

fn pads(s: &State) -> Vec<(String, i32, i32)> {
    let board = s.footprint_editor.board.as_ref().unwrap();
    board.footprints[0].pads.iter().map(|pad| (pad.number.clone(), pad.padstack.drill.size.x, pad.pos.x)).collect()
}

#[test]
fn the_pad_table_action_lists_the_pads_and_ok_writes_the_edits_as_one_undo_step() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    let before = pads(&s);
    s.run(Action::PadTable);
    assert_eq!(s.pad_table.as_ref().map(|t| t.rows.len()), Some(before.len()));
    let mut tx = Tx::default();
    s.pad_table_begin(0, 0, Some("B"), &mut tx);
    s.pad_table_commit(0, 0, &mut tx);
    s.pad_table_begin(1, 7, Some("0.9"), &mut tx);
    s.pad_table_commit(0, 0, &mut tx);
    s.pad_table_ok();
    assert!(s.pad_table.is_none(), "OK closes the table");
    let after = pads(&s);
    assert_eq!(after[0].0, "B");
    assert_eq!(after[1].1, 900_000);
    assert_eq!(after[2], before[2]);
    s.run(Action::Undo);
    assert_eq!(pads(&s), before);
}

#[test]
fn a_duplicate_number_is_marked_and_cancel_changes_nothing() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    let before = pads(&s);
    s.run(Action::PadTable);
    let mut tx = Tx::default();
    s.pad_table_begin(0, 0, Some("2"), &mut tx);
    s.pad_table_commit(0, 0, &mut tx);
    let table = s.pad_table.as_ref().unwrap();
    assert!(table.is_duplicate(0) && table.is_duplicate(1));
    assert!(!table.is_duplicate(2));
    s.close_pad_table();
    assert_eq!(pads(&s), before);
}

#[test]
fn a_drill_cell_of_a_surface_mount_pad_does_not_open() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    s.run(Action::PadTable);
    let mut tx = Tx::default();
    s.pad_table_begin(0, 1, None, &mut tx);
    assert_eq!(s.pad_table.as_ref().unwrap().rows[0].cells[1], "smd");
    s.pad_table_begin(0, 7, Some("1"), &mut tx);
    assert!(s.pad_table.as_ref().unwrap().cell.is_none());
}

#[test]
fn a_length_typed_with_its_own_unit_is_that_length_whatever_unit_the_table_shows() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    s.run(Action::PadTable);
    let mut tx = Tx::default();
    for (typed, nm) in [("0.9mm", "900000"), ("40 mil", "1016000"), ("0.04 in", "1016000"), ("0.5+0.4", "900000")] {
        s.pad_table_begin(1, 7, Some(typed), &mut tx);
        s.pad_table_commit(0, 0, &mut tx);
        assert_eq!(s.pad_table.as_ref().unwrap().rows[1].cells[7], nm, "{typed}");
    }
    s.pad_table_begin(1, 7, Some("nine"), &mut tx);
    s.pad_table_commit(0, 0, &mut tx);
    assert!(s.pad_table.as_ref().unwrap().status.as_ref().is_some_and(|(text, error)| *error && text.contains("not a length")), "text that is no length is refused");
}

#[test]
fn a_pasted_text_goes_through_the_rules_of_the_cell_and_cut_empties_a_cell_that_can_be_empty() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    s.run(Action::PadTable);
    let mut tx = Tx::default();
    let cells = |s: &State, row: usize| s.pad_table.as_ref().unwrap().rows[row].cells.clone();
    s.pad_table.as_mut().unwrap().active = (1, 7);
    s.pad_table_paste_text(" 40 mil\r\n");
    assert_eq!(cells(&s, 1)[7], "1016000", "a length with its unit");
    s.pad_table_paste_text("nine");
    assert_eq!(cells(&s, 1)[7], "1016000", "text that is no length changes nothing");
    assert!(s.pad_table.as_ref().unwrap().status.as_ref().is_some_and(|(_, error)| *error));
    s.pad_table.as_mut().unwrap().active = (1, 2);
    s.pad_table_paste_text("Oval");
    assert_eq!(cells(&s, 1)[2], "oval", "the label of a choice");
    s.pad_table_paste_text("hexagon");
    assert_eq!(cells(&s, 1)[2], "oval");
    s.pad_table.as_mut().unwrap().active = (1, 7);
    s.pad_table_copy(&mut tx, true);
    assert_eq!(cells(&s, 1)[7], "", "cut empties the cell");
    s.pad_table.as_mut().unwrap().active = (1, 2);
    s.pad_table_copy(&mut tx, true);
    assert_eq!(cells(&s, 1)[2], "oval", "cut leaves a choice");
}

#[test]
fn control_x_and_control_c_reach_the_cell_and_control_v_asks_for_the_clipboard() {
    use rune::{Key, KeyEvent, Mods};
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    s.run(Action::PadTable);
    let mut tx = Tx::default();
    s.pad_table.as_mut().unwrap().active = (1, 7);
    let before = s.pad_table.as_ref().unwrap().rows[1].cells[7].clone();
    let ctrl = |key: &str| KeyEvent { key: Key::Text(key.to_owned()), mods: Mods { ctrl: true, ..Mods::default() } };
    assert!(crate::pad_table::view::cell_keys(&mut s, &ctrl("c"), &mut tx));
    assert_eq!(s.pad_table.as_ref().unwrap().rows[1].cells[7], before, "Ctrl+C copies only");
    assert!(crate::pad_table::view::cell_keys(&mut s, &ctrl("v"), &mut tx), "Ctrl+V is taken");
    assert!(crate::pad_table::view::cell_keys(&mut s, &ctrl("x"), &mut tx));
    assert_eq!(s.pad_table.as_ref().unwrap().rows[1].cells[7], "", "Ctrl+X cuts the cell");
}

#[test]
fn the_pad_of_the_active_row_is_brightened_on_the_canvas_and_the_brightening_ends_with_the_table() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    let lit = |s: &State| s.footprint_editor.pcb.as_ref().unwrap().highlighted_count();
    assert_eq!(lit(&s), 0);
    s.run(Action::PadTable);
    assert_eq!(lit(&s), 1, "the first row brightens its pad");
    let mut tx = Tx::default();
    s.pad_table_step(1, 0, &mut tx);
    assert_eq!(lit(&s), 1, "one pad at a time");
    s.pad_table_activate(2, 0, &mut tx);
    assert_eq!(lit(&s), 1);
    s.close_pad_table();
    assert_eq!(lit(&s), 0, "closing the table clears it");
}

#[test]
fn a_tab_separated_block_fills_the_cells_from_the_active_cell_and_rows_beyond_the_table_are_dropped() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    s.run(Action::PadTable);
    let cells = |s: &State, row: usize| s.pad_table.as_ref().unwrap().rows[row].cells.clone();
    let count = s.pad_table.as_ref().unwrap().rows.len();
    assert!(count >= 2, "the footprint has two pads");
    s.pad_table.as_mut().unwrap().active = (0, 3);
    s.pad_table_paste_text("1 mm\t2 mm\r\n3 mm\t4 mm\r\n");
    assert_eq!((cells(&s, 0)[3].as_str(), cells(&s, 0)[4].as_str()), ("1000000", "2000000"), "the first line fills the row of the cursor");
    assert_eq!((cells(&s, 1)[3].as_str(), cells(&s, 1)[4].as_str()), ("3000000", "4000000"), "the second line fills the next row");
    let before = cells(&s, count - 1);
    s.pad_table.as_mut().unwrap().active = (count - 1, 5);
    s.pad_table_paste_text("9 mm\t8 mm\n7 mm\t6 mm\n5 mm");
    assert_eq!((cells(&s, count - 1)[5].as_str(), cells(&s, count - 1)[6].as_str()), ("9000000", "8000000"));
    assert_eq!(cells(&s, count - 1)[3], before[3], "the other columns stay");
    let held = cells(&s, 0);
    s.pad_table.as_mut().unwrap().active = (0, 5);
    s.pad_table_paste_text("");
    assert_eq!(cells(&s, 0), held, "an empty clipboard changes nothing");
}

#[test]
fn a_delay_typed_with_its_unit_is_picoseconds_and_the_cell_shows_the_unit() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    s.run(Action::PadTable);
    let mut tx = Tx::default();
    for (typed, ps) in [("12", "12"), ("12 ps", "12"), ("3000 fs", "3"), ("1.5+1.5 ps", "3")] {
        s.pad_table_begin(1, 10, Some(typed), &mut tx);
        s.pad_table_commit(0, 0, &mut tx);
        assert_eq!(s.pad_table.as_ref().unwrap().rows[1].cells[10], ps, "{typed}");
    }
    let table = s.pad_table.as_ref().unwrap();
    assert_eq!(table.shown_text(10, "3"), "3 ps");
    assert_eq!(table.shown_text(10, ""), "");
    s.pad_table_begin(1, 10, Some("slow"), &mut tx);
    s.pad_table_commit(0, 0, &mut tx);
    assert!(s.pad_table.as_ref().unwrap().status.as_ref().is_some_and(|(text, error)| *error && text.contains("not a delay")));
}
