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

fn text(s: &State, path: &str) -> String {
    s.preferences.as_ref().unwrap().json(File::Common, path).and_then(Value::as_str).unwrap_or_default().to_owned()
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
fn the_rendering_engine_and_antialiasing_choices_write_the_graphics_settings() {
    let mut s = opened();
    assert_eq!(stored(&s, "graphics.canvas_type"), 1, "Accelerated Graphics is the default");
    picked(&mut s, "Rendering engine", 2);
    assert_eq!(stored(&s, "graphics.canvas_type"), 2, "Fallback Graphics");
    for mode in 0..=2 {
        picked(&mut s, "Antialiasing", mode);
        assert_eq!(stored(&s, "graphics.antialiasing_mode"), mode);
    }
}

#[test]
fn the_helper_application_fields_write_the_editor_the_file_manager_and_the_pdf_viewer() {
    let mut s = opened();
    typed(&mut s, "Text editor", "C:/Tools/edit.exe");
    typed(&mut s, "File manager", "C:/Tools/files.exe");
    typed(&mut s, "Other", "C:/Tools/pdf.exe");
    assert_eq!(text(&s, "system.text_editor"), "C:/Tools/edit.exe");
    assert_eq!(text(&s, "system.file_explorer"), "C:/Tools/files.exe");
    assert_eq!(text(&s, "system.pdf_viewer_name"), "C:/Tools/pdf.exe");
    flips(&mut s, "System default PDF viewer", "system.use_system_pdf_viewer", true);
}

#[test]
fn every_check_box_of_the_user_interface_group_writes_its_setting_and_the_cursor_box_is_inverted() {
    let mut s = opened();
    for (label, path) in [
        ("Show icons in menus", "appearance.use_icons_in_menus"),
        ("Show scrollbars in editors", "appearance.show_scrollbars"),
        ("Focus follows mouse between schematic and PCB editors", "input.focus_follow_sch_pcb"),
        ("Show popup indicator when toggling settings with hotkeys", "input.hotkey_feedback"),
        ("Use alternating row colors in tables", "appearance.grid_striping"),
    ] {
        flips(&mut s, label, path, true);
    }
    flips(&mut s, "Disable custom cursors", "appearance.use_custom_cursors", false);
}

#[test]
fn the_icon_theme_app_theme_and_toolbar_size_choices_write_their_values() {
    let mut s = opened();
    for theme in [0, 1, 2] {
        picked(&mut s, "Icon theme", theme);
        picked(&mut s, "App theme", theme);
        assert_eq!((stored(&s, "appearance.icon_theme"), stored(&s, "appearance.app_theme")), (theme, theme));
    }
    for size in [16, 24, 32] {
        picked(&mut s, "Toolbar icon size", size);
        assert_eq!(stored(&s, "appearance.toolbar_icon_size"), size, "Small, Normal, Large");
    }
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
fn the_session_group_writes_the_open_files_option_and_the_file_history_size() {
    let mut s = opened();
    flips(&mut s, "Remember open files for next project launch", "session.remember_open_files", true);
    typed(&mut s, "File history size", "12");
    assert_eq!(stored(&s, "system.file_history_size"), 12);
    typed(&mut s, "File history size", "x");
    assert_eq!(s.preferences.as_ref().unwrap().invalid.len(), 1);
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

#[test]
fn a_changed_value_marks_the_common_file_and_ok_closes_the_dialog() {
    let mut s = opened();
    assert!(!s.preferences.as_ref().unwrap().touched[File::Common as usize], "an untouched page leaves the file alone");
    flips(&mut s, "Show scrollbars in editors", "appearance.show_scrollbars", true);
    assert!(s.preferences.as_ref().unwrap().touched[File::Common as usize]);
    s.preferences_ok();
    assert!(s.preferences.is_none(), "OK closes the dialog");
}

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_dimming_factor_of_the_common_settings_sets_how_much_the_other_layers_fade() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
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
fn the_spacemouse_page_reads_and_writes_the_spacemouse_settings_of_the_common_file() {
    let page = PAGES.iter().position(|page| page.group == "Common" && page.title == "Spacemouse").expect("the page exists");
    let mut s = State::blank();
    s.open_preferences();
    s.preferences_page(page);
    let reverse = PAGES[page].rows.iter().position(|row| matches!(row, Row::Check("Reverse zoom direction", "spacemouse.reverse_zoom"))).expect("the row exists");
    s.preferences_toggle(page, reverse);
    s.preferences_ok();
    assert!(s.ui.common.spacemouse_reverse_zoom);
    assert!(PAGES[page].rows.iter().any(|row| matches!(row, Row::Number { path: "spacemouse.pan_speed", range: Some((1.0, 10.0)), .. })));
}

#[test]
fn the_pcb_colors_page_lists_the_layers_of_the_theme_and_a_theme_choice_changes_the_board_palette() {
    use crate::theme::LayerPalette;
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "Colors" && page.title == "PCB Editor").expect("the page exists");
    s.preferences_page(page);
    let colors = &s.preferences.as_ref().unwrap().colors;
    assert!(colors.layers.iter().any(|(_, name, _)| *name == "F.Cu") && colors.layers.iter().any(|(_, name, _)| *name == "Ratsnest"), "copper layers and objects are listed");
    let before = colors.layers.iter().find(|(_, name, _)| *name == "F.Cu").unwrap().2.clone();
    assert!(!colors.editable, "a built-in theme is read-only");
    let other = [LayerPalette::Kelvin, LayerPalette::KiCad, LayerPalette::KiCadClassic].into_iter().find(|palette| *palette != colors.current).unwrap();
    s.preferences_theme(other);
    assert_eq!(s.ui.layer_colors, other);
    let after = s.preferences.as_ref().unwrap().colors.layers.iter().find(|(_, name, _)| *name == "F.Cu").unwrap().2.clone();
    assert_eq!(s.preferences.as_ref().unwrap().colors.current, other);
    assert_ne!(before, after, "the swatches show the colours of the chosen theme");
    s.press_swatch(0);
    assert!(s.ui.layer_picker.is_none(), "a read-only theme opens no picker");
}

#[test]
fn the_color_preview_draws_the_sample_board_and_follows_the_colour_theme() {
    use crate::shell::PREVIEW;
    use crate::theme::LayerPalette;
    let mut s = opened();
    s.preferences_theme(LayerPalette::Kelvin);
    let kelvin = s.canvases[PREVIEW].scene.background;
    s.preferences_theme(LayerPalette::KiCadClassic);
    assert_ne!(s.canvases[PREVIEW].scene.background, kelvin, "the clear colour comes from the theme");
}

#[test]
fn cancel_drops_the_colour_changes_of_the_page_and_ok_keeps_them() {
    use crate::theme::LayerPalette;
    let mut s = State::blank();
    let theme = std::sync::Arc::new(std::collections::HashMap::new());
    s.ui.layer_colors = LayerPalette::Kelvin;
    s.ui.user_theme = None;
    s.open_preferences();
    s.preferences_theme(LayerPalette::KiCadClassic);
    s.ui.user_theme = Some(theme.clone());
    assert_eq!(s.ui.layer_colors, LayerPalette::KiCadClassic);
    s.close_preferences();
    assert_eq!((s.ui.layer_colors, s.ui.user_theme.is_some()), (LayerPalette::Kelvin, false), "Cancel restores the palette and the user theme of the opening");
    s.open_preferences();
    s.preferences_theme(LayerPalette::KiCadClassic);
    s.ui.user_theme = Some(theme);
    s.preferences_ok();
    assert_eq!((s.ui.layer_colors, s.ui.user_theme.is_some()), (LayerPalette::KiCadClassic, true), "OK keeps them");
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
    crate::shell::layers_panel::colors::restore_user_theme_in(&mut manager, crate::shell::layers_panel::colors::USER, Some(&before));
    let mut restored = SettingsManager::new(directory.clone());
    assert_eq!(restored.get_color_settings("user").values.get_color(layer), red, "Cancel wrote the old colour back to the file");
    crate::shell::layers_panel::colors::restore_user_theme_in(&mut manager, crate::shell::layers_panel::colors::USER, None);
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

#[test]
fn the_action_plugins_page_shows_the_errors_of_the_load_and_offers_the_environment_only_for_a_python_plugin_of_the_api() {
    use crate::shell::plugin_runner::{Entry, parse_trace};
    let entry = |index: usize, name: &str| Entry { index, name: name.into(), category: String::new(), class_name: format!("{name}Class"), description: String::new(), path: format!("/plugins/{name}.py"), show_toolbar_button: false };
    let mut s = State::blank();
    s.plugins.entries = vec![entry(0, "Alpha"), entry(1, "Beta")];
    s.plugins.trace = parse_trace("{\"trace\": \"Traceback: boom\"}
[]
");
    s.open_preferences();
    let preferences = s.preferences.as_ref().unwrap();
    assert_eq!(preferences.plugin_trace, "Traceback: boom", "the trace of the load comes from the list of the runner");
    assert!(!preferences.plugin_errors_shown, "the error text stays hidden until the button is pressed");
    s.plugin_show_errors();
    assert!(s.preferences.as_ref().unwrap().plugin_errors_shown);
    s.plugin_show_errors();
    assert!(!s.preferences.as_ref().unwrap().plugin_errors_shown, "the button toggles the text");
    assert!(s.preferences.as_ref().unwrap().plugin_python.is_empty(), "a plugin of the runner has no environment to make again");
    s.plugin_select(1);
    s.plugin_recreate_environment();
    assert!(s.ui.toasts.iter().any(|toast| toast.detail == "The environment of the plugin cannot be made again."), "no manager of the API plugins, so nothing is queued");
}

#[test]
fn alternating_row_colors_stripe_the_odd_rows_of_a_table_after_ok_and_leave_a_marked_row_alone() {
    use crate::shell::chrome::stripe;
    use rune::Color;
    let mut s = State::blank();
    assert_eq!(stripe(&s, 1, Color::TRANSPARENT), Color::TRANSPARENT, "the setting is off");
    s.open_preferences();
    s.preferences_page(COMMON);
    s.preferences_toggle(COMMON, row("Use alternating row colors in tables"));
    s.preferences_ok();
    assert_eq!(stripe(&s, 0, Color::TRANSPARENT), Color::TRANSPARENT, "an even row stays plain");
    assert_ne!(stripe(&s, 1, Color::TRANSPARENT), Color::TRANSPARENT, "an odd row is tinted");
    assert_eq!(stripe(&s, 3, s.theme.c.accent_wash), s.theme.c.accent_wash, "a selected row keeps its colour");
}


fn prefs(s: &State) -> &super::Preferences {
    s.preferences.as_ref().unwrap()
}

fn version_control_page() -> usize {
    super::pages::page_index("Version Control")
}

fn version_control_row(label: &str) -> usize {
    PAGES[version_control_page()].rows.iter().position(|row| row.label() == Some(label)).unwrap_or_else(|| panic!("the Version Control page has no row {label}"))
}

#[test]
fn the_version_control_page_has_the_five_controls_of_kicad_with_their_defaults_and_greying() {
    let mut s = State::blank();
    s.open_preferences();
    let version_control = version_control_page();
    s.preferences_page(version_control);
    assert_eq!((PAGES[version_control].group, PAGES[version_control].title), ("Common", "Version Control"));
    let controls = PAGES[version_control].rows.iter().filter(|row| !matches!(row, Row::Group(_) | Row::Note(_))).count();
    assert_eq!(controls, 5, "Enable Git tracking, Update interval, Use default values, Author name, Author e-mail");
    let (enable, interval, default, name, email) = (version_control_row("Enable Git tracking"), version_control_row("Update interval"), version_control_row("Use default values"), version_control_row("Author name"), version_control_row("Author e-mail"));
    assert_eq!(prefs(&s).number_of(File::Common, "git.enableGit"), 1, "Git tracking starts on");
    assert_eq!(prefs(&s).number_of(File::Common, "git.updatInterval"), 5, "the interval starts at 5 minutes");
    assert_eq!(prefs(&s).number_of(File::Common, "git.useDefaultAuthor"), 1, "the default author starts on");
    assert!(prefs(&s).greyed(version_control, name) && prefs(&s).greyed(version_control, email), "the author fields are greyed while the default is used");
    assert!(!prefs(&s).greyed(version_control, interval) && !prefs(&s).greyed(version_control, default));

    s.preferences_toggle(version_control, default);
    assert!(!prefs(&s).greyed(version_control, name), "the author fields open when the default is off");
    s.preferences.as_mut().unwrap().edits[version_control][name] = TextEdit::new("Ada Lovelace");
    s.preferences_edited(version_control, name);
    s.preferences.as_mut().unwrap().edits[version_control][email] = TextEdit::new("ada@example.com");
    s.preferences_edited(version_control, email);
    s.preferences.as_mut().unwrap().edits[version_control][interval] = TextEdit::new("90");
    s.preferences_edited(version_control, interval);
    assert_eq!(prefs(&s).number_of(File::Common, "git.updatInterval"), 60, "the interval stops at 60 as the spin box of KiCad does");
    let text = |s: &State, path: &str| prefs(s).json(File::Common, path).and_then(Value::as_str).unwrap_or_default().to_owned();
    assert_eq!((text(&s, "git.authorName"), text(&s, "git.authorEmail")), ("Ada Lovelace".to_owned(), "ada@example.com".to_owned()));

    s.preferences_toggle(version_control, enable);
    assert_eq!(prefs(&s).number_of(File::Common, "git.enableGit"), 0);
    assert!(prefs(&s).greyed(version_control, interval) && prefs(&s).greyed(version_control, default) && prefs(&s).greyed(version_control, name), "every other control greys with Git tracking off");
}
