use std::path::Path;

use rune::TextEdit;
use serde_json::Value;

use super::pages::{File, PAGES, Row};
use crate::shell::{State, open};

const COMMON: usize = 0;

fn label_of(row: &Row) -> Option<&'static str> {
    match row {
        Row::Check(label, _) | Row::Inverted(label, _) | Row::Flag(label, _, _) | Row::Pick(label, _, _) | Row::Text(label, _) => Some(label),
        Row::Number { label, .. } => Some(label),
        _ => None,
    }
}

fn opened() -> State {
    let mut s = State::blank();
    s.open_preferences();
    s.preferences_page(COMMON);
    s
}

fn row(label: &str) -> usize {
    PAGES[COMMON].rows.iter().position(|row| label_of(row) == Some(label)).unwrap_or_else(|| panic!("the Common page has no row {label}"))
}

fn stored(s: &State, path: &str) -> i64 {
    s.preferences.as_ref().unwrap().number_of(File::Common, path)
}

fn real(s: &State, path: &str) -> f64 {
    s.preferences.as_ref().unwrap().json(File::Common, path).and_then(Value::as_f64).unwrap_or_default()
}

fn flips(s: &mut State, label: &str, path: &str, stored_when_box_on: bool) {
    let index = row(label);
    let (Row::Check(..) | Row::Inverted(..)) = &PAGES[COMMON].rows[index] else { panic!("{label} is a check box") };
    let before = stored(s, path) != 0;
    let box_before = s.preferences.as_ref().unwrap().flag(&PAGES[COMMON].rows[index], File::Common);
    s.preferences_toggle(COMMON, index);
    let box_after = s.preferences.as_ref().unwrap().flag(&PAGES[COMMON].rows[index], File::Common);
    assert_ne!(box_before, box_after, "{label}: the box flips");
    assert_eq!(stored(s, path) != 0, if stored_when_box_on { box_after } else { !box_after }, "{label}: the stored value follows the box");
    assert_ne!(stored(s, path) != 0, before, "{label}: the setting changes");
}

fn typed(s: &mut State, label: &str, text: &str) {
    let index = row(label);
    s.preferences.as_mut().unwrap().edits[COMMON][index] = TextEdit::new(text);
    s.preferences_edited(COMMON, index);
}

fn picked(s: &mut State, label: &str, value: i64) {
    s.preferences_pick(COMMON, row(label), value);
}

#[test]
fn the_canvas_scale_and_the_high_contrast_dimming_factor_are_typed_as_kicad_shows_them() {
    let mut s = opened();
    typed(&mut s, "Canvas scale", "1.5");
    assert_eq!(real(&s, "appearance.zoom_correction_factor"), 1.5);
    assert_eq!(s.preferences.as_ref().unwrap().edits[COMMON][row("High-contrast mode dimming factor")].text, "80", "0.8 stored is 80 % shown, as %.0f of KiCad");
    typed(&mut s, "High-contrast mode dimming factor", "65");
    assert_eq!(real(&s, "appearance.hicontrast_dimming_factor"), 0.65, "the percentage is stored as a factor");
    typed(&mut s, "High-contrast mode dimming factor", "x");
    assert_eq!(s.preferences.as_ref().unwrap().invalid, vec![(COMMON, row("High-contrast mode dimming factor"))], "a word is refused and the dialog stays open");
    s.preferences_ok();
    assert!(s.preferences.is_some());
}

#[test]
fn the_editing_group_writes_the_warp_and_the_inverted_first_hotkey_option() {
    let mut s = opened();
    assert_eq!(stored(&s, "input.immediate_actions"), 1, "KiCad starts with hotkeys that act at once, so the box is off");
    assert!(!s.preferences.as_ref().unwrap().flag(&PAGES[COMMON].rows[row("First hotkey selects tool")], File::Common));
    flips(&mut s, "First hotkey selects tool", "input.immediate_actions", false);
    assert_eq!(stored(&s, "input.immediate_actions"), 0, "the box on means the first hotkey only selects the tool");
    flips(&mut s, "Warp mouse to anchor of moved object", "input.warp_mouse_on_move", true);
}

#[test]
fn the_project_backup_group_writes_the_switch_the_format_the_location_and_the_size_in_bytes() {
    let mut s = opened();
    flips(&mut s, "Automatically backup projects", "auto_backup.enabled", true);
    picked(&mut s, "Format", 1);
    picked(&mut s, "Location", 1);
    typed(&mut s, "Maximum total backup size", "50");
    assert_eq!((stored(&s, "auto_backup.format"), stored(&s, "auto_backup.location")), (1, 1), "Zip archive in the user data directory");
    assert_eq!(stored(&s, "auto_backup.limit_total_size"), 50 * 1024 * 1024, "the field is in MB, the setting in bytes");
}

use crate::test_ref::pic_project as pic_path;

#[test]
fn the_dimming_factor_of_the_common_settings_sets_how_much_the_other_layers_fade() {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    let factor = |s: &State| s.pcb.as_ref().unwrap().hi_contrast_factor();
    assert!((factor(&s) - 0.2).abs() < 1e-6, "the stock 80 % leaves 0.2 of the colour, as 1 - hicontrast_dimming_factor");
    s.open_preferences();
    s.preferences_page(COMMON);
    typed(&mut s, "High-contrast mode dimming factor", "65");
    s.preferences_ok();
    assert!((factor(&s) - 0.35).abs() < 1e-9, "65 % leaves 0.35 of the colour: {}", factor(&s));
}

#[test]
fn cancel_writes_the_old_colours_back_to_the_user_theme_file_and_removes_a_file_that_the_session_made() {
    use kelvin_engine::settings::color4d::Color4d;
    use kelvin_engine::settings::settings_manager::SettingsManager;
    let directory = std::env::temp_dir().join(format!("kelvin-theme-restore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let mut manager = SettingsManager::new(directory.clone());
    std::fs::create_dir_all(manager.color_settings_path()).unwrap();
    let file = manager.color_settings_path().join("user.json");
    let layer = 0;
    let red = Color4d::new(1.0, 0.0, 0.0, 1.0);
    let green = Color4d::new(0.0, 1.0, 0.0, 1.0);
    manager.add_new_color_settings("user").values.set_name("User");
    manager.save_color_settings("user", "board").unwrap();
    manager.get_color_settings("user").values.set_color(layer, red.clone());
    manager.save_color_settings("user", "board").unwrap();
    let before = std::sync::Arc::new(SettingsManager::new(directory.clone()).get_color_settings("user").values.colors.clone());
    assert_eq!(before.get(&layer), Some(&red), "the theme of the opening holds the red");
    manager.get_color_settings("user").values.set_color(layer, green.clone());
    manager.save_color_settings("user", "board").unwrap();
    let mut changed = SettingsManager::new(directory.clone());
    assert_eq!(changed.get_color_settings("user").values.get_color(layer), green, "the file holds the colour of the edit");
    crate::shell::layers_panel::colors::restore_user_theme_in(&mut manager, crate::shell::layers_panel::colors::USER, Some(&before)).unwrap();
    let mut restored = SettingsManager::new(directory.clone());
    assert_eq!(restored.get_color_settings("user").values.get_color(layer), red, "Cancel wrote the old colour back to the file");
    crate::shell::layers_panel::colors::restore_user_theme_in(&mut manager, crate::shell::layers_panel::colors::USER, None).unwrap();
    assert!(!file.exists(), "a theme file that the session made is removed");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_action_plugins_page_orders_and_shows_the_plugins_and_ok_gives_the_order_to_the_menu() {
    use crate::shell::plugin_runner::Entry;
    let entry = |index: usize, name: &str, show: bool| Entry { index, name: name.into(), category: String::new(), class_name: String::new(), description: String::new(), path: format!("/plugins/{name}.py"), show_toolbar_button: show };
    let mut s = State::blank();
    s.plugins.entries = vec![entry(0, "Alpha", false), entry(1, "Beta", true), entry(2, "Gamma", false)];
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.title == "Action Plugins").expect("an Action Plugins page");
    s.preferences_page(page);
    let names = |s: &State| s.preferences.as_ref().unwrap().plugin_rows().into_iter().map(|(entry, visible)| (entry.name, visible)).collect::<Vec<_>>();
    assert_eq!(names(&s), [("Alpha".to_owned(), false), ("Beta".to_owned(), true), ("Gamma".to_owned(), false)], "without a saved order the plugins keep their order and their own toolbar flag");
    s.plugin_select(2);
    s.plugin_move(true);
    s.plugin_move(true);
    s.plugin_toggle(0);
    assert_eq!(names(&s), [("Gamma".to_owned(), true), ("Alpha".to_owned(), false), ("Beta".to_owned(), true)]);
    s.preferences_ok();
    let saved = s.ui.pcbnew.action_plugins.clone();
    assert_eq!(saved[0], serde_json::json!({ "/plugins/Gamma.py": true }), "the setting is KiCad's list of one-key objects in menu order");
    let menu: Vec<String> = crate::shell::plugin_runner::ordered(&s.plugins.entries, &saved).into_iter().map(|(entry, _)| entry.name).collect();
    assert_eq!(menu, ["Gamma", "Alpha", "Beta"]);
}


