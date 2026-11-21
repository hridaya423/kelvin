use serde_json::json;

use super::Engine;

const FONT: &str = "(effects (font (size 1.27 1.27)))";

fn open(name: &str, second: &str) -> Engine {
    open_with(name, second, "")
}

fn open_with(name: &str, second: &str, sheets: &str) -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-core-bom-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    if !sheets.is_empty() {
        std::fs::write(
            dir.join("s.kicad_sch"),
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"cccccccc-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) (embedded_fonts no))
",
        )
        .unwrap();
    }
    let symbol = |reference: &str, y: u32, uuid: u32| {
        format!(
            "(symbol (lib_id \"Device:R\") (at 50.8 {y} 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) \
             (uuid \"aaaaaaaa-0000-4000-8000-0000000000{uuid:02}\") (property \"Reference\" \"{reference}\" (at 53.34 {y} 90) {FONT}) \
             (property \"Value\" \"10k\" (at 50.8 {y} 90) {FONT}) \
             (instances (project \"t\" (path \"/aaaaaaaa-0000-4000-8000-0000000000ff\" (reference \"{reference}\") (unit 1)))))"
        )
    };
    std::fs::write(
        dir.join("t.kicad_sch"),
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") \
             (uuid \"aaaaaaaa-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols (symbol \"Device:R\" \
             (exclude_from_sim no) (in_bom yes) (on_board yes) (property \"Reference\" \"R\" (at 0 0 0) {FONT}) \
             (property \"Value\" \"R\" (at 0 0 0) {FONT}))) {} {} {sheets} (embedded_fonts no))\n",
            symbol("R1", 50, 20),
            symbol(second, 60, 21),
        ),
    )
    .unwrap();
    Engine::open(&dir.join("t.kicad_sch")).unwrap()
}

#[test]
fn the_intermediate_netlist_of_an_annotated_schematic_lists_its_components_and_paths() {
    let engine = open("annotated", "R2");
    let reply = engine.query("sch.bom_netlist", &json!({})).unwrap();
    let xml = reply["xml"].as_str().unwrap();
    assert!(xml.contains("<comp ref=\"R1\">") && xml.contains("<comp ref=\"R2\">"), "{xml}");
    assert!(reply["base"].as_str().unwrap().ends_with("t") && reply["project_dir"].as_str().is_some());
}

#[test]
fn two_sheets_of_one_name_are_reported_so_that_the_dialog_can_ask_whether_to_continue() {
    let sheet = |name: &str, uuid: u32, y: u32, page: u32| {
        format!(
            "(sheet (at 100 {y}) (size 20 10) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (fields_autoplaced yes) \
             (stroke (width 0.1) (type solid)) (fill (color 0 0 0 0)) (uuid \"bbbbbbbb-0000-4000-8000-0000000000{uuid:02}\") \
             (property \"Sheetname\" \"{name}\" (at 100 {y} 0) {FONT}) (property \"Sheetfile\" \"s.kicad_sch\" (at 100 {y} 0) {FONT}) \
             (instances (project \"t\" (path \"/aaaaaaaa-0000-4000-8000-0000000000ff\" (page \"{page}\")))))"
        )
    };
    for (name, second, expected) in [("duplicate-sheets", "Power", true), ("distinct-sheets", "Other", false)] {
        let sheets = format!("{} {}", sheet("Power", 30, 100, 2), sheet(second, 31, 130, 3));
        let engine = open_with(name, "R2", &sheets);
        let reply = engine.query("sch.bom_netlist", &json!({})).unwrap();
        assert_eq!(reply["duplicate_sheet_names"], expected, "{name}");
    }
}

#[test]
fn an_unannotated_schematic_is_refused_with_the_message_of_kicad() {
    let engine = open("unannotated", "R?");
    let error = engine.query("sch.bom_netlist", &json!({})).unwrap_err();
    assert!(error.to_string().contains("Generating BOM requires a fully annotated schematic."), "{error}");
}

#[test]
fn a_missing_generator_reports_the_folders_searched_and_a_name_replaces_the_derived_one() {
    let engine = open("generator", "R2");
    let missing = engine.query("sch.bom_generator", &json!({ "path": "no_such_generator.py" })).unwrap();
    assert_eq!(missing["ok"], false);
    assert!(missing["info"].as_str().unwrap().contains("not found. Script not available."));
    let named = engine.query("sch.bom_generator", &json!({ "path": "no_such_generator.py", "name": "mine", "command": "echo %I" })).unwrap();
    assert_eq!((named["name"].as_str(), named["command"].as_str()), (Some("mine"), Some("echo %I")));
}
