use rune::TextEdit;

use super::pages::{PAGES, Row};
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

    let alt_f7 = if cfg!(target_os = "macos") { "Option+F7" } else { "Alt+F7" };
    let (mut s, page) = opened("Common", "Hotkeys");
    assert!(matches!(PAGES[page].rows, [Row::Hotkeys]), "one control: KiCad's PANEL_HOTKEYS_EDITOR");
    let rotate = "pcbnew.InteractiveEdit.rotateCcw";
    let editor = s.preferences.as_mut().unwrap().hotkeys.as_mut().expect("opening the page creates the editor");
    let row = hotkey_row(editor, rotate);
    assert_eq!(editor.columns(row)[1], "R", "the page shows the key that KiCad binds");
    editor.edit_item(row, key_code_from_key_name(alt_f7), false);
    editor.accept_conflict();
    assert_eq!(editor.columns(row)[1], alt_f7);
    editor.reset_all(false);
    assert_eq!(editor.columns(row)[1], "R", "Undo All Changes returns to the keys of the file");
    editor.edit_item(row, key_code_from_key_name(alt_f7), false);
    editor.accept_conflict();

    let dir = std::env::temp_dir().join(format!("kelvin-dialogs-extra-hotkeys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(super::save_hotkeys(s.preferences.as_mut().unwrap(), &dir));
    let file = std::fs::read_to_string(dir.join("user.hotkeys")).unwrap();
    assert!(file.contains(&format!("{rotate}\t{alt_f7}\t\n")), "{file}");
    assert!(file.contains("pcbnew.InteractiveEdit.flip\tF\t\n"), "the other keys stay");

    let mut again = State::blank();
    again.open_preferences();
    again.preferences_page(page);
    let editor = again.preferences.as_mut().unwrap().hotkeys.as_mut().unwrap();
    editor.import(&dir.join("user.hotkeys"));
    assert_eq!(editor.columns(hotkey_row(editor, rotate))[1], alt_f7, "Import Hotkeys reads the file back");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_advanced_configuration_dialog_lists_the_89_keys_filters_edits_toggles_resets_and_writes_the_file() {
    use kelvin_engine::project::advanced_entries::ENTRIES;
    let dir = std::env::temp_dir().join(format!("kelvin-advanced-dialog-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("kicad_advanced"), "# my notes\nDrawBoundingBoxes=0\n").unwrap();
    let mut s = State::blank();
    s.open_edit_advanced_config();
    s.edit_advanced_config.as_mut().unwrap().directory = Some(dir.clone());
    assert_eq!(s.edit_advanced_config.as_ref().unwrap().shown().len(), 89);
    s.edit_advanced_config.as_mut().unwrap().filter = TextEdit::new("drcsliver");
    let shown = s.edit_advanced_config.as_ref().unwrap().shown();
    assert!(!shown.is_empty() && shown.iter().all(|&index| ENTRIES[index].key.starts_with("DRCSliver")), "the filter reads the key without case");
    let at = |key: &str| ENTRIES.iter().position(|entry| entry.key == key).unwrap();
    let (epsilon, boxes) = (at("DRCEpsilon"), at("DrawBoundingBoxes"));
    assert!(!s.edit_advanced_config.as_ref().unwrap().extant(boxes));
    s.advanced_config_toggle(boxes);
    assert!(s.ui.advanced.draw_bounding_boxes, "a click on a bool saves the file and the running program reads it");
    assert!(s.edit_advanced_config.as_ref().unwrap().extant(boxes));
    s.edit_advanced_config.as_mut().unwrap().edits[epsilon] = TextEdit::new("0.002");
    s.advanced_config_ok();
    assert!(s.edit_advanced_config.is_none());
    let file = std::fs::read_to_string(dir.join("kicad_advanced")).unwrap();
    let lines: Vec<&str> = file.lines().collect();
    assert_eq!(lines[0], "# my notes");
    assert!(lines.contains(&"DrawBoundingBoxes=1"), "{file}");
    assert!(lines.contains(&"DRCEpsilon=0.002"), "{file}");
    assert_eq!(lines.iter().filter(|line| line.starts_with("DrawBoundingBoxes=")).count(), 1, "a key is written once");
    s.open_edit_advanced_config();
    s.edit_advanced_config.as_mut().unwrap().directory = Some(dir.clone());
    s.advanced_config_reset(boxes);
    assert!(!s.edit_advanced_config.as_ref().unwrap().extant(boxes));
    let _ = std::fs::remove_dir_all(&dir);
}

