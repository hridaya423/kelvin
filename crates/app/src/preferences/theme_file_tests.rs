use std::path::PathBuf;

use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::{LAYER_SCHEMATIC_BACKGROUND, LAYER_WIRE};
use kelvin_engine::settings::settings_manager::SettingsManager;

use crate::shell::layers_panel::colors::theme_files;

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

#[test]
fn the_theme_list_holds_the_built_in_themes_and_every_file_of_the_colour_folder_sorted_by_name() {
    let directory = scratch_settings();
    let listed: Vec<(String, String)> = theme_files(Some(directory.clone())).into_iter().map(|theme| (theme.key, theme.name)).collect();
    let _ = std::fs::remove_dir_all(&directory);
    let expected = [("_builtin_classic", "KiCad Classic"), ("_builtin_default", "KiCad Default"), ("sunset", "Sunset"), ("user", "User")];
    assert_eq!(listed, expected.map(|(key, name)| (key.to_owned(), name.to_owned())));
    assert_eq!(theme_files(None).len(), 2, "without a settings folder only the two built-in themes exist");
}

