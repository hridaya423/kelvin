use rune::TextEdit;
use serde_json::Value;

use super::pages::{File, PAGES, Row};
use crate::shell::State;

fn page_of(group: &str, title: &str) -> usize {
    PAGES.iter().position(|page| page.group == group && page.title == title).unwrap_or_else(|| panic!("no page {group} > {title}"))
}

fn opened(group: &str, title: &str) -> (State, usize) {
    let mut s = State::blank();
    s.open_preferences();
    let page = page_of(group, title);
    s.preferences_page(page);
    (s, page)
}

fn row_of(page: usize, label: &str) -> usize {
    PAGES[page].rows.iter().position(|row| row.label() == Some(label)).unwrap_or_else(|| panic!("the page has no row {label}"))
}

fn written(s: &mut State, file: File, name: &str) -> Value {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("kelvin-dialogs-extra-{name}-{}-{}", std::process::id(), COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let p = s.preferences.as_mut().unwrap();
    match file {
        File::DrawingSheetEditor => p.pl_editor.save_to_file(Some(&dir), true),
        File::FootprintEditor => p.footprint_editor.save_to_file(Some(&dir), true),
        _ => panic!("no file of this test"),
    };
    let text = std::fs::read_to_string(dir.join(format!("{name}.json"))).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    serde_json::from_str(&text).unwrap()
}

fn type_in(s: &mut State, page: usize, index: usize, text: &str) {
    s.preferences.as_mut().unwrap().edits[page][index] = TextEdit::new(text);
    s.preferences_edited(page, index);
}

#[test]
fn the_drawing_sheet_display_page_is_the_gal_options_and_writes_each_of_them_to_the_pl_editor_file() {
    let (mut s, page) = opened("Drawing Sheet Editor", "Display Options");
    let labels: Vec<&str> = PAGES[page].rows.iter().filter_map(Row::label).collect();
    assert_eq!(labels, ["Style", "Grid thickness", "Minimum grid spacing", "Snap to grid", "Crosshair style", "Always show crosshairs"], "KiCad's PANEL_GAL_OPTIONS: three radio groups, two numbers, one check box");
    s.preferences_pick(page, row_of(page, "Style"), 2);
    type_in(&mut s, page, row_of(page, "Grid thickness"), "2.5");
    type_in(&mut s, page, row_of(page, "Minimum grid spacing"), "40");
    s.preferences_pick(page, row_of(page, "Snap to grid"), 1);
    s.preferences_pick(page, row_of(page, "Crosshair style"), 2);
    s.preferences_toggle(page, row_of(page, "Always show crosshairs"));
    let file = written(&mut s, File::DrawingSheetEditor, "pl_editor");
    let window = &file["window"];
    assert_eq!(window["grid"]["style"], 2);
    assert_eq!(window["grid"]["line_width"], 2.5);
    assert_eq!(window["grid"]["min_spacing"], 40);
    assert_eq!(window["grid"]["snap"], 1);
    assert_eq!(window["cursor"]["cross_hair_mode"], 2);
    assert_eq!(window["cursor"]["always_show_cursor"], true);
    s.preferences_ok();
    assert_eq!(s.ui.pl_editor.base.window.inner.grid.style, 2, "OK hands the values to the running editor");
}

#[test]
fn the_drawing_sheet_grids_page_adds_a_grid_picks_the_fast_grids_and_writes_the_overrides() {
    let (mut s, page) = opened("Drawing Sheet Editor", "Grids");
    let labels: Vec<&str> = PAGES[page].rows.iter().filter_map(Row::label).collect();
    assert_eq!(labels, ["Current grid", "Grid 1 (Alt+1)", "Grid 2 (Alt+2)", "Override the grid of text", "Text", "Override the grid of graphics"], "the Grids page of KiCad for FRAME_PL_EDITOR hides connected, wires and vias");
    let before = s.preferences.as_ref().unwrap().grid_names(File::DrawingSheetEditor).len();
    assert!(before > 1, "the editor starts with its default grids");
    s.grid_list_add();
    {
        let form = s.preferences.as_mut().unwrap().grid_form.as_mut().unwrap();
        form.name = TextEdit::new("Title block");
        form.x = TextEdit::new("2.5");
    }
    s.grid_form_ok();
    let names = s.preferences.as_ref().unwrap().grid_names(File::DrawingSheetEditor);
    assert_eq!(names.len(), before + 1);
    assert!(names.iter().any(|name| name.starts_with("Title block: ")), "{names:?}");
    s.preferences_pick(page, row_of(page, "Grid 1 (Alt+1)"), 2);
    s.preferences_toggle(page, row_of(page, "Override the grid of text"));
    s.preferences_pick(page, row_of(page, "Text"), 1);
    s.preferences_toggle(page, row_of(page, "Override the grid of graphics"));
    let file = written(&mut s, File::DrawingSheetEditor, "pl_editor");
    let grid = &file["window"]["grid"];
    assert!(grid["sizes"].as_array().unwrap().iter().any(|size| size["name"] == "Title block" && size["x"] == "2.5" && size["y"] == "2.5"), "{grid}");
    assert_eq!(grid["fast_grid_1"], 2);
    assert_eq!(grid["override_text"], true);
    assert_eq!(grid["override_text_idx"], 1);
    assert_eq!(grid["override_graphics"], true);
}

#[test]
fn the_drawing_sheet_colors_page_writes_the_color_theme_of_the_editor() {
    let (mut s, page) = opened("Drawing Sheet Editor", "Colors");
    assert_eq!(PAGES[page].rows.len(), 1, "KiCad's panel has one control: the list of color themes");
    assert_eq!(s.preferences.as_ref().unwrap().json(File::DrawingSheetEditor, "appearance.color_theme").and_then(Value::as_str), Some("_builtin_default"), "KiCad Default is the first choice");
    s.preferences_name(page, 0, "_builtin_classic");
    let file = written(&mut s, File::DrawingSheetEditor, "pl_editor");
    assert_eq!(file["appearance"]["color_theme"], "_builtin_classic");
}

#[test]
fn the_footprint_defaults_page_lists_the_field_rows_and_the_graphics_page_the_layer_classes_and_dimensions() {
    let (s, fields) = opened("Footprint Editor", "Footprint Defaults");
    let labels: Vec<&str> = PAGES[fields].rows.iter().filter_map(Row::label).collect();
    assert_eq!(labels, ["Reference designator", "Show reference designator", "Reference designator layer", "Value", "Show value", "Value layer", "Default text items for new footprints"]);
    let graphics = page_of("Footprint Editor", "Graphics Defaults");
    let rows = PAGES[graphics].rows;
    assert_eq!(rows.iter().filter(|row| matches!(row, Row::Group(_))).count(), 8, "six layer classes and two section headings");
    assert_eq!(rows.iter().filter(|row| matches!(row, Row::Check("Italic", _))).count(), 4, "silk, copper, fab and other layers have an Italic column");
    assert_eq!(rows.iter().filter(|row| row.label() == Some("Line thickness")).count(), 6);
    assert!(s.preferences.is_some());
}

#[test]
fn the_footprint_defaults_page_writes_the_reference_and_value_fields_to_the_footprint_editor_file() {
    let (mut s, page) = opened("Footprint Editor", "Footprint Defaults");
    type_in(&mut s, page, row_of(page, "Reference designator"), "REF**");
    s.preferences_toggle(page, row_of(page, "Show value"));
    s.preferences_name(page, row_of(page, "Value layer"), "F.Fab");
    let file = written(&mut s, File::FootprintEditor, "fpedit");
    let items = &file["design_settings"]["default_footprint_text_items"];
    assert_eq!(items[0][0], "REF**");
    assert_eq!(items[1][1], false);
    assert_eq!(items[1][2], "F.Fab");
}

fn hotkey_row(editor: &crate::shell::keymap::editor::Editor, name: &str) -> (usize, usize) {
    for (i, section) in editor.store.get_sections().iter().enumerate() {
        for (j, hotkey) in section.hot_keys.iter().enumerate() {
            if editor.store.actions[hotkey.actions[0]].action.name == name {
                return (i, j);
            }
        }
    }
    panic!("{name} is not on the Hotkeys page");
}

#[test]
fn the_hotkeys_page_sits_under_common_and_holds_the_editor_that_ok_writes_as_user_hotkeys() {
    use kelvin_engine::action::hotkeys_basic::key_code_from_key_name;

    let (mut s, page) = opened("Common", "Hotkeys");
    assert!(matches!(PAGES[page].rows, [Row::Hotkeys]), "one control: KiCad's PANEL_HOTKEYS_EDITOR");
    let rotate = "pcbnew.InteractiveEdit.rotateCcw";
    let editor = s.preferences.as_mut().unwrap().hotkeys.as_mut().expect("opening the page creates the editor");
    let row = hotkey_row(editor, rotate);
    assert_eq!(editor.columns(row)[1], "R", "the page shows the key that KiCad binds");
    editor.edit_item(row, key_code_from_key_name("Alt+F7"), false);
    editor.accept_conflict();
    assert_eq!(editor.columns(row)[1], "Alt+F7");
    editor.reset_all(false);
    assert_eq!(editor.columns(row)[1], "R", "Undo All Changes returns to the keys of the file");
    editor.edit_item(row, key_code_from_key_name("Alt+F7"), false);
    editor.accept_conflict();

    let dir = std::env::temp_dir().join(format!("kelvin-dialogs-extra-hotkeys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(super::save_hotkeys(s.preferences.as_mut().unwrap(), &dir));
    let file = std::fs::read_to_string(dir.join("user.hotkeys")).unwrap();
    assert!(file.contains(&format!("{rotate}\tAlt+F7\t\n")), "{file}");
    assert!(file.contains("pcbnew.InteractiveEdit.flip\tF\t\n"), "the other keys stay");

    let mut again = State::blank();
    again.open_preferences();
    again.preferences_page(page);
    let editor = again.preferences.as_mut().unwrap().hotkeys.as_mut().unwrap();
    editor.import(&dir.join("user.hotkeys"));
    assert_eq!(editor.columns(hotkey_row(editor, rotate))[1], "Alt+F7", "Import Hotkeys reads the file back");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_hotkeys_page_is_not_built_until_it_is_opened() {
    let mut s = State::blank();
    s.open_preferences();
    assert!(s.preferences.as_ref().unwrap().hotkeys.is_none());
    s.preferences_page(page_of("Common", "Hotkeys"));
    assert!(s.preferences.as_ref().unwrap().hotkeys.is_some());
}

fn key_index(key: &str) -> usize {
    kelvin_engine::project::advanced_entries::ENTRIES.iter().position(|entry| entry.key == key).unwrap_or_else(|| panic!("no key {key}"))
}

#[test]
fn the_advanced_configuration_page_lists_every_key_sorted_filters_them_and_writes_the_file_of_kicad() {
    let (mut s, _) = opened("Program", "Advanced Configuration");
    let advanced = s.preferences.as_ref().unwrap().advanced.as_ref().expect("the page reads the file");
    assert_eq!(advanced.shown().len(), 89, "KiCad's ADVANCED_CFG has 89 entries");
    let keys: Vec<String> = advanced.shown().iter().map(|&index| kelvin_engine::project::advanced_entries::ENTRIES[index].key.to_lowercase()).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted, "the grid is sorted by key without regard to case");
    assert!(advanced.extant.iter().all(|extant| !extant), "no key differs from its default");

    s.preferences.as_mut().unwrap().advanced.as_mut().unwrap().filter = TextEdit::new("snap");
    let found = s.preferences.as_ref().unwrap().advanced.as_ref().unwrap().shown();
    assert!(found.len() >= 3 && found.iter().all(|&index| kelvin_engine::project::advanced_entries::ENTRIES[index].key.to_uppercase().contains("SNAP")));
    s.preferences.as_mut().unwrap().advanced.as_mut().unwrap().filter = TextEdit::new("");

    let epsilon = key_index("DRCEpsilon");
    s.preferences.as_mut().unwrap().advanced.as_mut().unwrap().edits[epsilon] = TextEdit::new("0.001");
    s.advanced_edited(epsilon);
    s.advanced_toggle(key_index("HyperZoom"));
    s.advanced_toggle(key_index("EnablePcbDesignBlocks"));
    let advanced = s.preferences.as_ref().unwrap().advanced.as_ref().unwrap();
    assert!(advanced.extant[epsilon]);
    let lines: Vec<&str> = advanced.file.lines().collect();
    assert!(lines.contains(&"DRCEpsilon=0.001"), "{lines:?}");
    assert!(lines.contains(&"HyperZoom=1"));
    assert!(lines.contains(&"EnablePcbDesignBlocks=0"));
    assert!(lines.contains(&"3DConnexionDriver=1"), "every key is written, as wxConfigSaveSetups does");
    assert_eq!(lines.len(), 89);
    assert!(!s.ui.advanced.enable_pcb_design_blocks, "the running program reads the new value");

    s.advanced_reset(key_index("HyperZoom"));
    let advanced = s.preferences.as_ref().unwrap().advanced.as_ref().unwrap();
    assert_eq!(advanced.values[key_index("HyperZoom")], "false");
    assert!(!advanced.extant[key_index("HyperZoom")]);
    assert!(advanced.file.lines().any(|line| line == "HyperZoom=1"), "KiCad's OnResetDefault saves only the rows marked Extant, so the file keeps the old value of a reset row");
}
