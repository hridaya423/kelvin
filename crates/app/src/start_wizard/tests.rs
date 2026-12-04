use std::path::PathBuf;

use kelvin_engine::project::env_vars::Environment;
use kelvin_engine::project::library_table::LibraryTableType;
use kelvin_engine::project::start_wizard::LibrariesMode;

use super::{Page, StartWizard};
use crate::shell::State;
use crate::theme::kit;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-start-wizard-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder is writable");
    dir
}

fn open(name: &str, found: Vec<PathBuf>) -> (State, PathBuf) {
    let dir = scratch(name);
    let mut s = State::blank();
    let wizard = StartWizard::new(dir.clone(), Environment::new(), found, kit(&s.theme.c)).expect("an empty settings folder needs every page");
    s.open_start_wizard(wizard);
    (s, dir)
}

fn page(s: &State) -> Page {
    s.start_wizard.as_ref().expect("open").page()
}

#[test]
fn an_empty_settings_folder_asks_on_every_page_and_a_complete_one_asks_nothing() {
    let (s, dir) = open("pages", vec![]);
    let wizard = s.start_wizard.as_ref().unwrap();
    assert_eq!(wizard.pages, [Page::Welcome, Page::Settings, Page::Libraries, Page::Privacy]);
    assert_eq!(wizard.missing, [LibraryTableType::Symbol, LibraryTableType::Footprint, LibraryTableType::DesignBlock]);
    assert_eq!(wizard.table_names(), ["Symbol library table", "Footprint library table", "Design Block library table"]);

    s.start_wizard.as_ref().unwrap().apply_defaults();
    assert!(StartWizard::new(dir, Environment::new(), vec![], kit(&s.theme.c)).is_none());
}

#[test]
fn next_and_back_walk_the_pages_and_finish_waits_for_the_last_one() {
    let (mut s, dir) = open("walk", vec![]);
    s.start_wizard_finish();
    assert!(s.start_wizard.is_some(), "Finish does nothing before the last page");
    s.start_wizard_next();
    assert_eq!(page(&s), Page::Settings);
    s.start_wizard_back();
    s.start_wizard_back();
    assert_eq!(page(&s), Page::Welcome);
    for _ in 0..3 {
        s.start_wizard_next();
    }
    assert_eq!(page(&s), Page::Privacy);
    s.start_wizard_next();
    assert_eq!(page(&s), Page::Privacy);
    s.start_wizard_finish();
    assert!(s.start_wizard.is_none());
    assert!(dir.join("kicad_common.json").is_file());
    assert!(dir.join("sym-lib-table").is_file());
    assert!(dir.join("fp-lib-table").is_file());
}

#[test]
fn next_stays_off_while_the_import_path_holds_no_settings() {
    let (mut s, dir) = open("path", vec![]);
    s.start_wizard_next();
    s.start_wizard_import(true);
    super::path_edit(&mut s).replace_text(dir.join("nothing-here").to_string_lossy());
    assert!(!s.start_wizard.as_ref().unwrap().can_go_on());
    s.start_wizard_next();
    assert_eq!(page(&s), Page::Settings);
    s.start_wizard_import(false);
    s.start_wizard_next();
    assert_eq!(page(&s), Page::Libraries);
}

#[test]
fn the_libraries_page_offers_an_import_only_after_a_settings_import_is_chosen() {
    let (mut s, _) = open("libraries", vec![]);
    s.start_wizard_next();
    s.start_wizard_next();
    let wizard = s.start_wizard.as_ref().unwrap();
    assert_eq!(wizard.libraries_mode, LibrariesMode::UseDefaults);
    assert!(!wizard.can_import_libraries());
    s.start_wizard_back();
    s.start_wizard_import(true);
    assert!(s.start_wizard.as_ref().unwrap().can_import_libraries());
    s.start_wizard_libraries(LibrariesMode::Import);
    s.start_wizard_import(false);
    s.start_wizard_next();
    assert_eq!(s.start_wizard.as_ref().unwrap().libraries_mode, LibrariesMode::UseDefaults, "an import that was withdrawn falls back to the built-in libraries");
}

#[test]
fn cancel_asks_first_and_then_writes_the_defaults_and_closes() {
    let (mut s, dir) = open("cancel", vec![]);
    s.start_wizard_ask_cancel();
    assert!(s.start_wizard.as_ref().unwrap().asking_cancel);
    s.start_wizard_keep_going();
    assert!(!s.start_wizard.as_ref().unwrap().asking_cancel);
    assert!(!dir.join("kicad_common.json").exists(), "asking writes nothing");
    s.start_wizard_ask_cancel();
    s.start_wizard_cancel();
    assert!(s.start_wizard.is_none());
    assert!(dir.join("kicad_common.json").is_file());
    assert!(dir.join("sym-lib-table").is_file());
}

#[test]
fn a_found_previous_version_fills_the_path_and_selects_the_import() {
    let found = vec![PathBuf::from("C:/old/9.0"), PathBuf::from("C:/old/8.0")];
    let (mut s, _) = open("found", found);
    assert_eq!(s.start_wizard.as_ref().unwrap().path.text, "C:/old/9.0");
    assert!(!s.start_wizard.as_ref().unwrap().import_settings);
    s.start_wizard_use_found(1);
    let wizard = s.start_wizard.as_ref().unwrap();
    assert_eq!(wizard.path.text, "C:/old/8.0");
    assert!(wizard.import_settings);
}

#[test]
fn none_found_reads_true_only_while_no_path_is_typed() {
    let (mut s, _) = open("none-found", vec![]);
    assert!(s.start_wizard.as_ref().unwrap().previous_version_label().contains("none found"));
    s.start_wizard_import(true);
    super::path_edit(&mut s).text = "C:/typed/by/the/user".to_owned();
    assert!(!s.start_wizard.as_ref().unwrap().previous_version_label().contains("none found"));
    super::path_edit(&mut s).text.clear();
    assert!(s.start_wizard.as_ref().unwrap().previous_version_label().contains("none found"));
}

#[test]
fn the_privacy_page_keeps_both_update_choices() {
    let (mut s, dir) = open("privacy", vec![]);
    for _ in 0..3 {
        s.start_wizard_next();
    }
    s.start_wizard_toggle_package_updates();
    s.start_wizard_toggle_kelvin_updates();
    s.start_wizard_finish();
    let kicad: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("kicad.json")).expect("the privacy page writes kicad.json")).unwrap();
    assert_eq!(kicad["pcm"]["check_for_updates"], false);
    assert_eq!(kicad["system"]["check_for_kicad_updates"], true, "Kelvin's switch is off and the switch of KiCad keeps its default");
    assert_eq!(crate::update_notice::answer(&dir), Some(false));
}

#[test]
fn a_session_only_run_never_opens_the_wizard() {
    let mut s = State::blank();
    s.check_start_wizard();
    assert!(s.start_wizard.is_none());
}

#[test]
fn the_wizard_counts_the_steps_after_the_welcome_page() {
    let (mut s, _) = open("steps", vec![]);
    assert_eq!(s.start_wizard.as_ref().expect("open").step(), None, "the welcome page is not a step");
    s.start_wizard_next();
    assert_eq!(s.start_wizard.as_ref().expect("open").step(), Some((1, 3)));
}

#[test]
fn a_kicad_folder_of_this_version_is_the_first_source_and_is_selected() {
    let base = scratch("kicad-source").join("kicad");
    let found: Vec<PathBuf> = ["10.0", "9.0"].iter().map(|version| base.join(version)).collect();
    for folder in &found {
        std::fs::create_dir_all(folder).expect("the scratch folder is writable");
        std::fs::write(folder.join("kicad_common.json"), "{\"appearance\":{\"icon_scale\":7}}").expect("the scratch folder is writable");
    }
    let (mut s, dir) = open("kicad-target", found.clone());
    let wizard = s.start_wizard.as_ref().unwrap();
    assert!(wizard.offers_kicad());
    assert!(wizard.import_settings, "a KiCad folder that holds settings is selected at the start");
    assert_eq!(wizard.previous_version_label(), "Bring in my settings from KiCad 10.0");
    s.start_wizard_use_found(1);
    assert_eq!(s.start_wizard.as_ref().unwrap().previous_version_label(), "Bring in my settings from KiCad 9.0");
    s.start_wizard_use_found(0);
    for _ in 0..3 {
        s.start_wizard_next();
    }
    s.start_wizard_finish();
    let copied = std::fs::read_to_string(dir.join("kicad_common.json")).expect("the import wrote the common settings");
    assert!(copied.contains("\"icon_scale\": 7") || copied.contains("\"icon_scale\":7"), "{copied}");
    assert_eq!(std::fs::read_to_string(found[0].join("kicad_common.json")).unwrap(), "{\"appearance\":{\"icon_scale\":7}}", "the folder of KiCad stays as it is");
}
