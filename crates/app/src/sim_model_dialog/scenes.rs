use std::collections::HashSet;

use kelvin_engine::sch::screen::SchItem;
use serde_json::json;

use crate::shell::{State, View};

fn open_on(s: &mut State, reference: &str) {
    s.set_view(View::Schematic);
    let found = {
        let Some(schematic) = s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref()) else { return };
        let Some(sheets) = s.sheets.as_ref() else { return };
        sheets.screen(schematic).items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.fields.iter().any(|field| field.name == "Reference" && field.text.text == reference) => Some(symbol.uuid),
            _ => None,
        })
    };
    let Some(id) = found else { return };
    s.set_selection(HashSet::from([id]));
    s.open_sim_model_dialog();
}

pub fn selected(s: &mut State) {
    open_on(s, "R1");
    s.close_sim_model_dialog();
}

pub fn open(s: &mut State) {
    open_on(s, "R1");
}

pub fn transistor(s: &mut State) {
    open_on(s, "Q1");
    s.sim_model_edit(json!({ "op": "choose_device", "device": "NPN" }));
}

pub fn library(s: &mut State) {
    open_on(s, "D1");
    let path = std::env::temp_dir().join("kelvin-sim-model-scene.lib");
    let _ = std::fs::write(&path, ".model DSWITCH D(Is=2.5e-9 Rs=0.5 N=1.7 Cjo=4p)\n.model DFAST D(Is=1e-14 Rs=1.2 Cjo=1p)\n.model DPOWER D(Is=8e-9 Rs=0.02 Cjo=60p)\n");
    s.sim_model_edit(json!({ "op": "set_source", "source": "library" }));
    s.sim_model_edit(json!({ "op": "set_library", "path": path.to_string_lossy() }));
    s.sim_model_edit(json!({ "op": "choose_model", "name": "DFAST" }));
}
