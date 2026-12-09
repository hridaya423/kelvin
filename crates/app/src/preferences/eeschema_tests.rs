use rune::TextEdit;
use serde_json::Value;

use super::pages::{File, PAGES, Row};
use crate::shell::State;

fn page() -> usize {
    PAGES.iter().position(|page| page.group == "Schematic Editor" && page.title == "Editing Options").expect("the page exists")
}

fn label_of(row: &Row) -> Option<&'static str> {
    match row {
        Row::Check(label, _) | Row::Inverted(label, _) | Row::Flag(label, _, _) | Row::Pick(label, _, _) | Row::Text(label, _) | Row::Swatch(label, _, _) => Some(label),
        Row::Number { label, .. } => Some(label),
        _ => None,
    }
}

fn opened() -> State {
    let mut s = State::blank();
    s.open_preferences();
    s.preferences_page(page());
    s
}

fn row(label: &str) -> usize {
    PAGES[page()].rows.iter().position(|row| label_of(row) == Some(label)).unwrap_or_else(|| panic!("the page has no row {label}"))
}

fn stored(s: &State, path: &str) -> i64 {
    s.preferences.as_ref().unwrap().number_of(File::Eeschema, path)
}

fn flips(s: &mut State, label: &str, path: &str, stored_when_box_on: bool) {
    let index = row(label);
    let (Row::Check(..) | Row::Inverted(..)) = &PAGES[page()].rows[index] else { panic!("{label} is a check box") };
    let box_before = s.preferences.as_ref().unwrap().flag(&PAGES[page()].rows[index], File::Eeschema);
    s.preferences_toggle(page(), index);
    let box_after = s.preferences.as_ref().unwrap().flag(&PAGES[page()].rows[index], File::Eeschema);
    assert_ne!(box_before, box_after, "{label}: the box flips");
    assert_eq!(stored(s, path) != 0, if stored_when_box_on { box_after } else { !box_after }, "{label}: the stored value follows the box");
}

fn typed(s: &mut State, label: &str, text: &str) {
    let index = row(label);
    s.preferences.as_mut().unwrap().edits[page()][index] = TextEdit::new(text);
    s.preferences_edited(page(), index);
}

#[test]
fn the_grid_list_adds_edits_moves_and_removes_grids_and_keeps_the_choices_on_their_grids() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "PCB Editor" && page.title == "Grids").expect("the page exists");
    s.preferences_page(page);
    let list = |s: &State| s.preferences.as_ref().unwrap().grid_names(File::Pcbnew);
    let number = |s: &State, path: &str| s.preferences.as_ref().unwrap().number_of(File::Pcbnew, path);
    let first = list(&s);
    let fast = number(&s, "window.grid.fast_grid_1") as usize;
    let chosen = first[fast].clone();
    s.grid_list_add();
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("5000"));
    s.grid_form_ok();
    assert_eq!(s.preferences.as_ref().unwrap().grid_form.as_ref().unwrap().error.as_deref(), Some("Grid size X out of range."));
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("0.75"));
    crate::preferences::grid_list::name_of(&mut s).clone_from(&TextEdit::new("Test"));
    s.grid_form_ok();
    let added = list(&s);
    assert_eq!(added.len(), first.len() + 1);
    assert_eq!(added[number(&s, "window.grid.last_size_idx") as usize], "Test: 0.7500 mm (29.53 mils)", "the new grid goes in at the current grid and becomes it");
    assert_eq!(added[number(&s, "window.grid.fast_grid_1") as usize], chosen, "Grid 1 stays on its grid");
    s.grid_list_add();
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("0.75"));
    crate::preferences::grid_list::name_of(&mut s).clone_from(&TextEdit::new("Test"));
    s.grid_form_ok();
    assert_eq!(s.preferences.as_ref().unwrap().grid_form.as_ref().unwrap().error.as_deref(), Some("Grid size '0.7500 mm' already exists."));
    s.grid_form_cancel();
    let at = added.iter().position(|name| name == "Test: 0.7500 mm (29.53 mils)").unwrap();
    s.grid_list_select(at);
    s.grid_list_edit();
    s.grid_form_linked();
    crate::preferences::grid_list::y_of(&mut s).clone_from(&TextEdit::new("1.5"));
    s.grid_form_ok();
    assert_eq!(list(&s)[at], "Test: 0.7500 mm x 1.5000 mm (29.53 mils x 59.06 mils)");
    s.grid_list_move(false);
    assert_eq!(list(&s)[at + 1], "Test: 0.7500 mm x 1.5000 mm (29.53 mils x 59.06 mils)");
    s.grid_list_move(true);
    s.grid_list_move(false);
    assert_eq!(list(&s)[number(&s, "window.grid.fast_grid_1") as usize], chosen);
    s.grid_list_remove();
    assert_eq!(list(&s), first, "removing the new grid gives the first list back");
    assert_eq!(list(&s)[number(&s, "window.grid.fast_grid_1") as usize], chosen);
    assert_eq!(number(&s, "window.grid.last_size_idx"), 0, "a choice on a removed grid falls back to the first grid");
}

#[test]
fn the_grid_form_takes_and_shows_the_unit_of_the_editor() {
    use crate::shell::model::Units;
    let mut s = State::blank();
    s.doc.cursor.units = Units::Mil;
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "PCB Editor" && page.title == "Grids").expect("the page exists");
    s.preferences_page(page);
    s.grid_list_add();
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("50"));
    s.grid_form_ok();
    let at = s.preferences.as_ref().unwrap().number_of(File::Pcbnew, "window.grid.last_size_idx") as usize;
    assert_eq!(s.preferences.as_ref().unwrap().grid_names(File::Pcbnew)[at], "50.00 mils (1.2700 mm)", "50 mils is the grid of 1.27 mm, listed in the unit of the editor with the other unit in brackets");
    s.preferences.as_mut().unwrap().grid_units = vec![(File::Pcbnew, Units::Mm)];
    assert_eq!(s.preferences.as_ref().unwrap().grid_names(File::Pcbnew)[at], "1.2700 mm (50.00 mils)", "the list follows the unit of the editor");
    s.preferences.as_mut().unwrap().grid_units = vec![(File::Pcbnew, Units::Mil)];
    s.grid_list_select(at);
    s.grid_list_edit();
    assert_eq!(crate::preferences::grid_list::x_of(&mut s).text, "50", "the form shows the grid in mils");
}

#[test]
fn the_symbol_editor_colors_page_writes_the_use_schematic_colors_switch_and_the_theme_to_the_symbol_editor_file() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "Colors" && page.title == "Symbol Editor").expect("the Colors group has a Symbol Editor page");
    s.preferences_page(page);
    assert_eq!(s.preferences.as_ref().unwrap().symbol_editor.doc.get_json("use_eeschema_color_settings").and_then(|value| value.as_bool()), Some(true), "the schematic theme is the default");
    s.preferences_toggle(page, 0);
    s.preferences_name(page, 1, "_builtin_classic");
    let doc = &s.preferences.as_ref().unwrap().symbol_editor.doc;
    assert_eq!(doc.get_json("use_eeschema_color_settings").and_then(|value| value.as_bool()), Some(false));
    assert_eq!(doc.get_json("appearance.color_theme").and_then(|value| value.as_str().map(str::to_owned)).as_deref(), Some("_builtin_classic"));
    let directory = std::env::temp_dir().join(format!("kelvin-sym-colors-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    assert!(s.preferences.as_mut().unwrap().symbol_editor.save_to_file(Some(&directory), true));
    let written = std::fs::read_to_string(directory.join("symbol_editor.json")).unwrap();
    assert!(written.contains("\"use_eeschema_color_settings\": false") && written.contains("\"color_theme\": \"_builtin_classic\""), "{written}");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_drawing_sheet_editor_grids_page_lists_adds_and_saves_grids_of_its_own_file_and_has_the_rows_of_kicad() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "Drawing Sheet Editor" && page.title == "Grids").expect("the page exists");
    s.preferences_page(page);
    let labels: Vec<_> = PAGES[page].rows.iter().filter_map(Row::label).collect();
    assert_eq!(labels, ["Current grid", "Grid 1 (Alt+1)", "Grid 2 (Alt+2)", "Override the grid of text", "Text", "Override the grid of graphics", "Graphics"], "no wire, connected-item or via override: the frame is not a schematic or a board");
    let list = |s: &State| s.preferences.as_ref().unwrap().grid_names(File::DrawingSheetEditor);
    let first = list(&s);
    assert!(!first.is_empty(), "the list has the grids of the file");
    let footprint_grids = s.ui.footprint_editor.base.window.inner.grid.grids.len();
    s.grid_list_add();
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("3"));
    crate::preferences::grid_list::name_of(&mut s).clone_from(&TextEdit::new("Sheet"));
    s.grid_form_ok();
    assert_eq!(list(&s).len(), first.len() + 1);
    s.preferences_ok();
    let saved: Vec<_> = s.ui.pl_editor.base.window.inner.grid.grids.iter().map(|grid| (grid.name.as_str(), grid.x.as_str())).collect();
    assert!(saved.contains(&("Sheet", "3")), "{saved:?}");
    assert_eq!(s.ui.footprint_editor.base.window.inner.grid.grids.len(), footprint_grids, "the other editors keep their list");
}

#[test]
fn the_editing_options_of_the_schematic_editor_reach_the_written_eeschema_file() {
    let mut s = opened();
    s.preferences_pick(page(), row("Line drawing mode"), 2);
    s.preferences_pick(page(), row("Arc editing mode"), 1);
    s.preferences_pick(page(), row("Power Symbols"), 2);
    flips(&mut s, "Mouse drag performs Drag (G) operation", "input.drag_is_move", false);
    flips(&mut s, "Automatically start wires on unconnected pins", "drawing.auto_start_wires", true);
    flips(&mut s, "Allow unconstrained pin swaps", "input.allow_unconstrained_pin_swaps", true);
    typed(&mut s, "Horizontal pitch", "150");
    typed(&mut s, "Label increment", "3");
    let directory = std::env::temp_dir().join(format!("kelvin-editing-options-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    assert!(s.preferences.as_mut().unwrap().eeschema.save_to_file(Some(&directory), true));
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(directory.join("eeschema.json")).unwrap()).unwrap();
    assert_eq!(written["drawing"]["line_mode"], 2);
    assert_eq!(written["editing"]["arc_edit_mode"], 1);
    assert_eq!(written["drawing"]["new_power_symbols"], 2);
    assert_eq!(written["input"]["drag_is_move"], true);
    assert_eq!(written["drawing"]["auto_start_wires"], false, "the box starts on, so the flip turns it off");
    assert_eq!(written["input"]["allow_unconstrained_pin_swaps"], true);
    assert_eq!(written["drawing"]["default_repeat_offset_x"], 150);
    assert_eq!(written["drawing"]["repeat_label_increment"], 3);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_field_name_templates_page_edits_the_global_list_asks_about_white_space_and_stores_it_in_the_settings() {
    use crate::shell::confirm::{self, Reply};
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.title == "Field Name Templates" && page.group == "Schematic Editor").expect("the page exists");
    s.preferences_page(page);
    assert!(s.preferences.as_ref().unwrap().field_names.rows.is_empty());
    s.preferences_field_name_add();
    s.preferences.as_mut().unwrap().field_names.rows[0].name = TextEdit::new("Manufacturer ");
    s.preferences_field_name_edited(0);
    s.preferences_field_name_flag(0, false);
    s.preferences_field_name_add();
    assert_eq!(s.preferences.as_ref().unwrap().field_names.rows[1].name.text, "Untitled Field", "a new row has KiCad's name and is not visible");
    s.preferences.as_mut().unwrap().field_names.rows[1].name = TextEdit::new("MPN");
    s.preferences_field_name_edited(1);
    s.preferences_field_name_flag(1, true);
    s.preferences_field_name_move(true);
    let stored = s.preferences.as_ref().unwrap().json(File::Eeschema, "drawing.field_names").and_then(Value::as_str).unwrap().to_owned();
    assert_eq!(stored, "(templatefields(field (name \"MPN\") url)(field (name \"Manufacturer \") visible))");
    let directory = std::env::temp_dir().join(format!("kelvin-field-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    assert!(s.preferences.as_mut().unwrap().eeschema.save_to_file(Some(&directory), true));
    let written: Value = serde_json::from_str(&std::fs::read_to_string(directory.join("eeschema.json")).unwrap()).unwrap();
    assert_eq!(written["drawing"]["field_names"].as_str(), Some(stored.as_str()), "eeschema.json holds the templates in KiCad's text form");
    let _ = std::fs::remove_dir_all(&directory);
    s.preferences_ok();
    let asked = confirm::shown_texts(&s).expect("KiCad warns about white space at the end of a name");
    assert_eq!(asked.message, "The field name 'Manufacturer ' contains trailing and/or leading white space.");
    assert_eq!(asked.buttons, ["Remove White Space".to_owned(), "Keep White Space".to_owned()]);
    confirm::answer(&mut s, Reply::Ok);
    assert!(s.preferences.is_none());
    assert_eq!(s.ui.eeschema.drawing_field_names, "(templatefields(field (name \"MPN\") url)(field (name \"Manufacturer\") visible))");
}
