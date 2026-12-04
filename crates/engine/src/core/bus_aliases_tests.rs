use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::{Call, Engine};
use crate::sch::items::BusAlias;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/bus-alias-v9")
}

fn copy_fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-bus-alias-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for file in ["alias.kicad_pro", "alias.kicad_sch", "sub.kicad_sch"] {
        fs::copy(fixture().join(file), dir.join(file)).unwrap();
    }
    dir
}

fn alias(name: &str, members: &[&str]) -> BusAlias {
    BusAlias { name: name.to_string(), members: members.iter().map(|member| member.to_string()).collect() }
}

fn project_aliases(dir: &std::path::Path) -> Value {
    let project: Value = serde_json::from_str(&fs::read_to_string(dir.join("alias.kicad_pro")).unwrap()).unwrap();
    project["schematic"]["bus_aliases"].clone()
}

#[test]
fn kicad_9_bus_aliases_move_into_the_project_file_on_open_and_save_and_the_first_definition_of_a_name_wins_there() {
    let dir = copy_fixture("save");
    let mut engine = Engine::open(&dir.join("alias.kicad_pro")).unwrap();
    let loaded = [alias("DATA", &["D0", "D1"]), alias("ADDR", &["A0", "A1"]), alias("DATA", &["D0", "D1", "D2"])];
    assert_eq!(engine.design().schematic().bus_aliases, loaded, "the root's alias, then the sub-sheet's, as KiCad parses them");
    let written = engine.save().unwrap();
    assert!(written.contains(&dir.join("alias.kicad_pro")), "{written:?}");
    assert_eq!(project_aliases(&dir), json!({ "ADDR": ["A0", "A1"], "DATA": ["D0", "D1"] }));
    let upgraded = fs::read_to_string(fixture().join("alias.kicad_sch.expected")).unwrap();
    let top_level_sheet = upgraded.strip_suffix(")\n").unwrap().to_string() + "\t(embedded_fonts no)\n)\n";
    assert_eq!(fs::read_to_string(dir.join("alias.kicad_sch")).unwrap(), crate::richio::text_mode(&top_level_sheet));
    assert!(!fs::read_to_string(dir.join("sub.kicad_sch")).unwrap().contains("bus_alias"));

    let mut reopened = Engine::open(&dir.join("alias.kicad_pro")).unwrap();
    assert_eq!(reopened.design().schematic().bus_aliases, [alias("ADDR", &["A0", "A1"]), alias("DATA", &["D0", "D1"])]);
    assert!(reopened.save().unwrap().is_empty(), "a KiCad 10 project with no edit writes nothing");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_kicad_9_sheet_imported_into_a_project_adds_its_bus_aliases_to_the_project_and_undo_takes_them_back() {
    let dir = copy_fixture("import");
    let mut engine = Engine::open(&dir.join("alias.kicad_pro")).unwrap();
    let clear = Call { command: "bus_aliases.set".into(), args: json!({ "aliases": [] }) };
    engine.apply_batch(&[clear]).unwrap();
    engine.save().unwrap();
    assert_eq!(project_aliases(&dir), json!({}));
    fs::copy(fixture().join("sub.kicad_sch"), dir.join("extra.kicad_sch")).unwrap();
    let import = json!({ "document": "alias.kicad_sch", "file": "extra.kicad_sch", "at": [0, 0], "place_as_group": false });
    engine.apply_batch(&[Call { command: "sheet.import".into(), args: import }]).unwrap();
    assert_eq!(engine.design().schematic().bus_aliases, [alias("ADDR", &["A0", "A1"]), alias("DATA", &["D0", "D1", "D2"])]);
    engine.save().unwrap();
    assert_eq!(project_aliases(&dir), json!({ "ADDR": ["A0", "A1"], "DATA": ["D0", "D1", "D2"] }));
    engine.undo().unwrap();
    assert!(engine.design().schematic().bus_aliases.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_save_without_a_project_drops_the_bus_aliases_as_kicad_does_and_its_warning_names_them_and_the_recovery_call() {
    let dir = copy_fixture("noproject-save");
    fs::remove_file(dir.join("alias.kicad_pro")).unwrap();
    let mut engine = Engine::open(&dir.join("alias.kicad_sch")).unwrap();
    assert_eq!(engine.bus_aliases_lost_without_project(), ["ADDR", "DATA"]);
    let warning = engine.save_warning().expect("the save warns");
    assert!(warning.contains("2 bus aliases (ADDR, DATA)") && warning.contains(super::CREATE_PROJECT_CALL), "{warning}");
    let written = engine.save().unwrap();
    assert!(!written.iter().any(|file| file.extension().is_some_and(|ext| ext == "kicad_pro")), "{written:?}");
    assert!(!dir.join("alias.kicad_pro").exists(), "KiCad's editor writes no project file for a schematic opened without one");
    for sheet in ["alias.kicad_sch", "sub.kicad_sch"] {
        assert!(!fs::read_to_string(dir.join(sheet)).unwrap().contains("bus_alias"), "{sheet}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn create_project_writes_the_project_file_with_the_bus_aliases_and_the_sheets_and_the_save_after_it_keeps_them() {
    let dir = copy_fixture("noproject-create");
    fs::remove_file(dir.join("alias.kicad_pro")).unwrap();
    let mut engine = Engine::open(&dir.join("alias.kicad_sch")).unwrap();
    let created = engine.create_schematic_project().unwrap();
    assert_eq!(created, [dir.join("alias.kicad_pro"), dir.join("alias.kicad_prl")]);
    assert!(engine.bus_aliases_lost_without_project().is_empty() && engine.save_warning().is_none());
    let project: Value = serde_json::from_str(&fs::read_to_string(dir.join("alias.kicad_pro")).unwrap()).unwrap();
    assert_eq!(project["schematic"]["bus_aliases"], json!({ "ADDR": ["A0", "A1"], "DATA": ["D0", "D1"] }));
    assert_eq!(project["meta"], json!({ "filename": "alias.kicad_pro", "version": 3 }));
    assert_eq!(project["sheets"], json!([["6c5d1f0e-3b2a-4c1d-9e8f-0a1b2c3d4e5f", "Root"], ["7d6e2f1a-4c3b-4d2e-8f9a-1b2c3d4e5f60", "Sub"]]));
    assert!(engine.create_schematic_project().is_err(), "a second call refuses: the project exists");
    engine.save().unwrap();
    let reopened = Engine::open(&dir.join("alias.kicad_sch")).unwrap();
    assert_eq!(reopened.design().schematic().bus_aliases, [alias("ADDR", &["A0", "A1"]), alias("DATA", &["D0", "D1"])]);
    assert!(reopened.save_warning().is_none());
    let _ = fs::remove_dir_all(&dir);
}
