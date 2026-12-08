use serde_json::json;

use crate::kiid::Kiid;
use crate::pcb::item::Drawing;
use crate::pcb::table::Table;

use super::pcb_tests::{board, call, footprint};

fn tables(engine: &super::Engine) -> Vec<Table> {
    engine.design().pcb().drawings.iter().filter_map(|drawing| if let Drawing::Table(table) = drawing { Some(crate::pcb::table::Table::clone(table)) } else { None }).collect()
}

fn lettered(engine: &mut super::Engine, prefix: &str, start: [i64; 2]) -> Table {
    engine.apply_batch(&[call("board.add_table", json!({ "layer": "F.SilkS", "start": start, "end": [start[0] + 60_000_000, start[1] + 12_000_000] }))]).unwrap();
    let table = tables(engine).pop().unwrap();
    let cells: Vec<String> = (0..table.cells.len()).map(|at| format!("{prefix}{at}")).collect();
    engine.apply_batch(&[call("board.edit_table", json!({ "id": table.uuid.to_string(), "cells": cells }))]).unwrap();
    tables(engine).pop().unwrap()
}

fn ids(table: &Table, cells: &[usize]) -> Vec<String> {
    cells.iter().map(|&at| table.cells[at].textbox.uuid.to_string()).collect()
}

fn texts(table: &Table) -> Vec<String> {
    table.cells.iter().map(|cell| cell.textbox.text.text.clone()).collect()
}

fn copied(engine: &super::Engine, table: &Table, cells: &[usize]) -> String {
    engine.query("clipboard.copy", &json!({ "ids": ids(table, cells) })).unwrap()["text"].as_str().unwrap().to_string()
}

fn find(engine: &super::Engine, id: Kiid) -> Table {
    tables(engine).into_iter().find(|table| table.uuid == id).unwrap()
}

#[test]
fn a_copy_of_cells_holds_the_table_cut_down_to_the_block_that_they_span() {
    let mut engine = board("table-copy-cells", &footprint(""));
    let table = lettered(&mut engine, "c", [0, 0]);
    let text = copied(&engine, &table, &[5, 6, 9, 10]);
    let clip = super::pcb_clipboard::parse(&text).expect("the clipboard reads as a board");
    let Some(Drawing::Table(cut)) = clip.drawings.first() else { panic!("the clipboard holds a table") };
    assert_eq!((cut.col_count, cut.row_count()), (2, 2));
    assert_eq!(texts(cut), ["c5", "c6", "c9", "c10"]);
    assert_eq!((cut.col_width(0), cut.col_width(1)), (table.col_width(1), table.col_width(2)));
    assert_eq!((cut.row_height(0), cut.row_height(1)), (table.row_height(1), table.row_height(2)));
}

#[test]
fn pasted_cells_fill_the_block_from_the_first_selected_cell_and_the_table_grows_where_it_lacks_room() {
    let mut engine = board("table-paste-cells", &footprint(""));
    let source = lettered(&mut engine, "s", [0, 0]);
    let target = lettered(&mut engine, "t", [0, 30_000_000]);
    let text = copied(&engine, &source, &[0, 1, 4, 5]);
    let before = find(&engine, target.uuid);
    assert_eq!((before.col_count, before.row_count()), (4, 4));

    engine.apply_batch(&[call("clipboard.paste", json!({ "document": "b.kicad_pcb", "text": text, "ids": ids(&before, &[10]) }))]).unwrap();
    let after = find(&engine, target.uuid);
    assert_eq!((after.col_count, after.row_count()), (4, 4), "the block fits");
    let shown = texts(&after);
    assert_eq!([shown[10].as_str(), shown[11].as_str(), shown[14].as_str(), shown[15].as_str()], ["s0", "s1", "s4", "s5"]);
    assert_eq!(shown[9], "t9", "cells outside the block keep their text");

    engine.undo().unwrap();
    engine.apply_batch(&[call("clipboard.paste", json!({ "document": "b.kicad_pcb", "text": copied(&engine, &source, &[0, 1, 4, 5]), "ids": ids(&before, &[15]) }))]).unwrap();
    let grown = find(&engine, target.uuid);
    assert_eq!((grown.col_count, grown.row_count()), (5, 5), "one row and one column are added");
    let shown = texts(&grown);
    assert_eq!([shown[18].as_str(), shown[19].as_str(), shown[23].as_str(), shown[24].as_str()], ["s0", "s1", "s4", "s5"]);
    assert_eq!(shown[0], "t0");
    engine.undo().unwrap();
    assert_eq!(texts(&find(&engine, target.uuid)), texts(&before), "one undo step");
}

#[test]
fn pasting_into_cells_is_refused_for_a_block_that_is_not_contiguous_merged_or_foreign() {
    let mut engine = board("table-paste-cells-refused", &footprint(""));
    let source = lettered(&mut engine, "s", [0, 0]);
    let target = lettered(&mut engine, "t", [0, 30_000_000]);
    let text = copied(&engine, &source, &[0]);
    let mut refused = |cells: Vec<String>| engine.apply_batch(&[call("clipboard.paste", json!({ "document": "b.kicad_pcb", "text": text.clone(), "ids": cells }))]).unwrap_err().to_string();
    assert!(refused(ids(&target, &[0, 2])).contains("must form a contiguous block"));
    let mixed = [ids(&target, &[0]), ids(&source, &[0])].concat();
    assert!(refused(mixed).contains("from different tables"));
    engine.apply_batch(&[call("board.table_merge_cells", json!({ "ids": ids(&target, &[0, 1, 4, 5]) }))]).unwrap();
    let merged = find(&engine, target.uuid);
    let error = engine.apply_batch(&[call("clipboard.paste", json!({ "document": "b.kicad_pcb", "text": text, "ids": ids(&merged, &[0]) }))]).unwrap_err().to_string();
    assert!(error.contains("Cannot paste into merged cells"), "{error}");
}

#[test]
fn copy_as_text_of_board_items_gives_the_shown_text_of_a_text_a_field_a_cell_and_a_table_in_the_given_order() {
    let mut engine = board("copy-as-text", &footprint(""));
    engine.apply_batch(&[call("board.add_text", json!({ "layer": "F.SilkS", "at": [1_000_000, 1_000_000], "text": "  Note on ${LAYER}  " }))]).unwrap();
    let note = engine.design().pcb().drawings.iter().find_map(|drawing| if let Drawing::Text(text) = drawing { Some(text.uuid) } else { None }).unwrap();
    let table = lettered(&mut engine, "c", [0, 10_000_000]);
    let reference = engine.design().pcb().footprints[0].fields[0].text.uuid;
    let footprint_id = engine.design().pcb().footprints[0].uuid;
    let ask = |ids: &[String]| engine.query("clipboard.copy_as_text", &json!({ "ids": ids })).unwrap()["text"].as_str().unwrap().to_string();
    assert_eq!(ask(&[note.to_string()]), "Note on F.Silkscreen", "the text is trimmed and its variables are resolved");
    assert_eq!(ask(&[reference.to_string()]), "R1", "a field gives its shown text");
    let columns = usize::try_from(table.col_count).unwrap();
    let whole: Vec<String> = (0..table.row_count()).map(|row| (0..columns).map(|column| format!("c{}", row * columns + column)).collect::<Vec<_>>().join("\t")).collect();
    assert_eq!(ask(&[table.uuid.to_string()]), whole.join("\n"), "a table gives a tab between its columns and a line end between its rows");
    assert_eq!(ask(&[table.cells[1].textbox.uuid.to_string()]), "c1", "a cell gives its text");
    assert_eq!(ask(&[reference.to_string(), footprint_id.to_string(), note.to_string()]), "R1\nNote on F.Silkscreen", "an item without text adds nothing, the others keep the order");
}
