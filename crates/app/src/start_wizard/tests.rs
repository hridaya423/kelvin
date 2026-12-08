use std::path::PathBuf;

use kelvin_ax::ax::{Client, Link, Machine};
use kelvin_engine::project::env_vars::Environment;
use kelvin_engine::project::library_table::LibraryTableType;
use kelvin_engine::project::start_wizard::LibrariesMode;

use super::agents::Progress;
use super::{Agents, Page, StartWizard};
use crate::shell::State;
use crate::theme::kit;

const KELVIN: &str = "/opt/kelvin/kelvin";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-start-wizard-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder is writable");
    dir
}

fn open(name: &str, found: Vec<PathBuf>) -> (State, PathBuf) {
    let dir = scratch(name);
    let mut s = State::blank();
    let wizard = StartWizard::new(dir.clone(), Environment::new(), found, kit(&s.theme.c)).expect("an empty settings folder needs setup");
    s.open_start_wizard(wizard);
    (s, dir)
}

fn wizard(s: &State) -> &StartWizard {
    s.start_wizard.as_ref().expect("open")
}

fn to_the_end(s: &mut State) {
    for _ in 0..3 {
        s.start_wizard_next();
    }
}

fn with_agents(s: &mut State, name: &str) -> Machine {
    let machine = Machine::at(&scratch(name));
    for client in [Client::Cursor, Client::Zed] {
        let config = client.config(&machine);
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    }
    s.start_wizard.as_mut().unwrap().agents = Agents::of(machine.clone(), Some(KELVIN.to_owned()));
    machine
}

#[test]
fn an_empty_settings_folder_asks_for_setup_and_a_complete_one_asks_nothing() {
    let (s, dir) = open("pages", vec![]);
    assert_eq!(wizard(&s).pages, [Page::Welcome, Page::Kicad, Page::Agents, Page::Start]);
    assert_eq!(wizard(&s).missing, [LibraryTableType::Symbol, LibraryTableType::Footprint, LibraryTableType::DesignBlock]);
    wizard(&s).apply_defaults();
    assert!(StartWizard::new(dir, Environment::new(), vec![], kit(&s.theme.c)).is_none());
}

#[test]
fn next_and_back_walk_the_pages_and_finish_waits_for_the_last_one() {
    let (mut s, dir) = open("walk", vec![]);
    s.start_wizard_finish();
    assert!(s.start_wizard.is_some(), "Finish does nothing before the last page");
    s.start_wizard_next();
    assert_eq!(wizard(&s).page(), Page::Kicad);
    s.start_wizard_back();
    s.start_wizard_back();
    assert_eq!(wizard(&s).page(), Page::Welcome);
    to_the_end(&mut s);
    assert_eq!(wizard(&s).page(), Page::Start);
    s.start_wizard_next();
    assert_eq!(wizard(&s).page(), Page::Start);
    assert!(!dir.join("kicad_common.json").exists(), "nothing is written before Finish");
    s.start_wizard_finish();
    assert!(s.start_wizard.is_none());
    assert!(dir.join("kicad_common.json").is_file());
    assert!(dir.join("sym-lib-table").is_file());
    assert!(dir.join("fp-lib-table").is_file());
    assert_eq!(crate::update_notice::answer(&dir), None, "the setup stores no answer about updates");
    assert!(crate::update_notice::allowed(&dir));
}

#[test]
fn next_stays_off_while_the_import_path_holds_no_settings_and_skip_starts_fresh() {
    let (mut s, dir) = open("path", vec![]);
    s.start_wizard_next();
    s.start_wizard_import(true);
    super::path_edit(&mut s).replace_text(dir.join("nothing-here").to_string_lossy());
    assert!(!wizard(&s).can_go_on());
    s.start_wizard_next();
    assert_eq!(wizard(&s).page(), Page::Kicad);
    s.start_wizard_skip();
    assert_eq!(wizard(&s).page(), Page::Agents);
    assert!(!wizard(&s).import_settings);
    assert_eq!(wizard(&s).libraries_mode(), LibrariesMode::UseDefaults);
}

#[test]
fn a_library_import_is_offered_only_with_a_settings_import() {
    let (mut s, _) = open("libraries", vec![]);
    assert_eq!(wizard(&s).libraries_mode(), LibrariesMode::UseDefaults);
    assert!(!wizard(&s).can_import_libraries());
    s.start_wizard_import(true);
    assert!(wizard(&s).can_import_libraries());
    assert_eq!(wizard(&s).libraries_mode(), LibrariesMode::Import);
    s.start_wizard_libraries(LibrariesMode::CreateBlank);
    assert_eq!(wizard(&s).libraries_mode(), LibrariesMode::CreateBlank);
    s.start_wizard_libraries(LibrariesMode::Import);
    s.start_wizard_import(false);
    assert_eq!(wizard(&s).libraries_mode(), LibrariesMode::UseDefaults, "an import that was withdrawn falls back to the built-in libraries");
}

#[test]
fn cancel_asks_first_and_then_writes_the_defaults_and_connects_no_agent() {
    let (mut s, dir) = open("cancel", vec![]);
    let machine = with_agents(&mut s, "cancel-home");
    s.start_wizard_ask_cancel();
    assert!(wizard(&s).asking_cancel);
    s.start_wizard_keep_going();
    assert!(!wizard(&s).asking_cancel);
    assert!(!dir.join("kicad_common.json").exists(), "asking writes nothing");
    s.start_wizard_ask_cancel();
    s.start_wizard_cancel();
    assert!(s.start_wizard.is_none());
    assert!(dir.join("kicad_common.json").is_file());
    assert!(dir.join("sym-lib-table").is_file());
    assert!(!Client::Cursor.config(&machine).exists() && !Client::Zed.config(&machine).exists());
}

#[test]
fn found_agents_are_ticked_and_only_connect_or_next_writes_them() {
    let (mut s, _) = open("agents", vec![]);
    let machine = with_agents(&mut s, "agents-home");
    assert_eq!(wizard(&s).agents.ticked(), 2);
    assert_eq!(wizard(&s).agents.found().count(), 2);
    assert_eq!(wizard(&s).agents.missing().count(), Client::ALL.len() - 2);
    s.start_wizard_next();
    s.start_wizard_next();
    assert_eq!(wizard(&s).page(), Page::Agents);
    assert!(!Client::Cursor.config(&machine).exists(), "reaching the page writes nothing");
    s.start_wizard_tick(Client::Zed);
    s.start_wizard_next();
    assert_eq!(wizard(&s).page(), Page::Start);
    assert_eq!(Client::Cursor.entry_link(&machine, KELVIN), Link::Connected);
    assert!(!Client::Zed.config(&machine).exists(), "an unticked agent is left alone");
    assert_eq!(wizard(&s).agents.connected(), 1);
}

#[test]
fn skip_connects_nothing() {
    let (mut s, _) = open("skip", vec![]);
    let machine = with_agents(&mut s, "skip-home");
    s.start_wizard_next();
    s.start_wizard_next();
    s.start_wizard_skip();
    assert_eq!(wizard(&s).page(), Page::Start);
    assert!(!Client::Cursor.config(&machine).exists() && !Client::Zed.config(&machine).exists());
}

#[test]
fn a_different_entry_waits_for_replace_and_a_failure_keeps_the_page() {
    let (mut s, _) = open("replace", vec![]);
    let machine = Machine::at(&scratch("replace-home"));
    let theirs = "{\"mcpServers\":{\"kelvin\":{\"command\":\"/theirs\",\"args\":[\"mcp\"]}}}";
    let broken = "not json";
    for (client, text) in [(Client::Cursor, theirs), (Client::Windsurf, broken)] {
        let config = client.config(&machine);
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(config, text).unwrap();
    }
    s.start_wizard.as_mut().unwrap().agents = Agents::of(machine.clone(), Some(KELVIN.to_owned()));
    s.start_wizard_next();
    s.start_wizard_next();
    assert_eq!(wizard(&s).agents.ticked(), 1, "the different entry is not ticked");
    s.start_wizard_next();
    assert_eq!(wizard(&s).page(), Page::Agents, "a failure is shown before the setup goes on");
    assert!(wizard(&s).agents.rows.iter().any(|row| row.seen.client == Client::Windsurf && matches!(row.progress, Progress::Failed(_))));
    assert_eq!(std::fs::read_to_string(Client::Cursor.config(&machine)).unwrap(), theirs);
    assert_eq!(std::fs::read_to_string(Client::Windsurf.config(&machine)).unwrap(), broken);
    s.start_wizard_replace(Client::Cursor);
    assert_eq!(Client::Cursor.entry_link(&machine, KELVIN), Link::Connected);
    s.start_wizard_next();
    assert_eq!(wizard(&s).page(), Page::Start);
}

#[test]
fn a_found_previous_version_fills_the_path_and_selects_the_import() {
    let found = vec![PathBuf::from("C:/old/9.0"), PathBuf::from("C:/old/8.0")];
    let (mut s, _) = open("found", found);
    assert_eq!(wizard(&s).path.text, "C:/old/9.0");
    assert!(!wizard(&s).import_settings);
    s.start_wizard_use_found(1);
    assert_eq!(wizard(&s).path.text, "C:/old/8.0");
    assert!(wizard(&s).import_settings);
}

#[test]
fn none_found_reads_true_only_while_no_path_is_typed() {
    let (mut s, _) = open("none-found", vec![]);
    assert!(wizard(&s).previous_version_label().contains("none found"));
    s.start_wizard_import(true);
    super::path_edit(&mut s).text = "C:/typed/by/the/user".to_owned();
    assert!(!wizard(&s).previous_version_label().contains("none found"));
    super::path_edit(&mut s).text.clear();
    assert!(wizard(&s).previous_version_label().contains("none found"));
}

#[test]
fn a_session_only_run_never_opens_the_wizard() {
    let mut s = State::blank();
    s.check_start_wizard();
    assert!(s.start_wizard.is_none());
}

#[test]
fn a_kicad_folder_of_this_version_is_imported_and_its_recent_projects_are_offered() {
    let base = scratch("kicad-source");
    let project = base.join("blinker/blinker.kicad_pro");
    std::fs::create_dir_all(project.parent().unwrap()).unwrap();
    std::fs::write(&project, "{}").unwrap();
    let found: Vec<PathBuf> = ["10.0", "9.0"].iter().map(|version| base.join("kicad").join(version)).collect();
    for folder in &found {
        std::fs::create_dir_all(folder).expect("the scratch folder is writable");
        std::fs::write(folder.join("kicad_common.json"), "{\"appearance\":{\"icon_scale\":7}}").expect("the scratch folder is writable");
        let history = serde_json::json!({ "system": { "file_history": [project.to_string_lossy(), "/gone/away.kicad_pro"] } });
        std::fs::write(folder.join("kicad.json"), history.to_string()).unwrap();
    }
    let (mut s, dir) = open("kicad-target", found.clone());
    assert!(wizard(&s).import_settings, "a KiCad folder that holds settings is selected at the start");
    assert_eq!(wizard(&s).previous_version_label(), "Bring in my settings from KiCad 10.0");
    assert_eq!(wizard(&s).choices.recent.iter().map(|recent| recent.file.clone()).collect::<Vec<_>>(), std::slice::from_ref(&project), "each existing recent project once");
    s.start_wizard_use_found(1);
    assert_eq!(wizard(&s).previous_version_label(), "Bring in my settings from KiCad 9.0");
    s.start_wizard_use_found(0);
    to_the_end(&mut s);
    s.start_wizard_finish();
    let copied = std::fs::read_to_string(dir.join("kicad_common.json")).expect("the import wrote the common settings");
    assert!(copied.contains("\"icon_scale\": 7") || copied.contains("\"icon_scale\":7"), "{copied}");
    assert_eq!(std::fs::read_to_string(found[0].join("kicad_common.json")).unwrap(), "{\"appearance\":{\"icon_scale\":7}}", "the folder of KiCad stays as it is");
}
