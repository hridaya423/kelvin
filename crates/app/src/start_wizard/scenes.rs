use std::path::PathBuf;

use kelvin_engine::project::env_vars::Environment;
use kelvin_engine::project::start_wizard::LibrariesMode;

use super::{Page, StartWizard};
use crate::shell::{State, View};
use crate::theme::kit;

fn wizard(s: &State, found: &[&str]) -> StartWizard {
    let dir = std::env::temp_dir().join("kelvin-start-wizard-scene");
    let found = found.iter().map(PathBuf::from).collect();
    StartWizard::new(dir, Environment::new(), found, kit(&s.theme.c)).expect("an empty settings folder needs every page")
}

pub fn welcome(s: &mut State) {
    s.set_view(View::Board);
    let open = wizard(s, &["C:/Users/designer/AppData/Roaming/kicad/9.0"]);
    s.open_start_wizard(open);
}

pub fn settings(s: &mut State) {
    welcome(s);
    s.start_wizard_next();
}

pub fn settings_invalid(s: &mut State) {
    s.set_view(View::Board);
    let open = wizard(s, &[]);
    s.open_start_wizard(open);
    s.start_wizard_next();
    s.start_wizard_import(true);
    super::path_edit(s).replace_text("C:/not/a/settings/folder");
}

pub fn libraries(s: &mut State) {
    settings(s);
    s.start_wizard_next();
}

pub fn libraries_import(s: &mut State) {
    libraries(s);
    s.start_wizard_import(true);
    s.start_wizard_libraries(LibrariesMode::Import);
}

pub fn privacy(s: &mut State) {
    libraries(s);
    s.start_wizard_next();
    assert_eq!(s.start_wizard.as_ref().expect("open").page(), Page::Privacy);
}

pub fn asking(s: &mut State) {
    privacy(s);
    s.start_wizard_ask_cancel();
}

pub fn settings_kicad(s: &mut State) {
    s.set_view(View::Board);
    let base = std::env::temp_dir().join("kelvin-start-wizard-scene-kicad").join("kicad");
    let found: Vec<PathBuf> = ["10.0", "9.0"].iter().map(|version| base.join(version)).collect();
    for folder in &found {
        let _ = std::fs::create_dir_all(folder);
        let _ = std::fs::write(folder.join("kicad_common.json"), "{}");
    }
    let dir = std::env::temp_dir().join("kelvin-start-wizard-scene");
    let open = StartWizard::new(dir, Environment::new(), found, kit(&s.theme.c)).expect("an empty settings folder needs every page");
    s.open_start_wizard(open);
    s.start_wizard_next();
}

pub fn intro(s: &mut State) {
    welcome(s);
    s.start_intro();
}
