use serde_json::{Value, json};

use crate::sch::screen::SchItem;

use super::{Call, Engine};

const ROOT: &str = "dddddddd-0000-4000-8000-0000000000ff";
const R1: &str = "dddddddd-0000-4000-8000-000000000001";
const Q1: &str = "dddddddd-0000-4000-8000-000000000002";
const FONT: &str = "(effects (font (size 1.27 1.27)))";

fn lib_symbol(name: &str, prefix: &str, pins: usize) -> String {
    let pins: String = [(0.0, 3.81, 270), (0.0, -3.81, 90), (2.54, 0.0, 180)][..pins]
        .iter()
        .enumerate()
        .map(|(i, (x, y, angle))| format!("(pin passive line (at {x} {y} {angle}) (length 1.27) (name \"P{}\" {FONT}) (number \"{}\" {FONT}))", i + 1, i + 1))
        .collect();
    format!(
        "(symbol \"Lib:{name}\" (exclude_from_sim no) (in_bom yes) (on_board yes) \
         (property \"Reference\" \"{prefix}\" (at 2.032 0 90) {FONT}) (property \"Value\" \"{name}\" (at 0 0 90) {FONT}) \
         (symbol \"{name}_1_1\" {pins}))"
    )
}

fn symbol(lib: &str, id: &str, reference: &str, value: &str, x: f64, sim: &[(&str, &str)]) -> String {
    let sim: String = sim.iter().map(|(name, text)| format!("(property \"{name}\" \"{text}\" (at {x} 25.4 0) (hide yes) {FONT})")).collect();
    format!(
        "(symbol (lib_id \"Lib:{lib}\") (at {x} 25.4 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) \
         (uuid \"{id}\") (property \"Reference\" \"{reference}\" (at {x} 25.4 0) {FONT}) \
         (property \"Value\" \"{value}\" (at {x} 25.4 0) {FONT}) {sim} \
         (instances (project \"t\" (path \"/{ROOT}\" (reference \"{reference}\") (unit 1)))))"
    )
}

fn engine(name: &str) -> (Engine, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("kelvin-sim-model-editor-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("t.kicad_sch");
    let items = [symbol("R", R1, "R1", "1k", 25.4, &[]), symbol("Q", Q1, "Q1", "Q", 50.8, &[])];
    std::fs::write(
        &file,
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{ROOT}\") \
             (paper \"A4\") (lib_symbols {} {}) {} (embedded_fonts no))\n",
            lib_symbol("R", "R", 2),
            lib_symbol("Q", "Q", 3),
            items.join(" ")
        ),
    )
    .unwrap();
    (Engine::open(&file).unwrap(), dir)
}

fn edit(engine: &Engine, id: &str, session: &Value, edit: Value) -> Value {
    let args = json!({ "id": id, "session": session, "edit": edit });
    engine.query("sim.model_editor", &args).unwrap()
}

fn open(engine: &Engine, id: &str) -> Value {
    engine.query("sim.model_editor", &json!({ "id": id })).unwrap()
}

fn field(session: &Value, name: &str) -> Option<String> {
    session["fields"].as_array().unwrap().iter().find(|field| field["name"] == name).map(|field| field["text"].as_str().unwrap().to_string())
}

fn symbol_fields(engine: &Engine, id: &str) -> Vec<(String, String, bool)> {
    let design = engine.design();
    let doc = design.documents()[0];
    design
        .screen(doc)
        .items
        .iter()
        .find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid.to_string() == id => {
                Some(symbol.fields.iter().map(|field| (field.name.clone(), field.text.text.clone(), field.text.visible)).collect())
            }
            _ => None,
        })
        .unwrap()
}

fn group_param(view: &Value, name: &str) -> Value {
    view["groups"].as_array().unwrap().iter().flat_map(|group| group["params"].as_array().unwrap().iter()).find(|param| param["name"] == name).cloned().unwrap_or(Value::Null)
}

#[test]
fn a_passive_symbol_opens_as_the_model_that_its_value_infers() {
    let (engine, _) = engine("open");
    let opened = open(&engine, R1);
    let view = &opened["view"];
    assert_eq!(view["source"], "builtin");
    assert_eq!(view["stored_in_value"], true);
    assert_eq!(view["store_enabled"], true);
    let selected: Vec<&str> = view["devices"].as_array().unwrap().iter().filter(|device| device["selected"] == true).map(|device| device["device"].as_str().unwrap()).collect();
    assert_eq!(selected, ["R"]);
    assert_eq!(group_param(view, "r")["value"], "1k");
    assert_eq!(view["pins"].as_array().unwrap().len(), 2);
    assert_eq!(view["pins"][0]["label"], "1 (\"P1\")");
    assert_eq!(view["devices"][0]["description"], "None");
    assert_eq!(view["pins"][0]["model_pin"], 0);
    assert_eq!(view["model_pins"], json!(["1 (\"+\")", "2 (\"-\")"]));
    assert!(view["code"].as_str().unwrap().contains("1k"), "{}", view["code"]);
    assert_eq!(field(&opened["session"], "Value").as_deref(), Some("1k"));
}

#[test]
fn an_edit_changes_the_working_state_and_ok_writes_it_into_the_symbol() {
    let (mut engine, _) = engine("apply");
    let opened = open(&engine, R1);
    let changed = edit(&engine, R1, &opened["session"], json!({ "op": "set_param", "name": "r", "value": "4.7k" }));
    assert_eq!(group_param(&changed["view"], "r")["value"], "4.7k");
    let unstored = edit(&engine, R1, &changed["session"], json!({ "op": "set_stored_in_value", "on": false }));
    assert_eq!(unstored["view"]["stored_in_value"], false);
    assert_eq!(field(&unstored["session"], "Sim.Params").as_deref(), Some("r=4.7k"));
    let call = Call { command: "sim.set_model".to_string(), args: json!({ "id": R1, "session": unstored["session"] }) };
    engine.apply_batch(&[call]).unwrap();
    let fields = symbol_fields(&engine, R1);
    let text = |name: &str| fields.iter().find(|(field, _, _)| field == name).map(|(_, text, visible)| (text.clone(), *visible));
    assert_eq!(text("Sim.Params"), Some(("r=4.7k".to_string(), false)));
    assert_eq!(text("Sim.Device"), Some(("R".to_string(), false)));
    assert_eq!(text("Value"), Some(("1k".to_string(), true)));
    engine.undo().unwrap();
    assert!(symbol_fields(&engine, R1).iter().all(|(name, _, _)| name != "Sim.Params"));
}

#[test]
fn a_device_and_a_type_pick_a_new_model_and_a_pin_moves_to_another_model_pin() {
    let (engine, _) = engine("device");
    let opened = open(&engine, Q1);
    let device = edit(&engine, Q1, &opened["session"], json!({ "op": "choose_device", "device": "NPN" }));
    assert_eq!(device["view"]["source"], "builtin");
    assert_eq!(field(&device["session"], "Sim.Device").as_deref(), Some("NPN"));
    let types: Vec<&str> = device["view"]["types"].as_array().unwrap().iter().map(|model| model["description"].as_str().unwrap()).collect();
    assert!(types.contains(&"Gummel-Poon") && types.contains(&"VBIC"), "{types:?}");
    let vbic = device["view"]["types"].as_array().unwrap().iter().find(|model| model["description"] == "VBIC").unwrap()["index"].clone();
    let picked = edit(&engine, Q1, &device["session"], json!({ "op": "choose_type", "type": vbic }));
    assert_eq!(field(&picked["session"], "Sim.Type").as_deref(), Some("VBIC"));
    assert!(picked["view"]["model_pins"].as_array().unwrap().len() >= 3);
    let swapped = edit(&engine, Q1, &picked["session"], json!({ "op": "set_pin", "pin": "1", "model_pin": 1 }));
    assert_eq!(swapped["view"]["pins"][0]["model_pin"], 1);
    assert_eq!(swapped["view"]["pins"][1]["model_pin"], Value::Null);
    let pins = field(&swapped["session"], "Sim.Pins").unwrap();
    assert!(pins.starts_with("1="), "{pins}");
    let unassigned = edit(&engine, Q1, &swapped["session"], json!({ "op": "set_pin", "pin": "1", "model_pin": null }));
    assert_eq!(unassigned["view"]["pins"][0]["model_pin"], Value::Null);
}

#[test]
fn a_library_gives_its_models_and_a_chosen_model_fills_the_name_and_the_library_fields() {
    let (engine, dir) = engine("library");
    let library = dir.join("diodes.lib");
    std::fs::write(&library, ".model DMOD D(Is=1e-14 Rs=2)\n.model DFAST D(Is=2e-14)\n").unwrap();
    let path = library.to_string_lossy().replace('\\', "/");
    let opened = open(&engine, R1);
    let source = edit(&engine, R1, &opened["session"], json!({ "op": "set_source", "source": "library" }));
    assert_eq!(source["view"]["source"], "library");
    let loaded = edit(&engine, R1, &source["session"], json!({ "op": "set_library", "path": path }));
    assert_eq!(loaded["view"]["library"]["models"], json!(["DMOD", "DFAST"]));
    let chosen = edit(&engine, R1, &loaded["session"], json!({ "op": "choose_model", "name": "DFAST" }));
    assert_eq!(field(&chosen["session"], "Sim.Name").as_deref(), Some("DFAST"));
    assert_eq!(field(&chosen["session"], "Sim.Library").as_deref(), Some(path.as_str()));
    assert_eq!(field(&chosen["session"], "Sim.Device").as_deref(), Some("D"));
    assert_eq!(chosen["view"]["library"]["model"], "DFAST");
    assert_eq!(chosen["view"]["message"], "");
}

#[test]
fn an_unknown_parameter_and_an_unknown_op_are_reported() {
    let (engine, _) = engine("errors");
    let opened = open(&engine, R1);
    let bad = edit(&engine, R1, &opened["session"], json!({ "op": "set_param", "name": "nothing", "value": "1" }));
    assert_eq!(bad["view"]["message"], "Unknown simulation model parameter 'nothing'");
    assert_eq!(bad["session"], opened["session"]);
    let args = json!({ "id": R1, "session": opened["session"], "edit": { "op": "spin" } });
    assert!(engine.query("sim.model_editor", &args).is_err());
}
