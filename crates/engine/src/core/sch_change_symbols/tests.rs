use serde_json::json;

use crate::sch::field::FieldId;
use crate::sch::screen::SchItem;

use super::super::{Call, Engine};

const R1: &str = "eeeeeeee-0000-4000-8000-000000000001";
const R2: &str = "eeeeeeee-0000-4000-8000-000000000002";
const FONT: &str = "(effects (font (size 1.27 1.27)))";

fn pin() -> String {
    format!("(symbol \"R_1_1\" (pin passive line (at 0 3.81 270) (length 1.27) (name \"~\" {FONT}) (number \"1\" {FONT})))")
}

fn symbol(id: &str, reference: &str, y: f64) -> String {
    format!(
        "(symbol (lib_id \"Lib:R\") (at 50.8 {y} 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) \
         (uuid \"{id}\") (property \"Reference\" \"{reference}\" (at 53.34 {y} 90) {FONT}) \
         (property \"Value\" \"10k\" (at 50.8 {y} 90) {FONT}) (property \"Footprint\" \"\" (at 50.8 {y} 0) {FONT}) \
         (pin \"1\" (uuid \"{}\")) \
         (instances (project \"t\" (path \"/eeeeeeee-0000-4000-8000-0000000000ff\" (reference \"{reference}\") (unit 1)))))",
        id.replace("-00000000000", "-00000000001")
    )
}

fn project(name: &str) -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-sch-change-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.kicad_pro"), "{}").unwrap();
    std::fs::write(
        dir.join("sym-lib-table"),
        "(sym_lib_table (version 7) (lib (name \"Lib\") (type \"KiCad\") (uri \"${KIPRJMOD}/lib.kicad_sym\") (options \"\") (descr \"\")))",
    )
    .unwrap();
    std::fs::write(
        dir.join("lib.kicad_sym"),
        format!(
            "(kicad_symbol_lib (version 20241209) (generator \"kicad_symbol_editor\") (generator_version \"9.0\") \
             (symbol \"R\" (exclude_from_sim no) (in_bom yes) (on_board yes) \
             (property \"Reference\" \"R\" (at 2.032 0 90) {FONT}) (property \"Value\" \"R\" (at 0 0 90) {FONT}) \
             (property \"Footprint\" \"Resistor_SMD:R_0603\" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes))) \
             (property \"MPN\" \"X1\" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes))) {}))\n",
            pin()
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("t.kicad_sch"),
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") \
             (uuid \"eeeeeeee-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols (symbol \"Lib:R\" \
             (exclude_from_sim no) (in_bom yes) (on_board yes) (property \"Reference\" \"R\" (at 2.032 0 90) {FONT}) \
             (property \"Value\" \"R\" (at 0 0 90) {FONT}) {})) {} {} (embedded_fonts no))\n",
            pin(),
            symbol(R1, "R1", 50.8),
            symbol(R2, "R2", 63.5)
        ),
    )
    .unwrap();
    Engine::open(&dir.join("t.kicad_sch")).unwrap()
}

fn state(engine: &Engine) -> (Vec<String>, Vec<(String, String, String, String)>) {
    let design = engine.design();
    let screen = design.screen(design.documents()[0]);
    let symbols = screen
        .items
        .iter()
        .filter_map(|item| match item {
            SchItem::Symbol(symbol) => {
                let text = |name: &str| symbol.fields.iter().find(|field| field.display_name() == name).map_or("-".to_string(), |field| field.text.text.clone());
                let reference = symbol.fields.iter().find(|field| field.id == FieldId::Reference).unwrap().text.text.clone();
                Some((reference, symbol.sch_symbol_library_name(), text("Footprint"), text("MPN")))
            }
            _ => None,
        })
        .collect();
    (screen.lib_symbols.keys().cloned().collect(), symbols)
}

fn update(engine: &mut Engine, args: serde_json::Value) {
    engine.apply_batch(&[Call { command: "symbol.update".to_string(), args }]).unwrap();
}

fn row(reference: &str, lib: &str, footprint: &str, mpn: &str) -> (String, String, String, String) {
    (reference.to_string(), lib.to_string(), footprint.to_string(), mpn.to_string())
}

#[test]
fn an_update_of_one_symbol_gets_a_numbered_cache_entry_and_an_update_of_all_replaces_the_entry() {
    let mut engine = project("one");
    update(&mut engine, json!({ "ids": [R1] }));
    let (cache, symbols) = state(&engine);
    assert_eq!(cache, ["Lib:R", "R_1"]);
    assert_eq!(symbols, [row("R1", "R_1", "Resistor_SMD:R_0603", "X1"), row("R2", "Lib:R", "", "-")]);

    let mut engine = project("all");
    update(&mut engine, json!({}));
    let (cache, symbols) = state(&engine);
    assert_eq!(cache, ["Lib:R"]);
    assert_eq!(symbols, [row("R1", "Lib:R", "Resistor_SMD:R_0603", "X1"), row("R2", "Lib:R", "Resistor_SMD:R_0603", "X1")]);
}

#[test]
fn a_reference_update_keeps_the_number_and_a_missing_symbol_changes_nothing() {
    let mut engine = project("reference");
    let before = state(&engine);
    let missing = engine.apply_batch(&[Call { command: "symbol.update".to_string(), args: json!({ "new_lib_id": "Lib:Q", "reference": "R*" }) }]).unwrap();
    assert_eq!(state(&engine), before);
    assert_eq!(
        missing.output[0]["messages"],
        json!([
            { "severity": "error", "message": "R1: *** symbol not found ***" },
            { "severity": "error", "message": "R2: *** symbol not found ***" },
        ])
    );
    assert_eq!(missing.output[0]["changed"], 0);
    update(&mut engine, json!({ "reference": "r2", "fields": ["Reference"], "reset_empty": true }));
    let (_, symbols) = state(&engine);
    assert_eq!(symbols[1].0, "R2");
    assert_eq!(symbols[0], row("R1", "Lib:R", "", "-"));
    assert_eq!(symbols[1].2, "");
}

#[test]
fn the_dialog_messages_name_each_symbol_that_changes_and_each_match_that_is_missing_or_empty() {
    let mut engine = project("messages");
    let done = engine.apply_batch(&[Call { command: "symbol.update".to_string(), args: json!({ "ids": [R1] }) }]).unwrap();
    assert_eq!(done.output[0]["messages"], json!([{ "severity": "action", "message": "Update symbol R1 from 'Lib:R' to 'Lib:R': OK" }]));
    assert_eq!(done.output[0]["changed"], 1);
    let changed = engine.apply_batch(&[Call { command: "symbol.update".to_string(), args: json!({ "new_lib_id": "Lib:R", "reference": "R2" }) }]).unwrap();
    assert_eq!(changed.output[0]["messages"], json!([{ "severity": "action", "message": "Change symbol R2 from 'Lib:R' to 'Lib:R': OK" }]));
    let none = engine.apply_batch(&[Call { command: "symbol.update".to_string(), args: json!({ "reference": "C*" }) }]).unwrap();
    assert_eq!(none.output[0]["messages"], json!([{ "severity": "error", "message": "*** No symbols matching criteria found ***" }]));
}

#[test]
fn fields_with_user_fields_updates_the_named_fields_and_every_user_field() {
    let mut engine = project("user-fields");
    update(&mut engine, json!({ "fields": ["Datasheet"], "user_fields": true }));
    let (_, symbols) = state(&engine);
    assert_eq!(symbols, [row("R1", "Lib:R", "", "X1"), row("R2", "Lib:R", "", "X1")], "the footprint is not named, the user field MPN is updated");
}

#[test]
fn the_field_list_holds_the_public_user_fields_of_the_matches_and_of_the_library_symbol_that_an_update_or_a_change_reads() {
    let engine = project("field-list");
    let names = |args: serde_json::Value| -> Vec<String> {
        let answer = engine.query("schematic.update_symbol_fields", &args).unwrap();
        answer["names"].as_array().unwrap().iter().map(|name| name.as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(names(json!({ "ids": [R1] })), ["MPN"], "an update lists the user fields of the library symbol");
    assert_eq!(names(json!({})), ["MPN"]);
    assert!(names(json!({ "reference": "Q*" })).is_empty(), "no match, no field");
    assert_eq!(names(json!({ "ids": [R1], "new_lib_id": "Lib:R" })), ["MPN"], "a change lists the fields of the new symbol");
    assert!(names(json!({ "ids": [R1], "new_lib_id": "Lib:Missing" })).is_empty(), "the new symbol is not in the library");
}
