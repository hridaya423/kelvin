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
    let Some(mut s) = editor() else { return };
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
    let Some(mut s) = editor() else { return };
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
    let synced = s.synced_pins_on();
    s.run(crate::shell::keymap::Action::SymbolSyncedPins);
    assert_eq!(s.synced_pins_on(), !synced);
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
    let Some(mut s) = editor() else { return };
    s.symbol_editor.filter = TextEdit::new("lm358");
    s.symbol_rows();
    assert!(matches!(s.symbol_editor.rows.first(), Some(TreeRow::Library { nickname, matches: Some(_) }) if nickname == "Amplifier_Operational"));
    s.open_library_symbol("Amplifier_Operational:NoSuchSymbol".into(), false);
    assert_eq!(s.symbol_editor.open, None);
    assert_eq!(s.symbol_editor.problem.as_ref().map(|(title, _)| title.as_str()), Some("Amplifier_Operational:NoSuchSymbol did not open"));
}

#[test]
fn the_best_match_waits_under_the_cursor_and_enter_opens_it_and_leaves_for_the_view_it_came_from() {
    let Some(mut s) = editor() else { return };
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
    let Some(mut s) = editor() else { return };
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
    let Some(mut s) = editor() else { return };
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
fn the_pins_of_the_shown_unit_are_listed_in_number_order() {
    let Some(mut s) = editor() else { return };
    s.open_library_symbol("Amplifier_Operational:LM358".into(), false);
    let numbers: Vec<&str> = s.symbol_editor.pin_rows.iter().map(|pin| pin.number.as_str()).collect();
    assert_eq!(numbers, ["1", "2", "3"]);
    s.step_symbol_unit(1);
    let numbers: Vec<&str> = s.symbol_editor.pin_rows.iter().map(|pin| pin.number.as_str()).collect();
    assert_eq!(numbers, ["5", "6", "7"]);
}

#[test]
fn the_next_and_previous_symbol_walk_the_listed_symbols_and_stop_at_the_ends() {
    let Some(mut s) = editor() else { return };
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
    let Some(mut s) = editor() else { return };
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
    let Some(mut s) = editor() else { return };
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
    let Some(mut s) = editor() else { return };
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
    let Some(mut s) = editor() else { return };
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
fn the_text_box_tool_opens_its_form_between_two_corners_and_the_anchor_tool_moves_the_anchor() {
    use super::super::tools::{self, SymbolDrawKind};
    let Some(mut s) = editor() else { return };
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
