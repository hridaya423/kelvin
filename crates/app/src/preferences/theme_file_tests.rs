use std::path::PathBuf;

use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::{LAYER_SCHEMATIC_BACKGROUND, LAYER_WIRE};
use kelvin_engine::settings::settings_manager::SettingsManager;

use super::pages::{PAGES, THEME_FILES};
use crate::shell::State;
use crate::shell::layers_panel::colors::theme_files;
use crate::theme::LayerPalette;

fn scratch_settings() -> PathBuf {
    let directory = std::env::temp_dir().join(format!("kelvin-theme-files-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
    let _ = std::fs::remove_dir_all(&directory);
    let mut manager = SettingsManager::new(directory.clone());
    let colors = manager.color_settings_path();
    std::fs::create_dir_all(&colors).unwrap();
    for (file, name, wire) in [("user", "User", 0.2), ("sunset", "Sunset", 0.9)] {
        let theme = manager.add_new_color_settings(file);
        theme.values.set_name(name);
        theme.values.set_color(LAYER_WIRE, Color4d { r: wire, g: 0.4, b: 0.1, a: 1.0, m_text: None });
        theme.values.set_color(LAYER_SCHEMATIC_BACKGROUND, Color4d { r: 0.1, g: wire, b: 0.3, a: 1.0, m_text: None });
        assert!(theme.save_to_file(Some(&colors), false));
    }
    directory
}

fn colour_page(s: &mut State, title: &str) -> usize {
    let page = PAGES.iter().position(|page| page.group == "Colors" && page.title == title).unwrap_or_else(|| panic!("the Colors group has a {title} page"));
    s.preferences_page(page);
    page
}

fn opened_with_files(directory: &PathBuf) -> State {
    let mut s = State::blank();
    s.open_preferences();
    s.ui.theme_files = theme_files(Some(directory.clone()));
    s.refresh_preference_colors();
    s
}

fn wire_of(s: &State) -> Color4d {
    crate::theme::schematic::sheet_colors(s.ui.layer_colors, &s.theme.c, s.ui.user_theme.as_deref()).into_iter().find(|(layer, _)| *layer == LAYER_WIRE).unwrap().1
}

#[test]
fn the_theme_list_holds_the_built_in_themes_and_every_file_of_the_colour_folder_sorted_by_name() {
    let directory = scratch_settings();
    let listed: Vec<(String, String)> = theme_files(Some(directory.clone())).into_iter().map(|theme| (theme.key, theme.name)).collect();
    let _ = std::fs::remove_dir_all(&directory);
    let expected = [("_builtin_classic", "KiCad Classic"), ("_builtin_default", "KiCad Default"), ("sunset", "Sunset"), ("user", "User")];
    assert_eq!(listed, expected.map(|(key, name)| (key.to_owned(), name.to_owned())));
    assert_eq!(theme_files(None).len(), 2, "without a settings folder only the two built-in themes exist");
}

#[test]
fn the_colour_pages_offer_each_theme_file_and_a_pick_chooses_the_file_with_its_colours() {
    let directory = scratch_settings();
    let mut s = opened_with_files(&directory);
    let names = |s: &State| s.preferences.as_ref().unwrap().colors.choices.iter().map(|choice| choice.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&s), ["Kelvin", "KiCad Classic", "KiCad", "Sunset", "User"], "the list follows the order of the settings manager, with Kelvin first");
    for title in ["PCB Editor", "Schematic Editor", "Drawing Sheet Editor"] {
        colour_page(&mut s, title);
        let sunset = s.preferences.as_ref().unwrap().colors.choices.iter().find(|choice| choice.name == "Sunset").cloned().unwrap();
        s.preferences_theme_choice(&sunset);
        assert_eq!((s.ui.layer_colors, s.ui.user_theme_file.as_str()), (LayerPalette::User, "sunset"), "{title}");
        assert!((wire_of(&s).r - 0.9).abs() < 0.01, "{title}: the sheet takes the wire colour of the sunset file");
        assert_eq!(s.preferences.as_ref().unwrap().colors.current_file, "sunset");
        let user = s.preferences.as_ref().unwrap().colors.choices.iter().find(|choice| choice.name == "User").cloned().unwrap();
        s.preferences_theme_choice(&user);
        assert!((wire_of(&s).r - 0.2).abs() < 0.01, "{title}: the user file has its own wire colour");
    }
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_drawing_sheet_page_stores_the_file_name_and_the_symbol_editor_page_lists_and_uses_the_files() {
    let directory = scratch_settings();
    let mut s = opened_with_files(&directory);
    colour_page(&mut s, "Drawing Sheet Editor");
    s.preferences_theme_file("sunset");
    assert_eq!(s.preferences.as_ref().unwrap().pl_editor.values.base.params.appearance_color_theme, "sunset", "KiCad stores the file name of the theme");
    let page = colour_page(&mut s, "Symbol Editor");
    let row = PAGES[page].rows.iter().position(|row| matches!(row, super::pages::Row::Name(_, _, names) if names.iter().any(|(value, _)| *value == THEME_FILES))).expect("the page lists the theme files");
    s.preferences_toggle(page, 0);
    s.preferences_name(page, row, "sunset");
    let stored = s.preferences.as_ref().unwrap().symbol_editor.doc.get_json("appearance.color_theme").and_then(|value| value.as_str().map(str::to_owned));
    assert_eq!(stored.as_deref(), Some("sunset"));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_file_of_the_colour_folder_that_is_gone_leaves_the_theme_choice_unchanged() {
    let directory = scratch_settings();
    let mut s = opened_with_files(&directory);
    colour_page(&mut s, "PCB Editor");
    s.preferences_theme_file("missing");
    assert_eq!((s.ui.layer_colors, s.ui.user_theme_file.as_str()), (LayerPalette::Kelvin, "user"));
    let _ = std::fs::remove_dir_all(&directory);
}
