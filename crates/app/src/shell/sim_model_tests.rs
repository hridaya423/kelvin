use std::path::Path;

use serde_json::{Value, json};

use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn schematic() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    Some(s)
}

fn symbol_field(s: &State, reference: &str, name: &str) -> Option<String> {
    use kelvin_engine::sch::screen::SchItem;
    let design = s.engine.as_ref()?.design();
    let screen = s.sheets.as_ref()?.screen(design.schematic.as_ref()?);
    screen.items.iter().find_map(|item| match item {
        SchItem::Symbol(symbol) if symbol.fields.iter().any(|field| field.name == "Reference" && field.text.text == reference) => {
            symbol.fields.iter().find(|field| field.name == name).map(|field| field.text.text.clone())
        }
        _ => None,
    })
}

#[test]
fn the_simulation_model_editor_edits_a_parameter_and_ok_writes_it_into_the_symbol() {
    let Some(mut s) = schematic() else { return };
    crate::sim_model_dialog::scenes::open(&mut s);
    let dialog = s.sim_model_dialog.as_ref().expect("the editor opens on the selected symbol");
    assert_eq!(dialog.view["reference"], "R1");
    assert_eq!(dialog.view["source"], "builtin");
    assert_eq!(dialog.params.len(), 1, "an ideal resistor has the resistance only");
    s.sim_model_dialog.as_mut().unwrap().params[0].edit = rune::TextEdit::new("4.7k");
    s.sim_model_param_edited(0);
    assert!(s.sim_model_dialog.as_ref().unwrap().view["code"].as_str().unwrap().contains("4.7k"), "the preview follows the edit");
    s.sim_model_edit(json!({ "op": "set_stored_in_value", "on": false }));
    s.apply_sim_model_dialog();
    assert!(s.sim_model_dialog.is_none(), "OK closes the editor");
    assert_eq!(symbol_field(&s, "R1", "Sim.Params").as_deref(), Some("r=4.7k"));
    assert_eq!(symbol_field(&s, "R1", "Sim.Device").as_deref(), Some("R"));
    assert_eq!(symbol_field(&s, "R1", "Value").as_deref(), Some("10K"), "a model that is not kept in the value leaves the value");
    s.history_apply(false).expect("the write is one undo step");
    assert_eq!(symbol_field(&s, "R1", "Sim.Params"), None);
}

#[test]
fn the_simulation_model_editor_picks_a_device_a_pin_assignment_and_a_library_model() {
    let Some(mut s) = schematic() else { return };
    crate::sim_model_dialog::scenes::transistor(&mut s);
    let dialog = s.sim_model_dialog.as_ref().expect("the editor opens on Q1");
    let types: Vec<&str> = dialog.view["types"].as_array().unwrap().iter().filter_map(|model| model["description"].as_str()).collect();
    assert_eq!(types, ["VBIC", "Gummel-Poon", "HICUM level 2"]);
    assert_eq!(dialog.view["pins"].as_array().unwrap().len(), 3);
    s.sim_model_edit(json!({ "op": "set_pin", "pin": "2", "model_pin": null }));
    assert_eq!(s.sim_model_dialog.as_ref().unwrap().view["pins"][1]["model_pin"], Value::Null);
    s.close_sim_model_dialog();

    crate::sim_model_dialog::scenes::library(&mut s);
    assert_eq!(s.sim_model_dialog.as_ref().unwrap().view["library"]["models"], json!(["DSWITCH", "DFAST", "DPOWER"]));
    s.apply_sim_model_dialog();
    assert_eq!(symbol_field(&s, "D1", "Sim.Name").as_deref(), Some("DFAST"));
    assert_eq!(symbol_field(&s, "D1", "Sim.Device").as_deref(), Some("D"));
    assert!(symbol_field(&s, "D1", "Sim.Library").is_some_and(|path| path.ends_with("kelvin-sim-model-scene.lib")));
}
