use std::path::Path;

use rune::TextEdit;

use super::{TreeRow, super::{State, View, open}};

const PIC: &str = "D:/kelvin/symbol-editor/ui/pic_programmer/pic_programmer.kicad_pro";

pub(in crate::shell) fn editor() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_symbol_editor();
    Some(s)
}

#[test]
fn hidden_pins_and_fields_leave_the_drawing_when_their_toggles_turn_off() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("74xx:74LS280".into(), true);
    let drawn = |s: &crate::shell::State| s.canvases[crate::shell::SYMBOL].scene.primitive_count();
    let shown = drawn(&s);
    s.run(crate::shell::keymap::Action::SymbolShowHiddenPins);
    let without_pins = drawn(&s);
    assert!(without_pins < shown, "the hidden pin 3 is not drawn when hidden pins are off");
    s.run(crate::shell::keymap::Action::SymbolShowHiddenFields);
    assert!(drawn(&s) < without_pins, "the hidden fields are not drawn when hidden fields are off");
}

#[test]
fn a_symbol_opens_with_its_units_and_steps_through_them_in_a_ring() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    assert_eq!(s.ui.view, View::Symbol);
    assert!(matches!(s.symbol_editor.rows.first(), Some(TreeRow::Library { matches: None, .. })));
    s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
    let editor = &s.symbol_editor;
    assert_eq!((editor.units, editor.unit, editor.body_styles, editor.drawn), (3, 1, 1, true));
    s.step_symbol_unit(1);
    assert_eq!(s.symbol_editor.unit, 2);
    s.step_symbol_unit(-1);
    s.step_symbol_unit(-1);
    assert_eq!(s.symbol_editor.unit, 3);
    let with_types = s.canvases[crate::shell::SYMBOL].scene.primitive_count();
    s.run(crate::shell::keymap::Action::SymbolShowElectricalTypes);
    assert!(s.canvases[crate::shell::SYMBOL].scene.primitive_count() < with_types, "the electrical types are not drawn when they are off");
    s.run(crate::shell::keymap::Action::SymbolShowElectricalTypes);
    assert_eq!(s.canvases[crate::shell::SYMBOL].scene.primitive_count(), with_types);
    let hidden_pins = s.ui.symbol_editor.show_hidden_lib_pins;
    let before = s.canvases[crate::shell::SYMBOL].scene.primitive_count();
    s.run(crate::shell::keymap::Action::SymbolShowHiddenPins);
    assert_eq!(s.ui.symbol_editor.show_hidden_lib_pins, !hidden_pins);
    s.run(crate::shell::keymap::Action::SymbolShowHiddenPins);
    assert_eq!(s.canvases[crate::shell::SYMBOL].scene.primitive_count(), before);
    let hidden_fields = s.ui.symbol_editor.show_hidden_lib_fields;
    s.run(crate::shell::keymap::Action::SymbolShowHiddenFields);
    assert_eq!(s.ui.symbol_editor.show_hidden_lib_fields, !hidden_fields);
    s.run(crate::shell::keymap::Action::SymbolShowHiddenFields);
    assert_eq!(s.ui.symbol_editor.show_hidden_lib_fields, hidden_fields);
    s.run(crate::shell::keymap::Action::SymbolShowPinNumbers);
    assert!(s.symbol_editor.pin_numbers_forced);
    assert!(s.symbol_editor.units_locked && !s.synced_pins_on(), "the units of an op amp are locked, so they do not synchronize");
    s.run(crate::shell::keymap::Action::SymbolSyncedPins);
    assert!(!s.synced_pins_on());
    s.run(crate::shell::keymap::Action::SymbolNextUnit);
    assert_eq!(s.symbol_editor.unit, 1);
    s.run(crate::shell::keymap::Action::SymbolPreviousUnit);
    assert_eq!(s.symbol_editor.unit, 3);
    s.step_symbol_body_style(1);
    assert_eq!(s.symbol_editor.body_style, 1);
    assert!(s.symbol_editor.extent.is_some());
}

#[test]
fn a_filter_lists_the_libraries_that_hold_a_match_and_an_unknown_symbol_does_not_open() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.symbol_editor.filter = TextEdit::new("lm358");
    s.symbol_rows();
    assert!(matches!(s.symbol_editor.rows.first(), Some(TreeRow::Library { nickname, matches: Some(_) }) if nickname == "Amplifier_Operational"));
    s.open_library_symbol("Amplifier_Operational:NoSuchSymbol".into(), false);
    assert_eq!(s.symbol_editor.open, None);
    assert_eq!(s.symbol_editor.problem.as_ref().map(|(title, _)| title.as_str()), Some("Amplifier_Operational:NoSuchSymbol did not open"));
}

#[test]
fn the_best_match_waits_under_the_cursor_and_enter_opens_it_and_leaves_for_the_view_it_came_from() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let back = s.symbol_editor.back;
    s.symbol_editor.filter = TextEdit::new("lm358");
    s.symbol_filter_changed();
    assert!(matches!(s.symbol_editor.rows[s.symbol_editor.cursor], TreeRow::Symbol { .. }));
    s.activate_symbol_row();
    assert!(s.symbol_editor.open.as_deref().is_some_and(|lib_id| lib_id.ends_with(":LM358")));
    assert!(s.clear_symbol_filter());
    assert!(!s.clear_symbol_filter());
    assert!(matches!(s.symbol_editor.rows[s.symbol_editor.cursor], TreeRow::Symbol { .. }));
    s.show_symbol_editor();
    assert_eq!(Some(s.ui.view), back);
}

#[test]
fn edit_library_symbol_opens_the_library_symbol_of_the_selected_schematic_symbol() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.show_symbol_editor();
    s.set_view(View::Schematic);
    assert_eq!(s.selected_library_symbol(), None);
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let symbol = schematic
        .screens
        .iter()
        .flat_map(|loaded| &loaded.screen.items)
        .find_map(|item| match item {
            kelvin_engine::sch::screen::SchItem::Symbol(symbol) if symbol.lib_id.is_valid() && !symbol.lib_id.lib_nickname.is_empty() => Some((symbol.uuid, symbol.lib_id.format())),
            _ => None,
        })
        .unwrap();
    s.selected.insert(symbol.0);
    s.edit_library_symbol();
    assert_eq!(s.ui.view, View::Symbol);
    assert_eq!(s.symbol_editor.open.as_deref(), Some(symbol.1.as_str()));
    assert!(s.selected.is_empty());
    s.show_symbol_editor();
    assert_eq!(s.ui.view, View::Schematic);
}

#[test]
fn a_field_edit_commits_through_lib_field_set_and_a_refusal_keeps_the_typed_text() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), false);
    assert!(s.symbol_editor.fields.iter().any(|row| row.name == "Reference" && row.text == "R"));
    assert!(!s.symbol_editor.edited);
    s.symbol_editor.field_text = TextEdit::new("https://example.com/r.pdf");
    s.symbol_editor.edit = Some(super::FieldEdit { name: "Datasheet".into(), error: None, armed: true });
    assert!(s.commit_symbol_field());
    assert!(s.symbol_editor.edit.is_none());
    assert!(s.symbol_editor.fields.iter().any(|row| row.name == "Datasheet" && row.text == "https://example.com/r.pdf"));
    assert!(s.symbol_editor.edited);
    s.symbol_editor.field_text = TextEdit::new("123");
    s.symbol_editor.edit = Some(super::FieldEdit { name: "Reference".into(), error: None, armed: true });
    assert!(!s.commit_symbol_field());
    assert_eq!(s.symbol_editor.field_text.text, "123");
    assert!(s.symbol_editor.edit.as_ref().is_some_and(|edit| edit.error.is_some()));
}

#[test]
fn a_symbol_library_edit_is_unsaved_work_that_leaving_the_project_asks_about() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), false);
    assert!(!crate::shell::leaving::holds(&s));
    s.symbol_editor.field_text = TextEdit::new("https://example.com/r.pdf");
    s.symbol_editor.edit = Some(super::FieldEdit { name: "Datasheet".into(), error: None, armed: true });
    assert!(s.commit_symbol_field());
    assert!(crate::shell::leaving::holds(&s), "a quit would drop the edit of the library");
    let left = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = left.clone();
    s.before_leaving_the_project(move |_| seen.set(true));
    assert!(s.confirm.is_open() && !left.get());
    crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::No);
    assert!(left.get());
}

#[test]
fn the_pins_of_the_shown_unit_are_listed_in_number_order() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM358".into(), false);
    let numbers: Vec<&str> = s.symbol_editor.pin_rows.iter().map(|pin| pin.number.as_str()).collect();
    assert_eq!(numbers, ["1", "2", "3"]);
    s.step_symbol_unit(1);
    let numbers: Vec<&str> = s.symbol_editor.pin_rows.iter().map(|pin| pin.number.as_str()).collect();
    assert_eq!(numbers, ["5", "6", "7"]);
}

#[test]
fn the_next_and_previous_symbol_walk_the_listed_symbols_and_stop_at_the_ends() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.symbol_editor.filter = TextEdit::new("lm358");
    s.symbol_filter_changed();
    s.activate_symbol_row();
    let first = s.symbol_editor.open.clone();
    let listed = s.symbol_editor.rows.iter().filter(|row| matches!(row, TreeRow::Symbol { .. })).count();
    s.step_symbol(-1);
    assert_eq!(s.symbol_editor.open, first, "the first listed symbol has no previous one");
    s.step_symbol(1);
    assert_eq!(s.symbol_editor.open != first, listed > 1);
    s.step_symbol(-1);
    assert_eq!(s.symbol_editor.open, first);
}

#[test]
fn the_pin_table_edits_adds_and_deletes_pins_and_one_undo_takes_all_of_it_back() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_pin_table();
    let t = s.pin_table.as_ref().expect("the table opens on a symbol");
    assert_eq!((t.rows.len(), t.numbers().get_summary(), t.numbers().get_duplicates()), (8, "1-8".to_owned(), "none".to_owned()));
    let mut tx = rune::Tx::default();
    s.pin_table_begin(0, 1, Some("OUT_A"), &mut tx);
    s.pin_table_commit(0, 0, &mut tx);
    s.pin_table_add();
    s.pin_table_activate(7, 0, &mut tx);
    s.pin_table_delete();
    s.pin_table_add();
    let t = s.pin_table.as_ref().unwrap();
    assert_eq!((t.rows.len(), t.removed.len(), t.numbers().get_summary()), (9, 1, "1-7,9-10".to_owned()));
    s.pin_table_ok();
    assert!(s.pin_table.is_none());
    let pins = |s: &State| s.engine.as_ref().unwrap().query("lib_symbol.pin_table", &serde_json::json!({ "library": "Amplifier_Operational", "symbol": "LM2904" })).unwrap()["pins"].clone();
    let after = pins(&s);
    let numbers: Vec<&str> = after.as_array().unwrap().iter().map(|pin| pin["number"].as_str().unwrap()).collect();
    assert!(numbers.contains(&"9") && numbers.contains(&"10") && !numbers.contains(&"8"), "{numbers:?}");
    assert!(after.as_array().unwrap().iter().any(|pin| pin["name"] == "OUT_A"));
    s.history_apply(false).unwrap();
    let back = pins(&s);
    let numbers: Vec<&str> = back.as_array().unwrap().iter().map(|pin| pin["number"].as_str().unwrap()).collect();
    assert_eq!(numbers.len(), 8);
    assert!(numbers.contains(&"8") && !numbers.contains(&"9") && !back.as_array().unwrap().iter().any(|pin| pin["name"] == "OUT_A"));
}

#[test]
fn the_library_references_dialog_relinks_a_symbol_and_reports_a_missing_library_without_closing() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    s.run(crate::shell::keymap::Action::EditSymbolLibraryLinks);
    let links = s.lib_links.as_ref().expect("the dialog opens on a schematic");
    assert_eq!(links.rows[0].references, "U1");
    assert_eq!(links.rows[0].lib_id, "pic_programmer:24C16");
    s.lib_links.as_mut().unwrap().rows[0].new = TextEdit::new("Nowhere:R");
    s.lib_links_ok();
    let status = s.lib_links.as_ref().expect("the dialog stays open on an error").status.clone();
    assert_eq!(status, Some(("Error loading symbol R from library Nowhere.".to_owned(), true)));
    s.lib_links.as_mut().unwrap().rows[0].new = TextEdit::new("Device:R");
    s.lib_links_ok();
    assert!(s.lib_links.is_none());
    let rows = s.engine.as_ref().unwrap().query("symbol.library_links", &serde_json::json!({})).unwrap()["rows"].clone();
    assert!(rows.as_array().unwrap().iter().any(|row| row["lib_id"] == "Device:R" && row["references"] == "U1"), "{rows}");
    s.history_apply(false).unwrap();
}

#[test]
fn a_pin_number_that_two_rows_share_marks_both_rows_in_the_pin_table() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_pin_table();
    let mut tx = rune::Tx::default();
    assert!(!(0..8).any(|at| s.pin_table.as_ref().unwrap().is_duplicate(at)));
    s.pin_table_begin(0, 0, Some("2"), &mut tx);
    s.pin_table_commit(0, 0, &mut tx);
    let t = s.pin_table.as_ref().unwrap();
    let marked: Vec<usize> = (0..8).filter(|at| t.is_duplicate(*at)).collect();
    assert_eq!(marked, vec![0, 1]);
    assert_eq!(t.length_unit(), "mm");
}

#[test]
fn the_library_fields_table_edits_cells_adds_a_field_and_one_undo_takes_all_of_it_back() {
    use crate::lib_fields::{Step, table};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
    s.run(crate::shell::keymap::Action::SymbolLibraryFieldsTable);
    table(&mut s).filter = TextEdit::new("LM358");
    s.lib_fields_filter();
    let t = table(&mut s);
    assert_eq!((t.shown_rows.len(), t.scope), (1, crate::lib_fields::Scope::Whole));
    let column = |t: &crate::lib_fields::LibFields, name: &str| t.columns.iter().position(|column| column.name == name).unwrap();
    let (keywords, exclude) = (column(t, "Keywords"), column(t, "${EXCLUDE_FROM_BOM}"));
    let mut tx = rune::Tx::default();
    s.lib_fields_begin(0, keywords, Some("dual amplifier"), &mut tx);
    s.lib_fields_commit(Step::Stay, &mut tx);
    s.lib_fields_begin(0, exclude, None, &mut tx);
    table(&mut s).new_field = TextEdit::new("Manufacturer");
    s.lib_fields_add(&mut tx);
    let t = table(&mut s);
    assert!(t.dirty());
    t.new_field = TextEdit::new("manufacturer");
    s.lib_fields_add(&mut tx);
    assert_eq!(table(&mut s).new_error.as_deref(), Some("Field name 'manufacturer' already in use."));
    let maker = column(table(&mut s), "Manufacturer");
    s.lib_fields_begin(0, maker, Some("Texas Instruments"), &mut tx);
    s.lib_fields_commit(Step::Stay, &mut tx);
    s.lib_fields_ok();
    assert!(s.lib_fields.is_none());
    let row = |s: &State| {
        let answer = s.engine.as_ref().unwrap().query("symbol_library.fields_table", &serde_json::json!({ "library": "Amplifier_Operational", "related_to": "LM358" })).unwrap();
        answer["rows"].as_array().unwrap().iter().find(|row| row["symbol"] == "LM358").unwrap()["values"].clone()
    };
    let after = row(&s);
    assert_eq!((after["Keywords"].as_str(), after["${EXCLUDE_FROM_BOM}"].as_str(), after["Manufacturer"].as_str()), (Some("dual amplifier"), Some("1"), Some("Texas Instruments")));
    s.history_apply(false).unwrap();
    let back = row(&s);
    assert_eq!((back["Keywords"].as_str(), back["${EXCLUDE_FROM_BOM}"].as_str(), back.get("Manufacturer")), (Some("dual opamp"), Some("0"), None));
}

#[test]
fn the_library_fields_table_groups_symbols_by_a_field_shows_mixed_values_and_one_edit_reaches_every_member() {
    use crate::lib_fields::{MIXED, Step, table};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
    s.run(crate::shell::keymap::Action::SymbolLibraryFieldsTable);
    table(&mut s).filter = TextEdit::new("LM3*");
    s.lib_fields_filter();
    let t = table(&mut s);
    let matching = t.shown_rows.len();
    assert!(matching > 2, "the filter keeps several symbols, {matching}");
    let column = |t: &crate::lib_fields::LibFields, name: &str| t.columns.iter().position(|column| column.name == name).unwrap();
    let (reference, value, keywords, name) = (column(t, "Reference"), column(t, "Value"), column(t, "Keywords"), column(t, "Symbol Name"));
    s.lib_fields_group_by(reference);
    assert_eq!(table(&mut s).shown_rows.len(), matching, "without the grouping switch nothing is grouped");
    s.lib_fields_grouping();
    let t = table(&mut s);
    assert_eq!(t.shown_rows.len(), 1, "every symbol has the same reference, so one group remains");
    assert_eq!(t.targets(0).len(), matching);
    assert_eq!(t.shown_cell(0, value), MIXED);
    assert_eq!(t.shown_cell(0, reference), "U");
    assert!(t.shown_cell(0, name).contains(','), "the group row lists its symbol names");
    s.lib_fields_expand(0);
    assert_eq!(table(&mut s).shown_rows.len(), matching + 1, "expanding lists each member under its group row");
    let mut tx = rune::Tx::default();
    s.lib_fields_begin(0, keywords, Some("grouped edit"), &mut tx);
    s.lib_fields_commit(Step::Stay, &mut tx);
    s.lib_fields_begin(0, value, None, &mut tx);
    s.lib_fields_commit(Step::Stay, &mut tx);
    let t = table(&mut s);
    assert!(t.targets(0).iter().all(|member| t.rows[*member].cells[keywords] == "grouped edit"), "the edit reached every member");
    assert!(t.targets(0).iter().all(|member| t.rows[*member].cells[value] != MIXED), "an edit that changes nothing leaves the mixed values alone");
    assert!(!t.is_group(1), "a member row under the group row stands for itself");
    s.lib_fields_ok();
    let answer = s.engine.as_ref().unwrap().query("symbol_library.fields_table", &serde_json::json!({ "library": "Amplifier_Operational" })).unwrap();
    let written = answer["rows"].as_array().unwrap().iter().filter(|row| row["values"]["Keywords"] == "grouped edit").count();
    assert_eq!(written, matching, "the library holds the edit on exactly the grouped symbols");
}

#[test]
fn a_change_of_scope_in_the_library_fields_table_keeps_the_edits_that_are_not_applied() {
    use crate::lib_fields::{Scope, Step, table};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
    s.run(crate::shell::keymap::Action::SymbolLibraryFieldsTable);
    let mut tx = rune::Tx::default();
    table(&mut s).new_field = TextEdit::new("Manufacturer");
    s.lib_fields_add(&mut tx);
    let column = |t: &crate::lib_fields::LibFields, name: &str| t.columns.iter().position(|column| column.name == name).unwrap();
    let (keywords, maker) = (column(table(&mut s), "Keywords"), column(table(&mut s), "Manufacturer"));
    let row = table(&mut s).rows.iter().position(|row| row.symbol == "LM358").unwrap();
    let shown = table(&mut s).shown_rows.iter().position(|at| *at == row).unwrap();
    s.lib_fields_begin(shown, keywords, Some("kept across scopes"), &mut tx);
    s.lib_fields_commit(Step::Stay, &mut tx);
    s.lib_fields_begin(shown, maker, Some("Texas Instruments"), &mut tx);
    s.lib_fields_commit(Step::Stay, &mut tx);
    let other = if table(&mut s).scope == Scope::Whole { Scope::Related } else { Scope::Whole };
    s.lib_fields_scope(other);
    let t = table(&mut s);
    let row = t.rows.iter().find(|row| row.symbol == "LM358").unwrap();
    let (keywords, maker) = (column(t, "Keywords"), column(t, "Manufacturer"));
    assert_eq!((row.cells[keywords].as_str(), row.cells[maker].as_str()), ("kept across scopes", "Texas Instruments"));
    assert!(t.dirty());
}

#[test]
fn the_text_box_tool_opens_its_form_between_two_corners_and_the_anchor_tool_moves_the_anchor() {
    use super::super::tools::{self, SymbolDrawKind};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let first_pin_x = |s: &State| s.engine.as_ref().unwrap().query("lib_symbol.pin_table", &serde_json::json!({ "library": "Device", "symbol": "R" })).unwrap()["pins"][0]["at"][0].as_i64().unwrap();
    let before = first_pin_x(&s);
    tools::symbol_draw_scene(&mut s, SymbolDrawKind::Anchor, &[(12700, 0)], (12700, 0));
    let mut tx = rune::Tx::default();
    tools::finish_symbol_draw(&mut s, &mut tx);
    assert_eq!(first_pin_x(&s), before - 1_270_000);
    s.history_apply(false).unwrap();
    assert_eq!(first_pin_x(&s), before);
    tools::symbol_draw_scene(&mut s, SymbolDrawKind::TextBox, &[(15240, -12700), (35560, 12700)], (35560, 12700));
    tools::finish_symbol_draw(&mut s, &mut tx);
    let form = s.palette.form.as_ref().expect("the text box form opens");
    assert_eq!(form.name, "lib_text_box.add");
    let values = form.values();
    assert_eq!((values["start"].clone(), values["end"].clone()), (serde_json::json!([1_524_000, -1_270_000]), serde_json::json!([3_556_000, 1_270_000])));
}

#[test]
fn the_lines_and_the_polygon_tool_add_one_shape_each_with_the_default_line_width_and_one_undo_takes_each_back() {
    use super::super::tools::{self, SymbolDrawKind};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let count = |s: &State| s.engine.as_ref().unwrap().query("lib_symbol.items", &serde_json::json!({ "library": "Device", "symbol": "R" })).unwrap()["items"].as_array().unwrap().len();
    let widths = |s: &State| -> Vec<i32> {
        let library = s.engine.as_ref().unwrap().design().library_view("Device").unwrap();
        library.symbol("R").unwrap().items.iter().filter_map(|item| match item { kelvin_engine::sch::lib_symbol::LibItem::Shape(shape) => Some(shape.stroke.width), _ => None }).collect()
    };
    let before = count(&s);
    s.ui.symbol_editor.defaults_line_width = 20;
    let mut tx = rune::Tx::default();
    for (at, kind) in [SymbolDrawKind::Polyline, SymbolDrawKind::Polygon].into_iter().enumerate() {
        tools::symbol_draw_scene(&mut s, kind, &[(0, 0), (12700, 0), (12700, 12700)], (12700, 12700));
        tools::finish_symbol_draw(&mut s, &mut tx);
        assert_eq!(count(&s), before + at + 1);
    }
    assert_eq!(widths(&s).iter().filter(|width| **width == 5080).count(), 2, "a new shape takes the default line width of the settings, 20 mils");
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before + 1);
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before);
}

#[test]
fn the_symbol_editor_action_toggles_the_view_and_edit_library_symbol_opens_the_selected_symbol() {
    use crate::shell::keymap::Action;
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.run(Action::SymbolEditor);
    assert_eq!(s.ui.view, View::Board, "the action returns to the view that it came from");
    s.set_view(View::Schematic);
    let (id, lib_id) = s
        .engine
        .as_ref()
        .unwrap()
        .design()
        .schematic
        .as_ref()
        .unwrap()
        .screens
        .iter()
        .flat_map(|loaded| &loaded.screen.items)
        .find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.lib_id.format().starts_with("pic_programmer:") => Some((symbol.uuid, symbol.lib_id.format())),
            _ => None,
        })
        .expect("the schematic has a symbol of the project library");
    s.selected = [id].into_iter().collect();
    s.run(Action::EditLibSymbol);
    assert_eq!(s.ui.view, View::Symbol);
    assert_eq!(s.symbol_editor.open.as_deref(), Some(lib_id.as_str()));
    s.run(Action::SymbolEditor);
    assert_eq!(s.ui.view, View::Schematic);
}

#[test]
fn export_symbol_as_svg_asks_for_a_file_and_writes_the_shown_unit_to_it() {
    use crate::shell::keymap::Action;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.run(Action::SymbolExportSvg);
    assert!(s.take_symbol_svg(&mut rune::Tx::default()), "the request is taken");
    assert!(!s.take_symbol_svg(&mut rune::Tx::default()), "the request is taken once");
    s.open_library_symbol("Device:R".into(), true);
    s.run(Action::SymbolExportSvg);
    assert!(s.take_symbol_svg(&mut rune::Tx::default()), "the file dialog is requested");
    let directory = std::env::temp_dir().join(format!("kelvin-symbol-svg-test-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    s.export_symbol_svg_to("Device", "R", &directory.join("resistor"));
    let svg = std::fs::read_to_string(directory.join("resistor.svg")).expect("the chosen file gets the extension");
    assert!(svg.contains("<svg"), "{svg}");
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1, "one file, not one for each unit");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn export_view_as_png_asks_for_a_file_once_for_each_request_and_says_when_no_symbol_is_open() {
    use crate::shell::keymap::Action;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.run(Action::SymbolExportView);
    assert!(s.take_symbol_view_png(&mut rune::Tx::default()), "the request is taken");
    assert!(!s.take_symbol_view_png(&mut rune::Tx::default()), "the request is taken once");
    s.open_library_symbol("Device:R".into(), true);
    s.run(Action::SymbolExportView);
    assert!(s.take_symbol_view_png(&mut rune::Tx::default()), "the file dialog is requested");
    assert!(!s.symbol_editor.view_png_requested);
}

#[test]
fn the_synchronized_pins_mode_returns_to_its_default_when_another_symbol_opens() {
    use crate::shell::keymap::Action;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R_Network03_Split".into(), true);
    assert!(s.symbol_editor.units > 1 && !s.symbol_editor.units_locked && s.synced_pins_on(), "interchangeable units start synchronized: units {} locked {} parent {:?}", s.symbol_editor.units, s.symbol_editor.units_locked, s.symbol_editor.parent);
    s.run(Action::SymbolSyncedPins);
    assert!(!s.synced_pins_on());
    s.open_library_symbol("Device:R".into(), true);
    assert!(!s.synced_pins_on(), "a single unit symbol has no synchronized pins");
    s.open_library_symbol("Device:R_Network03_Split".into(), true);
    assert!(s.synced_pins_on(), "the mode is not kept from the last symbol");
    s.symbol_editor.units_locked = true;
    assert!(!s.synced_pins_on(), "units that are locked do not synchronize");
}

fn pin_names(s: &State) -> Vec<(String, String)> {
    let answer = s.engine.as_ref().unwrap().query("lib_symbol.pin_table", &serde_json::json!({ "library": "Amplifier_Operational", "symbol": "LM2904" })).unwrap();
    let mut pins: Vec<(String, String)> = answer["pins"].as_array().unwrap().iter().map(|pin| (pin["number"].as_str().unwrap().to_owned(), pin["name"].as_str().unwrap().to_owned())).collect();
    pins.sort();
    pins
}

#[test]
fn the_pin_table_groups_pins_by_name_edits_a_group_as_one_and_renumbers_it_from_its_number_list() {
    use crate::pin_table::{NAME, NUMBER};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_pin_table();
    let names: std::collections::HashSet<String> = s.pin_table.as_ref().unwrap().rows.iter().map(|draft| draft.cells[NAME].clone()).collect();
    assert!(names.len() < 8 && !s.pin_table.as_ref().unwrap().counted);
    s.pin_table_group_by_name();
    let t = s.pin_table.as_ref().unwrap();
    assert!(t.counted && t.by_name);
    assert_eq!(t.layout.len(), names.len(), "one grid row for each name");
    assert_eq!(t.layout.iter().map(Vec::len).sum::<usize>(), 8, "every pin is in a row");
    let row = t.layout.iter().position(|row| row.len() > 1).expect("a name that two pins share");
    let drafts = t.layout[row].clone();
    let joined = drafts.iter().map(|&at| t.rows[at].cells[NUMBER].clone()).collect::<Vec<_>>().join(", ");
    assert_eq!(t.row_text(row, NUMBER), joined, "the numbers of a group are joined with a comma");
    let mut tx = rune::Tx::default();
    s.pin_table_begin(row, 7, Some("5.08"), &mut tx);
    s.pin_table_commit(0, 0, &mut tx);
    let t = s.pin_table.as_ref().unwrap();
    assert!(drafts.iter().all(|&at| t.rows[at].cells[7] == "5080000"), "a cell of a group is set in each of its pins");
    let renumbered = format!("{joined}, 20, 21");
    s.pin_table_begin(row, 0, Some(&renumbered), &mut tx);
    s.pin_table_commit(0, 0, &mut tx);
    let t = s.pin_table.as_ref().unwrap();
    assert_eq!((t.rows.len(), t.layout[row].len(), t.row_text(row, NUMBER)), (10, drafts.len() + 2, renumbered.clone()), "a longer list adds pins");
    let added = t.layout[row].last().copied().unwrap();
    let (first, last) = (&t.rows[t.layout[row][drafts.len() - 1]], &t.rows[added]);
    assert_eq!((&last.cells[NAME], &last.cells[2], &last.cells[11]), (&first.cells[NAME], &first.cells[2], &first.cells[11]), "a new pin takes name, type and unit from the last pin");
    assert_eq!(last.cells[9].parse::<i64>().unwrap() - t.rows[added - 1].cells[9].parse::<i64>().unwrap(), if ["left", "right"].contains(&first.cells[4].as_str()) { -2_540_000 } else { 0 }, "the new pin steps by the pin pitch of the settings");
    s.pin_table_begin(row, 0, Some("20"), &mut tx);
    s.pin_table_commit(0, 0, &mut tx);
    let t = s.pin_table.as_ref().unwrap();
    assert_eq!((t.rows.len(), t.layout[row].len(), t.removed.len()), (9 - drafts.len(), 1, drafts.len() - 1), "a shorter list removes the last pins");
}

#[test]
fn the_pin_table_groups_the_ticked_rows_shows_mixed_values_and_sets_a_cell_in_all_of_them() {
    use crate::pin_table::{NAME, rows::MIXED};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_pin_table();
    s.pin_table_group_selected();
    assert!(!s.pin_table.as_ref().unwrap().counted, "one ticked row groups nothing");
    let before = s.pin_table.as_ref().unwrap().layout.len();
    s.pin_table_mark(1);
    s.pin_table_mark(3);
    s.pin_table_group_selected();
    let t = s.pin_table.as_ref().unwrap();
    assert!(t.counted && !t.by_name && t.marked.is_empty());
    assert_eq!((t.layout.len(), t.layout[0].len()), (before - 1, 2), "the group is the first row and the other pins keep their rows");
    let differing = t.rows[t.layout[0][0]].cells[NAME] != t.rows[t.layout[0][1]].cells[NAME];
    assert_eq!(t.row_text(0, NAME) == MIXED, differing, "names that differ show as mixed values");
    let mut tx = rune::Tx::default();
    s.pin_table_begin(0, 2, None, &mut tx);
    let t = s.pin_table.as_ref().unwrap();
    assert_eq!(t.rows[t.layout[0][0]].cells[2], t.rows[t.layout[0][1]].cells[2], "the electrical type is set in both pins");
    s.pin_table_begin(0, 1, None, &mut tx);
    s.pin_table_commit(0, 0, &mut tx);
    let t = s.pin_table.as_ref().unwrap();
    if differing {
        assert!(t.layout[0].iter().any(|&at| t.rows[at].cells[NAME] != t.rows[t.layout[0][0]].cells[NAME]), "the mixed text is no value: the names stay as they are");
    }
    s.pin_table_begin(0, 1, Some("SHARED"), &mut tx);
    s.pin_table_commit(0, 0, &mut tx);
    assert_eq!(s.pin_table.as_ref().unwrap().row_text(0, NAME), "SHARED");
    s.pin_table_mark(0);
    s.pin_table_delete();
    let t = s.pin_table.as_ref().unwrap();
    assert_eq!((t.rows.len(), t.layout.len(), t.removed.len()), (6, before - 2, 2), "Delete removes every pin of the ticked rows");
    s.pin_table_ok();
    assert_eq!(pin_names(&s).len(), 6);
    s.history_apply(false).unwrap();
    assert_eq!(pin_names(&s).len(), 8);
}

#[test]
fn the_pin_table_filters_by_unit_body_style_and_selection() {
    use crate::pin_table::{BODY, Filter};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_pin_table();
    let rows = |s: &State| s.pin_table.as_ref().unwrap().layout.len();
    assert_eq!(rows(&s), 8);
    s.pin_table_filter(Filter::Unit);
    assert_eq!(rows(&s), 3, "the pins of unit A and the pins of all units");
    s.pin_table_filter(Filter::Unit);
    assert_eq!(rows(&s), 8);
    s.pin_table.as_mut().unwrap().rows[0].cells[BODY] = "2".to_owned();
    s.pin_table_filter(Filter::Body);
    assert_eq!(rows(&s), 7, "a pin of the alternate body style is left out");
    s.pin_table_filter(Filter::Body);
    let ids: Vec<String> = s.pin_table.as_ref().unwrap().rows.iter().take(3).filter_map(|draft| draft.id.clone()).collect();
    s.pin_table.as_mut().unwrap().selection = ids.into_iter().collect();
    s.pin_table_filter(Filter::Selection);
    assert_eq!(rows(&s), 3, "only the pins that the editor has selected");
    s.pin_table_filter(Filter::Selection);
    assert_eq!(rows(&s), 8);
}

#[test]
fn the_pin_table_exports_all_pins_or_only_the_shown_pins_with_the_edits_that_ok_has_not_applied() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_pin_table();
    let mut tx = rune::Tx::default();
    s.pin_table_begin(0, 1, Some("EDITED"), &mut tx);
    s.pin_table_commit(0, 0, &mut tx);
    let (csv, count) = s.pin_table_export_text().unwrap();
    assert_eq!((count, csv.lines().count()), (8, 9), "all pins and the header");
    assert!(csv.contains("EDITED"), "an edit that OK has not applied is in the file");
    s.pin_table_filter(crate::pin_table::Filter::Unit);
    s.pin_table.as_mut().unwrap().export_shown_only = true;
    let shown = s.pin_table.as_ref().unwrap().layout.iter().map(Vec::len).sum::<usize>();
    let (csv, count) = s.pin_table_export_text().unwrap();
    assert!(shown < 8 && count == shown && csv.lines().count() == shown + 1, "only the pins of the current unit");
    s.pin_table.as_mut().unwrap().export_shown_only = false;
    assert_eq!(s.pin_table_export_text().unwrap().1, 8, "the filter does not matter for all pins");
}

#[test]
fn the_pin_table_imports_a_table_to_replace_or_to_append_and_asks_about_the_messages_first() {
    use crate::pin_table::transfer::Source;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_pin_table();
    let (csv, _) = s.pin_table_export_text().unwrap();
    s.pin_table.as_mut().unwrap().import_replace = false;
    s.pin_table_read(Source::Text(&csv));
    let t = s.pin_table.as_ref().unwrap();
    assert_eq!((t.rows.len(), t.removed.len(), t.pending.is_none()), (16, 0, true), "append: the read pins join the pins");
    s.pin_table.as_mut().unwrap().import_replace = true;
    s.pin_table_read(Source::Text(&csv));
    let t = s.pin_table.as_ref().unwrap();
    assert_eq!((t.rows.len(), t.removed.len(), t.layout.len()), (8, 8, 8), "replace is the choice at first: it removes the pins that the symbol has and keeps the read ones");
    assert!(t.rows.iter().all(|draft| draft.id.is_none()));
    let bad = "Number\tColour\n30\tred\n";
    s.pin_table_read(Source::Text(bad));
    let t = s.pin_table.as_ref().unwrap();
    assert!(t.pending.as_ref().is_some_and(|pending| pending.messages.iter().any(|message| message.contains("Unknown columns"))));
    assert_eq!(t.rows.len(), 8, "nothing is read before the answer");
    s.pin_table_import_answer(false);
    let t = s.pin_table.as_ref().unwrap();
    assert!(t.pending.is_none() && t.rows.len() == 8, "Cancel drops the table");
    s.pin_table_read(Source::Text(bad));
    s.pin_table_import_answer(true);
    assert_eq!(s.pin_table.as_ref().unwrap().rows.len(), 1, "the answer OK reads the table in spite of the messages");
    let directory = std::env::temp_dir().join(format!("kelvin-pin-table-import-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("pins.csv"), &csv).unwrap();
    s.pin_table_read(Source::File(&directory.join("pins.csv")));
    assert_eq!(s.pin_table.as_ref().unwrap().rows.len(), 8, "a file is read like the clipboard");
    s.pin_table_ok();
    assert_eq!(pin_names(&s).len(), 8);
    let _ = std::fs::remove_dir_all(&directory);
}

fn lib_symbol(s: &State, name: &str) -> kelvin_engine::sch::lib_symbol::LibSymbol {
    s.symbol_view("Amplifier_Operational", name).unwrap()
}

#[test]
fn the_symbol_properties_dialog_writes_name_keywords_fields_and_pin_text_options_as_one_undo_step() {
    use kelvin_engine::sch::common::HAlign;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_lib_properties();
    let p = s.lib_properties.as_mut().unwrap();
    assert_eq!((p.fields.len(), p.name.text.as_str(), p.derived), (5, "LM2904", false));
    p.name = TextEdit::new("LM2904X");
    p.keywords = TextEdit::new("dual precision");
    p.numbers = false;
    p.inside = false;
    s.lib_properties_add_field();
    s.lib_properties_add_field();
    let p = s.lib_properties.as_mut().unwrap();
    let (first, second) = (p.fields.len() - 2, p.fields.len() - 1);
    p.fields[first].name = TextEdit::new("MPN");
    p.fields[first].text = TextEdit::new("A1");
    p.fields[first].bold = true;
    p.fields[first].h = 2;
    p.fields[second].name = TextEdit::new("Tolerance");
    p.fields[second].text = TextEdit::new("1%");
    s.lib_properties_move_field(second, false);
    s.lib_properties_ok();
    assert!(s.lib_properties.is_none());
    assert_eq!(s.symbol_editor.open.as_deref(), Some("Amplifier_Operational:LM2904X"));
    let symbol = lib_symbol(&s, "LM2904X");
    let order: Vec<String> = symbol.ordered_fields().iter().skip(5).map(|field| field.display_name()).collect();
    assert_eq!(order, ["Tolerance", "MPN"], "the move up put Tolerance first");
    let mpn = symbol.field_by_name("MPN").unwrap();
    assert_eq!((symbol.keywords.as_str(), symbol.show_pin_numbers, symbol.pin_name_offset, mpn.text.text.as_str(), mpn.text.bold, mpn.text.h_align), ("dual precision", false, 0, "A1", true, HAlign::Right));
    s.history_apply(false).unwrap();
    let back = lib_symbol(&s, "LM2904");
    assert!(back.show_pin_numbers && back.field_by_name("MPN").is_none() && back.keywords != "dual precision", "one undo takes the whole dialog back");
}

#[test]
fn the_symbol_properties_dialog_sets_power_units_body_styles_filters_and_jumpers_and_refuses_bad_input() {
    use crate::lib_properties::Tab;
    use kelvin_engine::sch::lib_symbol::PowerKind;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_lib_properties();
    s.lib_properties_tab(Tab::Units);
    s.lib_properties_body(2);
    let p = s.lib_properties.as_mut().unwrap();
    p.body_names[0] = TextEdit::new("Standard");
    s.lib_properties_ok();
    let status = s.lib_properties.as_ref().expect("the dialog stays open on a refusal").status.clone();
    assert_eq!(status, Some(("Custom body styles must have at least 2 entries".to_owned(), true)));
    let p = s.lib_properties.as_mut().unwrap();
    p.body_names[1] = TextEdit::new("Alternate");
    p.unit_count = TextEdit::new("2");
    s.lib_properties_unit_count();
    let p = s.lib_properties.as_mut().unwrap();
    assert_eq!(p.unit_names.len(), 2);
    p.unit_names[1] = TextEdit::new("Spare");
    s.lib_properties_list("filters", true, 0);
    s.lib_properties_list("filters", true, 0);
    let p = s.lib_properties.as_mut().unwrap();
    p.filters[0] = TextEdit::new("SOIC*");
    s.lib_properties_list("groups", true, 0);
    let p = s.lib_properties.as_mut().unwrap();
    p.groups[0] = TextEdit::new("1, 2");
    s.lib_properties_flip("jumpers");
    s.lib_properties_power(1);
    assert_eq!(s.lib_properties.as_ref().unwrap().exclude, [true; 4], "a power symbol is excluded from everything");
    s.lib_properties_exclude(0);
    assert!(s.lib_properties.as_ref().unwrap().exclude[0], "the attributes of a power symbol cannot change");
    s.lib_properties_ok();
    let status = s.lib_properties.as_ref().map(|p| p.status.clone());
    assert!(s.lib_properties.is_none(), "{status:?}");
    let symbol = lib_symbol(&s, "LM2904");
    assert_eq!((symbol.power, symbol.unit_count, symbol.demorgan, symbol.body_style_names.clone()), (PowerKind::Global, 2, false, vec!["Standard".to_owned(), "Alternate".to_owned()]));
    assert_eq!((symbol.unit_display_names.get(&2).map(String::as_str), symbol.fp_filters.first().map(String::as_str), symbol.fp_filters.iter().any(String::is_empty), symbol.duplicate_pin_numbers_are_jumpers, symbol.jumper_pin_groups.len()), (Some("Spare"), Some("SOIC*"), false, true, 1));
    assert!(symbol.excluded_from_sim && symbol.excluded_from_bom && symbol.excluded_from_board && symbol.excluded_from_pos_files);
    s.open_lib_properties();
    s.lib_properties.as_mut().unwrap().name = TextEdit::new("");
    s.lib_properties_ok();
    assert_eq!(s.lib_properties.as_ref().unwrap().status, Some(("Symbol must have a name.".to_owned(), true)));
    s.lib_properties.as_mut().unwrap().name = TextEdit::new("lm2902");
    s.lib_properties_ok();
    assert_eq!(s.lib_properties.as_ref().unwrap().status, Some(("Symbol name 'lm2902' already in use in library 'Amplifier_Operational'.".to_owned(), true)));
}

#[test]
fn the_symbol_properties_dialog_of_a_derived_symbol_keeps_its_parent_units_and_owns_only_the_fields_it_changes() {
    use crate::lib_properties::Tab;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
    s.open_lib_properties();
    let p = s.lib_properties.as_ref().unwrap();
    assert!(p.derived && p.parent.text == "LM2904");
    s.lib_properties_tab(Tab::Units);
    s.lib_properties.as_mut().unwrap().parent = TextEdit::new("");
    s.lib_properties_ok();
    assert_eq!(s.lib_properties.as_ref().unwrap().status, Some(("Derived symbol must have a parent selected".to_owned(), true)));
    s.lib_properties.as_mut().unwrap().parent = TextEdit::new("LM2904");
    s.lib_properties.as_mut().unwrap().keywords = TextEdit::new("single supply");
    s.lib_properties.as_mut().unwrap().fields[4].text = TextEdit::new("Own description");
    s.lib_properties_ok();
    assert!(s.lib_properties.is_none());
    let symbol = s.engine.as_ref().unwrap().design().library_view("Amplifier_Operational").unwrap().symbol("LM358").unwrap().clone();
    assert_eq!(symbol.keywords, "single supply");
    assert_eq!(symbol.field_by_name("Description").map(|field| field.text.text.as_str()), Some("Own description"));
    assert_eq!(symbol.parent_name, "LM2904");
}

#[test]
fn the_symbol_properties_dialog_deletes_and_renames_a_user_field_and_keeps_the_mandatory_fields() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_lib_properties();
    s.lib_properties_add_field();
    let p = s.lib_properties.as_mut().unwrap();
    let last = p.fields.len() - 1;
    p.fields[last].name = TextEdit::new("MPN");
    p.fields[last].text = TextEdit::new("A1");
    s.lib_properties_ok();
    s.open_lib_properties();
    s.lib_properties_delete_field(1);
    assert_eq!(s.lib_properties.as_ref().unwrap().fields.len(), 6, "a mandatory field has no Delete");
    let p = s.lib_properties.as_mut().unwrap();
    p.fields[5].name = TextEdit::new("Maker");
    s.lib_properties_ok();
    let symbol = lib_symbol(&s, "LM2904");
    assert_eq!(symbol.field_by_name("Maker").map(|field| field.text.text.as_str()), Some("A1"), "the rename keeps the text");
    assert!(symbol.field_by_name("MPN").is_none());
    s.open_lib_properties();
    let last = s.lib_properties.as_ref().unwrap().fields.len() - 1;
    s.lib_properties_delete_field(last);
    s.lib_properties_ok();
    assert!(lib_symbol(&s, "LM2904").field_by_name("Maker").is_none(), "Delete removes the field");
}

#[test]
fn the_symbol_properties_dialog_edits_the_simulation_model_of_a_library_symbol() {
    use serde_json::json;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    s.open_lib_properties();
    s.lib_properties_tab(crate::lib_properties::Tab::Fields);
    s.lib_properties_add_field();
    s.lib_properties_edit_sim_model();
    assert!(s.sim_model_dialog.is_none(), "a changed grid asks for OK first");
    assert!(s.lib_properties.as_ref().unwrap().status.as_ref().is_some_and(|(reason, error)| *error && reason.starts_with("Press OK")));
    s.lib_properties_delete_field(s.lib_properties.as_ref().unwrap().fields.len() - 1);
    s.lib_properties_edit_sim_model();
    let dialog = s.sim_model_dialog.as_ref().expect("the editor opens on the symbol of the dialog");
    assert_eq!(dialog.view["source"], "builtin");
    assert_eq!(dialog.view["pins"].as_array().unwrap().len(), 2);
    s.sim_model_edit(json!({ "op": "set_param", "name": "r", "value": "4.7k" }));
    s.sim_model_edit(json!({ "op": "set_stored_in_value", "on": false }));
    s.apply_sim_model_dialog();
    assert!(s.sim_model_dialog.is_none() && s.lib_properties.is_some(), "OK closes the model editor and keeps the properties dialog");
    let names: Vec<String> = s.lib_properties.as_ref().unwrap().fields.iter().map(|draft| draft.name.text.clone()).collect();
    assert!(names.contains(&"Sim.Params".to_owned()) && names.contains(&"Sim.Device".to_owned()), "{names:?}");
    let symbol = s.symbol_view("Device", "R").unwrap();
    assert_eq!(symbol.field_by_name("Sim.Params").map(|field| (field.text.text.as_str(), field.text.visible)), Some(("r=4.7k", false)));
    s.lib_properties_ok();
    assert!(s.symbol_view("Device", "R").unwrap().field_by_name("Sim.Params").is_some(), "OK of the properties keeps the model fields");
}

#[test]
fn the_library_tree_hides_and_shows_and_takes_the_search_focus() {
    use crate::shell::keymap::Action;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    assert!(s.ui.library_tree_open);
    s.run(Action::LibraryTreeHide);
    assert!(!s.ui.library_tree_open);
    s.run(Action::LibraryTreeToggle);
    assert!(s.ui.library_tree_open);
    s.run(Action::LibraryTreeHide);
    s.run(Action::LibraryTreeSearch);
    assert!(s.ui.library_tree_open && s.symbol_editor.focus, "the search shows the tree and asks for the focus of its field");
}

#[test]
fn a_pinned_library_moves_to_the_top_of_the_tree_until_it_is_unpinned() {
    use crate::shell::keymap::Action;
    use crate::shell::palette::{Target, disabled};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let libraries = |s: &State| -> Vec<String> { s.symbol_editor.rows.iter().filter_map(|row| match row { TreeRow::Library { nickname, .. } => Some(nickname.clone()), _ => None }).collect() };
    let before = libraries(&s);
    let last = before.last().cloned().unwrap();
    s.symbol_editor.cursor = s.symbol_editor.rows.iter().rposition(|row| matches!(row, TreeRow::Library { .. })).unwrap();
    assert_eq!(disabled(&s, &Target::Command(Action::LibraryUnpin)), Some("The library is not pinned."));
    s.run(Action::LibraryPin);
    assert_eq!(libraries(&s).first(), Some(&last), "a pinned library is listed first");
    assert_eq!(libraries(&s).len(), before.len());
    s.symbol_editor.cursor = 0;
    assert_eq!(disabled(&s, &Target::Command(Action::LibraryPin)), Some("The library is pinned already."));
    s.run(Action::LibraryUnpin);
    assert_eq!(libraries(&s), before);
}

#[test]
fn the_symbol_checker_entry_opens_the_messages_of_the_query_for_the_open_symbol() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    assert!(s.keymap.binds.iter().any(|b| b.id == "eeschema.InspectionTool.checkSymbol" && b.action == crate::shell::keymap::Action::SymbolChecker), "the Inspect menu entry resolves to an action");
    s.open_library_symbol("Device:R".into(), true);
    s.run(crate::shell::keymap::Action::SymbolChecker);
    let checker = s.symbol_checker.as_ref().expect("the entry opens the checker");
    assert_eq!(checker.plain(), [crate::symbol_checker::NO_ISSUES], "a clean symbol shows KiCad's information");
    s.close_symbol_checker();
    assert!(s.symbol_call("lib_pin.add", serde_json::json!({ "at": [0, 0], "number": "1", "name": "again" })), "the duplicate pin is added");
    s.run(crate::shell::keymap::Action::SymbolChecker);
    let checker = s.symbol_checker.as_ref().expect("the entry opens the checker again");
    let lines = checker.plain();
    assert!(lines.iter().any(|line| line.starts_with("Duplicate pin 1")), "the duplicate pin is named: {lines:?}");
    assert!(lines.iter().all(|line| !line.contains('<')), "the HTML markup is gone");
    let first = checker.lines.iter().find(|line| line.first().is_some_and(|(text, _)| text.starts_with("Duplicate pin 1"))).expect("the line of the duplicate pin");
    assert_eq!(first[0], ("Duplicate pin 1".to_owned(), true), "the words that KiCad marks bold stay bold");
    assert!(first.iter().any(|(_, bold)| !bold), "the rest of the line is plain");
}

#[test]
fn copy_as_text_requests_the_names_of_the_selected_pins_in_the_symbol_editor() {
    use crate::shell::clipboard::Clip;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    assert!(s.keymap.binds.iter().any(|b| b.id == "common.Interactive.copyAsText" && b.action == crate::shell::keymap::Action::CopyAsText), "the Edit menu entry resolves to an action");
    s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
    assert!(s.selection_as_text().is_none(), "nothing selected, nothing to copy");
    let pins: std::collections::HashSet<_> = s.symbol_editor.parts.iter().filter(|part| part.label.starts_with("Pin") && part.label.contains('\u{b7}')).take(2).map(|part| part.id).collect();
    assert_eq!(pins.len(), 2, "the amplifier has named pins");
    s.set_selection(pins);
    s.run(crate::shell::keymap::Action::CopyAsText);
    assert_eq!(s.clipboard, Some(Clip::CopyAsText));
    let text = s.selection_as_text().unwrap_or_else(|| panic!("the selected pins give text: {:?}", s.ui.toasts.iter().map(|t| t.detail.clone()).collect::<Vec<_>>()));
    assert_eq!(text.lines().count(), 2, "one line for each pin: {text:?}");
}

#[test]
fn copy_paste_and_duplicate_in_the_symbol_editor_add_the_items_and_leave_them_selected() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let parts = |s: &crate::shell::State| s.symbol_editor.parts.iter().filter(|part| part.field.is_none()).count();
    let before = parts(&s);
    let pin = s.symbol_editor.parts.iter().find(|part| part.label.starts_with("Pin 1")).map(|part| part.id).expect("the symbol has a pin 1");
    s.set_selection([pin].into_iter().collect());
    let text = s.symbol_items_text().expect("a pin copies");
    assert!(text.contains("(number \"1\""), "{text}");
    s.set_selection(Default::default());
    s.symbol_paste(&text);
    assert_eq!(parts(&s), before + 1, "the pasted pin joins the drawing");
    assert_eq!(s.shown_selection().len(), 1, "the pasted pin is selected");
    s.symbol_duplicate();
    assert_eq!(parts(&s), before + 2);
    assert!(s.symbol_editor.parts.iter().any(|part| part.label.starts_with("Pin 3")), "the duplicate takes the number after the highest");
    s.symbol_paste("plain words");
    assert_eq!(parts(&s), before + 3, "text that is no symbol becomes a graphic text");
    s.run(crate::shell::keymap::Action::Command("common.Interactive.duplicate"));
    assert_eq!(parts(&s), before + 4, "the duplicate action of Ctrl+D duplicates the selected item");
}

#[test]
fn expand_all_opens_every_library_of_the_tree_and_collapse_all_closes_them() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let libraries = s.symbol_editor.rows.iter().filter(|row| matches!(row, TreeRow::Library { .. })).count();
    assert!(libraries > 1);
    let started = std::time::Instant::now();
    s.run(crate::shell::keymap::Action::ExpandAll);
    s.finish_library_load();
    eprintln!("expand all: {} ms", started.elapsed().as_millis());
    let symbols = s.symbol_editor.rows.iter().filter(|row| matches!(row, TreeRow::Symbol { .. })).count();
    assert!(symbols > libraries, "every loaded library lists its symbols: {symbols}");
    assert_eq!(s.symbol_editor.expanded.len() + s.symbol_editor.failed.len(), libraries);
    s.run(crate::shell::keymap::Action::CollapseAll);
    assert_eq!(s.symbol_editor.rows.len(), libraries, "only the library rows stay");
    assert!(s.symbol_editor.expanded.is_empty());
    crate::shell::palette::menu::open_tree_menu(&mut s, [4.0, 4.0], None, None);
    assert_eq!(s.palette.menu.as_ref().map(|menu| menu.rows.len()), Some(2), "the right-click menu of the tree offers both");
    let file = s.symbol_library_file("pic_programmer").expect("the project library has a file");
    crate::shell::palette::menu::open_tree_menu(&mut s, [4.0, 4.0], Some(file.clone()), None);
    assert_eq!(s.palette.menu.as_ref().map(|menu| menu.rows.len()), Some(2), "without the advanced keys the library row adds nothing");
    s.ui.advanced = kelvin_engine::project::advanced_config::AdvancedConfig::parse("EnableLibWithText=1
EnableLibDir=1");
    crate::shell::palette::menu::open_tree_menu(&mut s, [4.0, 4.0], Some(file), None);
    let labels: Vec<String> = s.palette.menu.as_ref().unwrap().rows.iter().filter_map(|row| match row { crate::shell::palette::menu::Row::Item { label, .. } => Some(label.clone()), _ => None }).collect();
    assert_eq!(labels, ["Edit in a Text Editor...", "Open in file explorer...", "Expand All", "Collapse All"]);
}

#[test]
fn save_all_writes_every_changed_library_and_says_so_when_none_changed() {
    let Some(source) = std::path::Path::new(PIC).parent() else { return crate::test_skip::skipped() };
    if !source.is_dir() {
        return crate::test_skip::skipped();
    }
    let directory = std::env::temp_dir().join(format!("kelvin-save-all-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.show_symbol_editor();
    s.run(crate::shell::keymap::Action::SaveAll);
    assert_eq!(s.ui.toasts.last().map(|toast| toast.title.as_str()), Some("Nothing to save"));
    s.apply_symbol_call("lib_symbol.create", serde_json::json!({ "library": "pic_programmer", "name": "SAVE_ALL_PROBE" })).unwrap();
    s.run(crate::shell::keymap::Action::SaveAll);
    assert_eq!(s.ui.toasts.last().map(|toast| toast.title.as_str()), Some("Saved"));
    let written = std::fs::read_to_string(directory.join("pic_programmer.kicad_sym")).unwrap();
    assert!(written.contains("SAVE_ALL_PROBE"), "the library file holds the new symbol");
    s.run(crate::shell::keymap::Action::SaveAll);
    assert_eq!(s.ui.toasts.last().map(|toast| toast.title.as_str()), Some("Nothing to save"), "a second run finds nothing left");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_shape_properties_dialog_sets_the_line_the_fill_and_private_of_a_selected_shape_and_one_undo_takes_them_back() {
    use crate::shell::keymap::Action;
    use crate::shell::palette::form;
    use kelvin_engine::sch::common::FillType;
    use kelvin_engine::sch::lib_symbol::LibItem;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let shape = |s: &State| {
        let library = s.engine.as_ref().unwrap().design().library_view("Device").unwrap();
        library.symbol("R").unwrap().items.iter().find_map(|item| match item { LibItem::Shape(shape) => Some(shape.clone()), _ => None }).unwrap()
    };
    let before = shape(&s);
    s.set_selection([before.uuid].into_iter().collect());
    s.run(Action::Properties);
    let open = s.palette.form.as_mut().expect("the dialog opens on the selected shape");
    assert_eq!(open.dialog.map(|d| d.title), Some("Shape Properties"));
    open.fill_length("stroke_width", 300_000);
    open.choose("line_style", "dash");
    open.choose("fill", "background");
    open.toggle("private", true);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "{:?}", s.ui.toasts.iter().map(|t| t.detail.clone()).collect::<Vec<_>>());
    let after = shape(&s);
    assert_eq!((after.stroke.width, after.fill.kind, after.private), (3000, FillType::Background, true));
    assert_ne!(after.stroke.style, before.stroke.style);
    assert_eq!((after.start, after.end), (before.start, before.end), "the geometry stays");
    s.history_apply(false).unwrap();
    let back = shape(&s);
    assert_eq!((back.stroke.width, back.fill.kind, back.private), (before.stroke.width, before.fill.kind, before.private));
}

#[test]
fn a_file_chosen_for_new_library_creates_it_and_one_chosen_for_add_library_fills_the_form() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let dir = s.engine.as_ref().unwrap().design().dir.clone();
    let tables = |s: &State| s.symbol_editor.rows.iter().filter(|row| matches!(row, TreeRow::Library { nickname, .. } if nickname == "ChosenNew")).count();
    assert_eq!(tables(&s), 0);
    s.new_symbol_library_in(&dir.join("ChosenNew"), "project");
    assert!(s.engine.as_ref().unwrap().design().library("ChosenNew").is_some(), "a name without extension becomes a .kicad_sym library");
    s.engine.as_mut().unwrap().undo().unwrap();
    s.library_file_chosen(false, dir.join("some.kicad_sym"), &mut rune::Tx::default());
    let form = s.palette.form.as_ref().expect("the add form opens");
    assert_eq!(form.name, "symbol_library.add");
    assert_eq!(form.call().args["path"].as_str().map(|p| p.ends_with("some.kicad_sym")), Some(true));
}

#[test]
fn a_dropped_library_file_opens_the_add_library_form_with_its_path() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let file = std::path::Path::new("C:/kelvin-build/tmp-schematic/dropped.kicad_sym");
    s.dropped_file(file);
    let form = s.palette.form.as_ref().expect("the add form opens");
    assert_eq!(form.name, "symbol_library.add");
    assert_eq!(form.call().args["path"].as_str(), Some("C:/kelvin-build/tmp-schematic/dropped.kicad_sym"));
}

#[test]
fn a_new_symbol_library_asks_for_the_table_when_the_user_table_exists() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let dir = s.engine.as_ref().unwrap().design().dir.clone();
    let has_global = s.engine.as_ref().unwrap().design().library_manager.global_table_file(kelvin_engine::library::LibraryKind::Symbol).is_some();
    s.library_file_chosen(true, dir.join("AskedNew"), &mut rune::Tx::default());
    assert_eq!(s.confirm.is_open(), has_global, "the question opens exactly when a user table exists");
    let created = s.engine.as_ref().unwrap().design().library("AskedNew").is_some();
    assert_eq!(created, !has_global, "without a user table the library goes into the project table at once");
}

#[test]
fn update_symbol_fields_takes_the_parents_text_back_into_a_derived_symbol_and_a_symbol_without_parent_is_refused() {
    use crate::shell::keymap::Action;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.run(Action::SymbolUpdateFields);
    assert!(s.palette.form.is_none(), "a symbol without a parent has nothing to update from");
    s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
    s.open_lib_properties();
    s.lib_properties.as_mut().unwrap().fields[4].text = TextEdit::new("Own description");
    s.lib_properties_ok();
    let description = |s: &State, name: &str| lib_symbol(s, name).field_by_name("Description").map(|field| field.text.text.clone());
    assert_eq!(description(&s, "LM358").as_deref(), Some("Own description"));
    s.run(Action::SymbolUpdateFields);
    assert!(s.palette.form.is_some(), "a derived symbol opens the dialog");
    crate::shell::palette::form::apply(&mut s);
    assert_eq!(description(&s, "LM358"), description(&s, "LM2904"), "the description is the parent's again");
}

#[test]
fn import_symbol_lists_the_symbols_of_a_file_with_marks_and_imports_the_marked_ones_into_the_library() {
    use crate::shell::confirm;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let file = std::path::absolute("D:/kelvin/ref/kicad/qa/data/eeschema/spice_netlists/tlines/Transmission_Line.kicad_sym").unwrap();
    if !file.is_file() {
        return crate::test_skip::skipped();
    }
    let before = s.engine.as_ref().unwrap().design().library_view("Amplifier_Operational").unwrap().symbols.len();
    s.choose_symbols_to_import("Amplifier_Operational".into(), file);
    assert!(s.confirm.is_open(), "the list of the file's symbols opens");
    confirm::mark_rows(&mut s, None, true);
    confirm::answer(&mut s, confirm::Reply::Ok);
    let after = s.engine.as_ref().unwrap().design().library_view("Amplifier_Operational").unwrap().symbols.len();
    assert!(after > before, "the marked symbols are in the library: {before} then {after}");
    assert!(s.engine.as_ref().unwrap().can_undo());
}

#[test]
fn an_import_conflict_is_decided_on_each_symbol_row() {
    use crate::shell::confirm;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let file = std::path::absolute("D:/kelvin/ref/kicad/qa/data/eeschema/spice_netlists/tlines/Transmission_Line.kicad_sym").unwrap();
    if !file.is_file() {
        return crate::test_skip::skipped();
    }
    s.choose_symbols_to_import("Amplifier_Operational".into(), file.clone());
    confirm::mark_rows(&mut s, None, true);
    confirm::answer(&mut s, confirm::Reply::Ok);
    s.choose_symbols_to_import("Amplifier_Operational".into(), file);
    confirm::mark_rows(&mut s, None, true);
    confirm::answer(&mut s, confirm::Reply::Ok);
    assert!(s.confirm.is_open(), "the symbols that exist already open the conflict list");
    confirm::mark_rows(&mut s, Some(0), false);
    confirm::answer(&mut s, confirm::Reply::Ok);
    let toast = s.ui.toasts.last().expect("the import says what it did");
    assert_eq!(toast.detail, "Skipped 1 symbol(s).", "the one conflict row was left unmarked");
}

#[test]
fn repeat_last_item_in_the_symbol_editor_copies_the_last_pin_by_the_pitch_and_the_label_increment_of_the_settings() {
    use crate::shell::keymap::Action;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    s.run(Action::RepeatItem);
    assert!(s.symbol_editor.last_pin.is_none() && !s.engine.as_ref().unwrap().can_undo(), "no pin was placed: nothing repeats");
    let pins = |s: &State| {
        let items = s.engine.as_ref().unwrap().query("lib_symbol.items", &serde_json::json!({ "library": "Device", "symbol": "R" })).unwrap();
        items["items"].as_array().unwrap().iter().filter(|item| item["kind"] == "pin").cloned().collect::<Vec<_>>()
    };
    let first = pins(&s)[0].clone();
    s.symbol_editor.last_pin = kelvin_engine::kiid::Kiid::parse(first["id"].as_str().unwrap());
    s.ui.symbol_editor.repeat_pin_step = 200;
    s.ui.symbol_editor.repeat_label_delta = 2;
    s.run(Action::RepeatItem);
    let all = pins(&s);
    assert_eq!(all.len(), 3);
    let copy = all.iter().find(|pin| pin["id"] != first["id"] && pin["number"] != "2").expect("the copy is there");
    assert_eq!(copy["number"], serde_json::json!("3"), "the number goes up by the label increment");
    let (a, b) = (first["at"].as_array().unwrap(), copy["at"].as_array().unwrap());
    let moved = (b[0].as_i64().unwrap() - a[0].as_i64().unwrap()).abs() + (b[1].as_i64().unwrap() - a[1].as_i64().unwrap()).abs();
    assert_eq!(moved, 200 * 25_400, "the pin moves by the pitch of the settings");
    assert_eq!(s.symbol_editor.last_pin, kelvin_engine::kiid::Kiid::parse(copy["id"].as_str().unwrap()), "the copy is the next source");
}

#[test]
fn new_symbol_opens_kicads_dialog_for_the_library_of_the_tree_and_ok_creates_and_opens_the_symbol() {
    use crate::shell::keymap::Action;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
    s.run(Action::SymbolNewSymbol);
    let form = s.palette.form.as_mut().expect("the dialog opens");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("New Symbol"));
    assert!(form.fill("name", "MY NEW OPAMP"));
    assert!(form.fill("reference", "IC"));
    crate::shell::palette::form::check(&mut s);
    crate::shell::palette::form::apply(&mut s);
    assert!(s.palette.form.is_none());
    assert_eq!(s.symbol_editor.open.as_deref(), Some("Amplifier_Operational:MY_NEW_OPAMP"), "the new symbol is open");
    assert_eq!(lib_symbol(&s, "MY_NEW_OPAMP").field_by_name("Reference").map(|field| field.text.text.as_str()), Some("IC"));
}

#[test]
fn the_pin_properties_dialog_edits_the_selected_pin_and_one_undo_takes_it_back() {
    use crate::shell::keymap::Action;
    use crate::shell::palette::form;
    use kelvin_engine::sch::lib_symbol::{LibItem, Pin, PinShape};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let pin = |s: &State, number: &str| -> Pin {
        s.symbol_view("Device", "R").unwrap().items.iter().find_map(|item| match item { LibItem::Pin(pin) if pin.number == number => Some(pin.clone()), _ => None }).unwrap()
    };
    let before = pin(&s, "1");
    s.set_selection([before.uuid].into_iter().collect());
    s.run(Action::Properties);
    let open = s.palette.form.as_mut().expect("the dialog opens on the selected pin");
    assert_eq!(open.dialog.map(|d| d.title), Some("Pin Properties"));
    assert!(open.fill("name", "IN"));
    assert!(open.fill("number", "9"));
    open.choose("shape", "inverted");
    open.fill_length("length", 5_080_000);
    open.toggle("visible", false);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "{:?}", s.ui.toasts.iter().map(|t| t.detail.clone()).collect::<Vec<_>>());
    let after = pin(&s, "9");
    assert_eq!((after.name.as_str(), after.shape, after.visible), ("IN", PinShape::Inverted, false));
    assert_eq!(after.length, 50_800);
    s.history_apply(false).unwrap();
    let back = pin(&s, "1");
    assert_eq!((back.name, back.shape, back.visible, back.length), (before.name, before.shape, before.visible, before.length));
}

#[test]
fn edit_with_symbol_editor_runs_on_ctrl_e_and_opens_the_selected_symbol_in_the_symbol_editor() {
    use crate::shell::keymap::Action;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    assert_eq!(s.keymap.caps(Action::EditWithSymbolEditor), if cfg!(target_os = "macos") { ["⌘", "E"] } else { ["Ctrl", "E"] });
    let symbol = s
        .engine
        .as_ref()
        .unwrap()
        .design()
        .schematic
        .as_ref()
        .unwrap()
        .screens
        .iter()
        .flat_map(|loaded| &loaded.screen.items)
        .find_map(|item| match item {
            kelvin_engine::sch::screen::SchItem::Symbol(symbol) if symbol.lib_id.is_valid() && !symbol.lib_id.lib_nickname.is_empty() => Some((symbol.uuid, symbol.lib_id.format())),
            _ => None,
        })
        .unwrap();
    s.run(Action::EditWithSymbolEditor);
    assert_eq!(s.ui.view, View::Schematic, "nothing is selected");
    s.selected.insert(symbol.0);
    s.run(Action::EditWithSymbolEditor);
    assert_eq!(s.ui.view, View::Symbol);
    assert_eq!(s.symbol_editor.schematic_symbol, Some(symbol.0), "Edit with Symbol Editor opens the schematic copy of the symbol");
    assert!(s.symbol_editor.open.as_deref().is_some_and(|open| open.starts_with("Schematic Copy:")));
    s.run(Action::EditLibSymbol);
    assert_eq!(s.symbol_editor.schematic_symbol, None, "Edit Library Symbol in the symbol editor opens the library symbol of the schematic copy");
    assert_eq!(s.symbol_editor.open.as_deref(), Some(symbol.1.as_str()));
}

#[test]
fn edit_symbol_opens_the_schematic_copy_and_save_writes_the_edit_back_into_the_schematic_symbol() {
    use crate::shell::keymap::Action;
    use kelvin_engine::sch::screen::SchItem;
    use serde_json::json;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    let (id, value) = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        schematic
            .screens
            .iter()
            .flat_map(|loaded| &loaded.screen.items)
            .find_map(|item| match item {
                SchItem::Symbol(symbol) if symbol.lib_id.is_valid() && !symbol.lib_id.lib_nickname.is_empty() => Some((symbol.uuid, symbol.fields.iter().find(|field| field.id == kelvin_engine::sch::field::FieldId::Value).unwrap().text.text.clone())),
                _ => None,
            })
            .unwrap()
    };
    let shown_value = |s: &State| {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        schematic
            .screens
            .iter()
            .flat_map(|loaded| &loaded.screen.items)
            .find_map(|item| match item {
                SchItem::Symbol(symbol) if symbol.uuid == id => symbol.fields.iter().find(|field| field.id == kelvin_engine::sch::field::FieldId::Value).map(|field| field.text.text.clone()),
                _ => None,
            })
            .unwrap()
    };
    s.selected.insert(id);
    s.run(Action::EditWithSymbolEditor);
    assert_eq!(s.symbol_editor.schematic_symbol, Some(id));
    assert!(s.symbol_editor.drawn, "the schematic copy is drawn");
    assert!(s.symbol_call("lib_field.set", json!({ "field": "Value", "text": "EDITED" })));
    assert!(s.symbol_editor.edited, "the copy is edited");
    assert_eq!(shown_value(&s), value, "the schematic keeps its symbol until the save");
    s.save_open_symbol();
    assert_eq!(shown_value(&s), "EDITED");
    assert!(!s.symbol_editor.edited, "the save clears the edited mark");
    assert_eq!(s.symbol_editor.schematic_symbol, Some(id), "the editor keeps the schematic copy open");
}

#[test]
fn save_all_leaves_the_schematic_copy_alone_because_only_save_to_schematic_writes_it() {
    use crate::shell::keymap::Action;
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    let id = s
        .engine
        .as_ref()
        .unwrap()
        .design()
        .schematic
        .as_ref()
        .unwrap()
        .screens
        .iter()
        .flat_map(|loaded| &loaded.screen.items)
        .find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.lib_id.is_valid() && !symbol.lib_id.lib_nickname.is_empty() => Some(symbol.uuid),
            _ => None,
        })
        .unwrap();
    s.selected.insert(id);
    s.run(Action::EditWithSymbolEditor);
    assert!(s.symbol_call("lib_field.set", serde_json::json!({ "field": "Value", "text": "EDITED" })));
    s.run(Action::SaveAll);
    assert_eq!(s.ui.toasts.last().map(|toast| toast.title.as_str()), Some("Nothing to save"));
    assert!(s.symbol_editor.edited, "Save All does not take the edited mark off the schematic copy");
}

#[test]
fn a_changed_schematic_copy_is_titled_from_schematic_and_closing_the_editor_asks_to_save_it_first() {
    use crate::shell::confirm::{self, Reply};
    use crate::shell::keymap::Action;
    use kelvin_engine::sch::field::FieldId;
    use kelvin_engine::sch::screen::SchItem;
    use serde_json::json;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    let id = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        schematic
            .screens
            .iter()
            .flat_map(|loaded| &loaded.screen.items)
            .find_map(|item| match item {
                SchItem::Symbol(symbol) if symbol.lib_id.is_valid() && !symbol.lib_id.lib_nickname.is_empty() => Some(symbol.uuid),
                _ => None,
            })
            .unwrap()
    };
    let value = |s: &State| {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        schematic.screens.iter().flat_map(|loaded| &loaded.screen.items).find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => symbol.fields.iter().find(|field| field.id == FieldId::Value).map(|field| field.text.text.clone()),
            _ => None,
        })
    };
    let before = value(&s);
    s.manager.shown = false;
    s.selected.insert(id);
    s.run(Action::EditWithSymbolEditor);
    assert!(s.schematic_copy_reference().is_some_and(|reference| !reference.is_empty()), "the copy has a reference");
    s.run(Action::QuitEditor);
    assert!(s.manager.shown && !s.confirm.is_open(), "an unchanged copy closes at once");
    s.manager.shown = false;
    assert!(s.symbol_call("lib_field.set", json!({ "field": "Value", "text": "EDITED" })));
    assert!(s.symbol_editor.edited);
    s.run(Action::QuitEditor);
    assert!(s.confirm.is_open() && !s.manager.shown, "a changed copy asks first");
    confirm::answer(&mut s, Reply::Cancel);
    assert!(!s.manager.shown && s.symbol_editor.edited, "cancel keeps the editor and the change");
    s.run(Action::QuitEditor);
    confirm::answer(&mut s, Reply::No);
    assert!(s.manager.shown && !s.symbol_editor.edited, "discard closes and drops the change");
    assert_eq!(value(&s), before, "the schematic keeps its symbol");
    s.manager.shown = false;
    assert!(s.symbol_call("lib_field.set", json!({ "field": "Value", "text": "SAVED" })));
    s.run(Action::QuitEditor);
    confirm::answer(&mut s, Reply::Yes);
    assert_eq!(value(&s).as_deref(), Some("SAVED"), "the schematic takes the change");
    assert!(s.confirm.is_open() && !s.manager.shown, "the schematic is changed now, so the close asks about the project next");
    confirm::answer(&mut s, Reply::No);
    assert!(s.manager.shown);
}

#[test]
fn import_symbol_with_no_library_selected_asks_for_a_library_and_goes_on_with_the_choice() {
    use crate::shell::confirm;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.symbol_editor.rows.clear();
    s.symbol_editor.open = None;
    assert!(s.symbol_library_target().is_none());
    s.symbol_editor.import_requested = true;
    assert!(s.take_symbol_import(&mut rune::Tx::default()));
    assert!(s.confirm.is_open(), "the list of libraries opens");
    confirm::answer(&mut s, confirm::Reply::Ok);
    assert!(s.symbol_editor.import_requested, "the choice goes on to the file dialog");
    assert!(s.symbol_editor.import_library.is_some(), "the chosen library is the target of the import");
}
