use std::path::PathBuf;

use serde_json::{Value, json};

use super::super::{Call, Engine};
use crate::sch::lib_symbol::{LibItem, PinOrientation};

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-symbol-edit-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.kicad_pro"), "{\n  \"meta\": {\n    \"filename\": \"t.kicad_pro\",\n    \"version\": 3\n  }\n}\n").unwrap();
    std::fs::write(
        dir.join("sym-lib-table"),
        "(sym_lib_table\n  (version 7)\n  (lib (name \"Lib\")(type \"KiCad\")(uri \"${KIPRJMOD}/Lib.kicad_sym\")(options \"\")(descr \"\"))\n)\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Lib.kicad_sym"),
        "(kicad_symbol_lib\n\t(version 20251024)\n\t(generator \"kicad_symbol_editor\")\n\t(generator_version \"10.0\")\n)\n",
    )
    .unwrap();
    dir.join("t.kicad_pro")
}

fn call(command: &str, args: Value) -> Call {
    Call { command: command.to_string(), args }
}

fn apply(engine: &mut Engine, command: &str, args: Value) {
    if let Err(error) = engine.apply_batch(&[call(command, args)]) {
        panic!("{command}: {error}");
    }
}

fn lib_text(engine: &Engine) -> String {
    let design = engine.design();
    design.render(design.library("Lib").expect("the library is open"))
}

fn items(engine: &Engine, symbol: &str) -> Value {
    engine.query("lib_symbol.items", &json!({ "library": "Lib", "symbol": symbol })).unwrap()
}

fn new_symbol(engine: &mut Engine, name: &str, units: i64) {
    apply(engine, "lib_symbol.create", json!({ "library": "Lib", "name": name, "unit_count": units, "units_interchangeable": true }));
}

#[test]
fn a_new_symbol_with_pins_saves_and_undo_gives_back_the_file() {
    let path = project("new");
    let mut engine = Engine::open(&path).unwrap();
    let before = std::fs::read_to_string(path.with_file_name("Lib.kicad_sym")).unwrap();
    new_symbol(&mut engine, "R 1", 1);
    apply(&mut engine, "lib_shape.add", json!({ "library": "Lib", "symbol": "R_1", "kind": "rectangle", "points": [[-254000, -508000], [254000, 508000]] }));
    apply(&mut engine, "lib_pin.add", json!({ "library": "Lib", "symbol": "R_1", "at": [0, 1270000], "number": "1", "orientation": "up", "type": "passive" }));
    apply(&mut engine, "lib_pin.add", json!({ "library": "Lib", "symbol": "R_1", "at": [0, -1270000], "number": "2", "orientation": "down", "type": "passive" }));
    let listed = items(&engine, "R_1");
    assert_eq!(listed["items"].as_array().unwrap().len(), 3);
    let saved = engine.save().unwrap();
    assert_eq!(saved, vec![path.with_file_name("Lib.kicad_sym")]);
    let text = std::fs::read_to_string(&saved[0]).unwrap();
    assert!(text.contains("(symbol \"R_1\""), "{text}");
    assert!(text.contains("(symbol \"R_1_1_1\""), "{text}");
    assert!(text.contains("(symbol \"R_1_0_1\""), "{text}");
    let reread = Engine::open(&path).unwrap();
    assert_eq!(crate::sch::write_symbol_lib(&reread.design().library_view("Lib").unwrap()), text);
    while engine.undo().is_some() {}
    assert_eq!(lib_text(&engine), before);
}

#[test]
fn synchronized_pins_reach_every_unit_and_a_delete_takes_them_again() {
    let mut engine = Engine::open(&project("sync")).unwrap();
    new_symbol(&mut engine, "U", 3);
    apply(&mut engine, "lib_pin.add", json!({ "library": "Lib", "symbol": "U", "at": [0, 0], "number": "1", "name": "A" }));
    let listed = items(&engine, "U");
    let pins = listed["items"].as_array().unwrap();
    let numbers: Vec<&str> = pins.iter().map(|pin| pin["number"].as_str().unwrap()).collect();
    assert_eq!(numbers, ["1-UB", "1-UC", "1"]);
    let id = pins[2]["id"].as_str().unwrap();
    apply(&mut engine, "lib_pin.set", json!({ "library": "Lib", "symbol": "U", "id": id, "orientation": "left", "length": 5080000 }));
    let design = engine.design();
    let lib = design.lib(design.library("Lib").unwrap());
    for item in &lib.symbol("U").unwrap().items {
        let LibItem::Pin(pin) = item else { continue };
        assert_eq!(pin.orientation, PinOrientation::Left);
        assert_eq!(pin.length, 50800);
    }
    apply(&mut engine, "lib_item.delete", json!({ "library": "Lib", "symbol": "U", "ids": [id] }));
    assert!(items(&engine, "U")["items"].as_array().unwrap().is_empty());
}

#[test]
fn rename_duplicate_and_delete_follow_the_derived_symbols() {
    let mut engine = Engine::open(&project("derive")).unwrap();
    new_symbol(&mut engine, "Base", 1);
    apply(&mut engine, "lib_symbol.create", json!({ "library": "Lib", "name": "Child", "parent": "Base" }));
    apply(&mut engine, "lib_symbol.rename", json!({ "library": "Lib", "symbol": "Base", "new_name": "Root" }));
    let text = lib_text(&engine);
    assert!(text.contains("(extends \"Root\")"), "{text}");
    apply(&mut engine, "lib_symbol.duplicate", json!({ "library": "Lib", "symbol": "Child" }));
    assert!(lib_text(&engine).contains("(symbol \"Child_1\""));
    let refused = engine.apply_batch(&[call("lib_symbol.create", json!({ "library": "Lib", "name": "root" }))]);
    assert!(refused.is_err());
    apply(&mut engine, "lib_symbol.delete", json!({ "library": "Lib", "symbol": "Root" }));
    let design = engine.design();
    assert!(design.lib(design.library("Lib").unwrap()).symbols.is_empty());
}

#[test]
fn a_pasted_symbol_takes_a_free_name_and_flatten_removes_the_parent() {
    let mut engine = Engine::open(&project("paste")).unwrap();
    new_symbol(&mut engine, "Base", 1);
    apply(&mut engine, "lib_pin.add", json!({ "library": "Lib", "symbol": "Base", "at": [0, 0], "number": "1" }));
    apply(&mut engine, "lib_symbol.create", json!({ "library": "Lib", "name": "Child", "parent": "Base" }));
    let copied = engine.query("lib_symbol.text", &json!({ "library": "Lib", "symbol": "Child" })).unwrap();
    apply(&mut engine, "lib_symbol.add", json!({ "library": "Lib", "text": copied["text"] }));
    apply(&mut engine, "lib_symbol.flatten", json!({ "library": "Lib", "symbol": "Child" }));
    let design = engine.design();
    let lib = design.lib(design.library("Lib").unwrap());
    let pasted = lib.symbol("Child_1").unwrap();
    assert!(!pasted.is_derived);
    assert_eq!(pasted.items.len(), 1);
    assert!(!lib.symbol("Child").unwrap().is_derived);
}

#[test]
fn a_new_library_is_written_with_its_table_row_at_the_save() {
    let path = project("create");
    let mut engine = Engine::open(&path).unwrap();
    apply(&mut engine, "symbol_library.create", json!({ "path": "libs/New.kicad_sym" }));
    std::fs::create_dir_all(path.with_file_name("libs")).unwrap();
    apply(&mut engine, "lib_symbol.create", json!({ "library": "New", "name": "X" }));
    engine.save().unwrap();
    assert!(path.with_file_name("libs").join("New.kicad_sym").is_file());
    let table = std::fs::read_to_string(path.with_file_name("sym-lib-table")).unwrap();
    assert!(table.contains("(name \"New\")") && table.contains("${KIPRJMOD}/libs/New.kicad_sym"), "{table}");
    let reopened = Engine::open(&path).unwrap();
    assert!(reopened.query("lib_symbol.items", &json!({ "library": "New", "symbol": "X" })).is_ok());
}

#[test]
fn rotate_and_mirror_turn_pins_about_the_half_grid_centre() {
    let mut engine = Engine::open(&project("turn")).unwrap();
    new_symbol(&mut engine, "U", 1);
    apply(&mut engine, "lib_pin.add", json!({ "library": "Lib", "symbol": "U", "at": [-2540000, 0], "number": "1" }));
    apply(&mut engine, "lib_pin.add", json!({ "library": "Lib", "symbol": "U", "at": [2540000, 0], "number": "2", "orientation": "left" }));
    let listed = items(&engine, "U");
    let ids: Vec<Value> = listed["items"].as_array().unwrap().iter().map(|item| item["id"].clone()).collect();
    apply(&mut engine, "lib_item.rotate", json!({ "library": "Lib", "symbol": "U", "ids": ids }));
    let after = items(&engine, "U");
    assert_eq!(after["items"][0]["orientation"], "up");
    assert_eq!(after["items"][1]["orientation"], "down");
    assert_eq!(after["items"][0]["at"][0], after["items"][1]["at"][0]);
    apply(&mut engine, "lib_item.mirror", json!({ "library": "Lib", "symbol": "U", "ids": [ids[0]], "flip": "top_bottom" }));
    assert_eq!(items(&engine, "U")["items"][0]["orientation"], "down");
    assert_eq!(items(&engine, "U")["items"][0]["at"], after["items"][0]["at"]);
}
