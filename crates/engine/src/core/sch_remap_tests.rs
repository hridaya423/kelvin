use serde_json::json;

use crate::sch::screen::SchItem;

use super::pcb_tests::call;
use super::Engine;

const FONT: &str = "(effects (font (size 1.27 1.27)))";
const SHEET: &str = "aaaaaaaa-0000-4000-8000-0000000000ff";

const LEGACY: &str = "EESchema-LIBRARY Version 2.4\n#encoding utf-8\n#\n# R\n#\nDEF R R 0 0 N Y 1 F N\nF0 \"R\" 0 0 50 H V C CNN\n\
                      F1 \"R\" 0 0 50 H I C CNN\nF2 \"\" 0 0 50 H I C CNN\nF3 \"\" 0 0 50 H I C CNN\nDRAW\n\
                      X ~ 1 0 100 50 D 50 50 1 1 P\nX ~ 2 0 -100 50 U 50 50 1 1 P\nENDDRAW\nENDDEF\n#\n#End Library\n";

fn pin(number: u32, y: f64, angle: u32) -> String {
    format!("(pin passive line (at 0 {y} {angle}) (length 1.27) (name \"~\" {FONT}) (number \"{number}\" {FONT}))")
}

fn project(name: &str, legacy_libraries: bool) -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-remap-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let list = if legacy_libraries { r#"["legacy"]"# } else { "[]" };
    std::fs::write(dir.join("t.kicad_pro"), format!(r#"{{"schematic": {{"legacy_lib_list": {list}, "legacy_lib_dir": ""}}}}"#)).unwrap();
    std::fs::write(dir.join("legacy.lib"), LEGACY).unwrap();
    let cached = format!(
        "(symbol \"R\" (exclude_from_sim no) (in_bom yes) (on_board yes) (property \"Reference\" \"R\" (at 0 0 0) {FONT}) \
         (property \"Value\" \"R\" (at 0 0 0) {FONT}) (symbol \"R_1_1\" {} {}))",
        pin(1, 2.54, 270),
        pin(2, -3.81, 90)
    );
    std::fs::write(
        dir.join("t.kicad_sch"),
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{SHEET}\") (paper \"A4\") (lib_symbols {cached}) \
             (symbol (lib_id \"R\") (at 50.8 50.8 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (uuid \"aaaaaaaa-0000-4000-8000-000000000020\") \
             (property \"Reference\" \"R1\" (at 53 50.8 90) {FONT}) (property \"Value\" \"10k\" (at 50.8 50.8 90) {FONT}) \
             (pin \"1\" (uuid \"dddddddd-0000-4000-8000-000000000021\")) (pin \"2\" (uuid \"dddddddd-0000-4000-8000-000000000022\")) \
             (instances (project \"t\" (path \"/{SHEET}\" (reference \"R1\") (unit 1))))) (embedded_fonts no))\n"
        ),
    )
    .unwrap();
    Engine::open(&dir.join("t.kicad_pro")).unwrap()
}

fn lib_ids(engine: &Engine) -> Vec<String> {
    engine.design().schematic().screens[0]
        .screen
        .items
        .iter()
        .filter_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol.lib_id.format()),
            _ => None,
        })
        .collect()
}

fn texts(done: &serde_json::Value) -> Vec<String> {
    done["messages"].as_array().unwrap().iter().map(|row| row["message"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_symbol_without_a_nickname_gets_the_nickname_of_the_added_legacy_library_and_the_files_are_backed_up() {
    let mut engine = project("legacy", true);
    assert_eq!(lib_ids(&engine), ["R"]);
    let done = engine.apply_batch(&[call("project.remap_symbols", json!({}))]).unwrap();
    let messages = texts(&done.output[0]);
    assert!(messages.iter().any(|text| text == "Adding library 'legacy', file '${KIPRJMOD}/legacy.lib' to project symbol library table."), "{messages:?}");
    assert!(messages.iter().any(|text| text == "Symbol R mapped to symbol library 'legacy'."), "{messages:?}");
    assert_eq!(messages.last().unwrap(), "Symbol library table mapping complete!");
    assert_eq!(done.output[0]["remapped"], 1);
    assert_eq!(lib_ids(&engine), ["legacy:R"]);

    engine.save().unwrap();
    let dir = engine.design().dir.clone();
    let table = std::fs::read_to_string(dir.join("sym-lib-table")).unwrap();
    assert!(table.contains("(name \"legacy\")") && table.contains("(type \"Legacy\")"), "{table}");
    let project = std::fs::read_to_string(dir.join("t.kicad_pro")).unwrap();
    assert!(project.contains("\"legacy_lib_list\": []"), "{project}");
    let backups: Vec<String> = std::fs::read_dir(dir.join("rescue-backup")).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert!(backups.iter().any(|name| name.starts_with("t-20") && name.ends_with(".kicad_sch")), "{backups:?}");
    assert!(backups.iter().any(|name| name.starts_with("t-20") && name.ends_with(".kicad_pro")), "{backups:?}");

    engine.undo().unwrap();
    assert_eq!(lib_ids(&engine), ["R"]);
}

#[test]
fn a_symbol_that_no_legacy_library_holds_is_reported_and_stays_without_a_nickname() {
    let mut engine = project("empty", false);
    let done = engine.apply_batch(&[call("project.remap_symbols", json!({}))]).unwrap();
    assert!(texts(&done.output[0]).iter().any(|text| text == "No symbol R found in symbol library table."));
    assert_eq!(done.output[0]["remapped"], 0);
    assert_eq!(lib_ids(&engine), ["R"]);
}

#[test]
fn the_remap_rescues_a_cached_symbol_first_and_maps_the_symbol_to_the_rescue_library() {
    let mut engine = project("rescue-first", true);
    let dir = engine.design().dir.clone();
    std::fs::write(dir.join("t-cache.lib"), LEGACY.replace("X ~ 2 0 -100 50 U", "X ~ 2 0 -200 50 U")).unwrap();
    engine = Engine::open(&dir.join("t.kicad_pro")).unwrap();
    let done = engine.apply_batch(&[call("project.remap_symbols", json!({}))]).unwrap();
    let messages = texts(&done.output[0]);
    assert!(messages.iter().any(|text| text == "Symbol R mapped to symbol library 't-rescue'."), "{messages:?}");
    assert_eq!(lib_ids(&engine), ["t-rescue:R"]);
    engine.save().unwrap();
    assert!(dir.join("t-rescue.lib").is_file(), "the rescue library file is written");
    let table = std::fs::read_to_string(dir.join("sym-lib-table")).unwrap();
    assert!(table.contains("(name \"t-rescue\")"), "{table}");
}
