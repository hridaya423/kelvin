use serde_json::json;

use super::State;

use crate::test_ref::pic_schematic as schematic;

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
    fn the_simulation_model_editor_applies_a_parameter() {
        let label = "the_simulation_model_editor_edits_a_parameter_and_ok_writes_it_into_the_symbol";
    let mut s = schematic();
    crate::sim_model_dialog::scenes::open(&mut s);
    let dialog = s.sim_model_dialog.as_ref().expect("the editor opens on the selected symbol");
    assert_eq!(dialog.view["reference"], "R1", "{label}");
    assert_eq!(dialog.view["source"], "builtin", "{label}");
    assert_eq!(dialog.params.len(), 1, "{label}: an ideal resistor has the resistance only");
    s.sim_model_dialog.as_mut().unwrap().params[0].edit = rune::TextEdit::new("4.7k");
    s.sim_model_param_edited(0);
    assert!(s.sim_model_dialog.as_ref().unwrap().view["code"].as_str().unwrap().contains("4.7k"), "{label}: the preview follows the edit");
    s.sim_model_edit(json!({ "op": "set_stored_in_value", "on": false }));
    s.apply_sim_model_dialog();
    assert!(s.sim_model_dialog.is_none(), "{label}: OK closes the editor");
    assert_eq!(symbol_field(&s, "R1", "Sim.Params").as_deref(), Some("r=4.7k"), "{label}");
    assert_eq!(symbol_field(&s, "R1", "Sim.Device").as_deref(), Some("R"), "{label}");
    assert_eq!(symbol_field(&s, "R1", "Value").as_deref(), Some("10K"), "{label}: a model that is not kept in the value leaves the value");
    s.history_apply(false).expect("the write is one undo step");
    assert_eq!(symbol_field(&s, "R1", "Sim.Params"), None, "{label}");
        let label = "the_simulation_model_editor_evaluates_an_expression_in_a_parameter_when_ok_is_pressed";
    let mut s = schematic();
    crate::sim_model_dialog::scenes::open(&mut s);
    s.sim_model_dialog.as_mut().unwrap().params[0].edit = rune::TextEdit::new("2200+500");
    s.sim_model_param_edited(0);
    s.sim_model_edit(json!({ "op": "set_stored_in_value", "on": false }));
    s.apply_sim_model_dialog();
    assert_eq!(symbol_field(&s, "R1", "Sim.Params").as_deref(), Some("r=2.7k"), "{label}");
    }

#[test]
fn the_simulation_model_editor_embeds_a_library_file_in_the_schematic() {
    let mut s = schematic();
    crate::sim_model_dialog::scenes::embedded(&mut s);
    let dialog = s.sim_model_dialog.as_ref().expect("the editor opens on D1");
    assert!(dialog.embed);
    assert_eq!(dialog.view["library"]["path"], "kicad-embed://kelvin-sim-model-embed.lib");
    assert_eq!(dialog.view["library"]["models"], json!(["DSWITCH", "DFAST"]));
    s.apply_sim_model_dialog();
    assert_eq!(symbol_field(&s, "D1", "Sim.Library").as_deref(), Some("kicad-embed://kelvin-sim-model-embed.lib"));
    assert!(s.engine.as_ref().unwrap().design().schematic().embedded_files.0.contains_key("kelvin-sim-model-embed.lib"));
}
