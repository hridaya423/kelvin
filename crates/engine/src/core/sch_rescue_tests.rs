use serde_json::json;

use crate::sch::screen::SchItem;

use super::pcb_tests::call;
use super::Engine;

const FONT: &str = "(effects (font (size 1.27 1.27)))";
const SHEET: &str = "aaaaaaaa-0000-4000-8000-0000000000ff";

const CACHE: &str = "EESchema-LIBRARY Version 2.4\n#encoding utf-8\n#\n# Test-R\n#\nDEF Test-R R 0 0 N Y 1 F N\nF0 \"R\" 0 0 50 H V C CNN\n\
                     F1 \"Test-R\" 0 0 50 H I C CNN\nF2 \"\" 0 0 50 H I C CNN\nF3 \"\" 0 0 50 H I C CNN\nDRAW\n\
                     X ~ 1 0 100 50 D 50 50 1 1 P\nX ~ 2 0 -100 50 U 50 50 1 1 P\nENDDRAW\nENDDEF\n#\n#End Library\n";

fn pin(number: u32, y: f64, angle: u32) -> String {
    format!("(pin passive line (at 0 {y} {angle}) (length 1.27) (name \"~\" {FONT}) (number \"{number}\" {FONT}))")
}

fn project(name: &str, with_cache: bool) -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-rescue-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.kicad_pro"), "{}").unwrap();
    let body = |pins: String| {
        format!(
            "(symbol \"R\" (exclude_from_sim no) (in_bom yes) (on_board yes) (property \"Reference\" \"R\" (at 0 0 0) {FONT}) \
             (property \"Value\" \"R\" (at 0 0 0) {FONT}) (symbol \"R_1_1\" {pins}))"
        )
    };
    let library = body(format!("{} {}", pin(1, 2.54, 270), pin(2, -3.81, 90)));
    std::fs::write(dir.join("test.kicad_sym"), format!("(kicad_symbol_lib (version 20241209) (generator \"kicad_symbol_editor\") (generator_version \"9.0\") {library})\n")).unwrap();
    std::fs::write(dir.join("sym-lib-table"), "(sym_lib_table (version 7) (lib (name \"Test\") (type \"KiCad\") (uri \"${KIPRJMOD}/test.kicad_sym\") (options \"\") (descr \"\")))\n").unwrap();
    if with_cache {
        std::fs::write(dir.join("t-cache.lib"), CACHE).unwrap();
    }
    let cached = body(format!("{} {}", pin(1, 2.54, 270), pin(2, -3.81, 90))).replacen("(symbol \"R\"", "(symbol \"Test:R\"", 1);
    std::fs::write(
        dir.join("t.kicad_sch"),
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{SHEET}\") (paper \"A4\") (lib_symbols {cached}) \
             (symbol (lib_id \"Test:R\") (at 50.8 50.8 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (uuid \"aaaaaaaa-0000-4000-8000-000000000020\") \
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

#[test]
fn a_project_without_a_cache_library_has_nothing_to_save() {
    let mut engine = project("none", false);
    assert_eq!(engine.query("project.rescue_candidates", &json!({})).unwrap()["candidates"], json!([]));
    let done = engine.apply_batch(&[call("project.rescue_symbols", json!({}))]).unwrap();
    assert_eq!(done.output[0]["messages"][0]["message"], "No symbols were rescued.");
    assert!(!engine.can_undo());
}

#[test]
fn a_cached_symbol_that_differs_from_its_library_symbol_goes_into_the_new_library_in_one_undo_step() {
    let mut engine = project("modified", true);
    let listed = engine.query("project.rescue_candidates", &json!({})).unwrap();
    assert_eq!(listed["candidates"][0]["action"], "Rescue modified symbol Test:R to t-rescue:R-Test");
    assert_eq!(listed["candidates"][0]["instances"], json!([{ "reference": "R1", "value": "10k" }]));
    assert!(!engine.can_undo(), "the query changes nothing");

    let none = engine.apply_batch(&[call("project.rescue_symbols", json!({ "symbols": ["Other:X"] }))]).unwrap();
    assert_eq!(none.output[0]["messages"][0]["message"], "No symbols were rescued.");

    let done = engine.apply_batch(&[call("project.rescue_symbols", json!({}))]).unwrap();
    assert_eq!(done.output[0]["rescued"], 1);
    assert_eq!(lib_ids(&engine), ["t-rescue:R-Test"]);
    assert_eq!(engine.query("project.rescue_candidates", &json!({})).unwrap()["candidates"], json!([]), "the symbol is in a library now");

    engine.save().unwrap();
    let dir = engine.design().dir.clone();
    let library = std::fs::read_to_string(dir.join("t-rescue.kicad_sym")).unwrap();
    assert!(library.contains("(symbol \"R-Test\""), "{library}");
    assert!(std::fs::read_to_string(dir.join("sym-lib-table")).unwrap().contains("t-rescue"));

    engine.undo().unwrap();
    assert_eq!(lib_ids(&engine), ["Test:R"], "the undo takes the new library id back");
}
