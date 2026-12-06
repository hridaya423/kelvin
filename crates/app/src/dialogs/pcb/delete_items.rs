// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_global_deletion.cpp (Delete Items of the board editor).

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::Value;

use crate::dialogs::{Control, Dialog, Picker, Values, no_check, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::Form;

const fn kind(name: &'static str, label: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Bool, "").default("false"), label, "Items to Delete")
}

const fn filter(name: &'static str, default: &'static str, label: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Bool, "").default(default), label, "Filter Settings")
}

static CONTROLS: [Control; 19] = [
    kind("zones", "Zones"),
    kind("text", "Text"),
    kind("board_edges", "Board outlines"),
    kind("graphics", "Graphics"),
    kind("footprints", "Footprints"),
    kind("tracks", "Tracks and vias"),
    kind("teardrops", "Teardrops"),
    kind("markers", "Markers"),
    kind("all", "Clear board"),
    filter("locked_graphics", "false", "Locked graphics"),
    filter("unlocked_graphics", "true", "Unlocked graphics"),
    filter("locked_footprints", "false", "Locked footprints"),
    filter("unlocked_footprints", "true", "Unlocked footprints"),
    filter("locked_tracks", "false", "Locked tracks"),
    filter("unlocked_tracks", "true", "Unlocked tracks"),
    filter("locked_vias", "false", "Locked vias"),
    filter("unlocked_vias", "true", "Unlocked vias"),
    Control::new(ArgDef::new("layer_scope", ArgKind::Text, "").values(&["all", "current"]).default("\"all\""), "Layers", "Layers").choices(&["All layers", "Current layer only"]),
    Control::new(ArgDef::new("layer", ArgKind::Text, ""), "Layer", "Layers").picker(Picker::Layer("No layer")),
];

pub static DELETE_ITEMS: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Delete Items",
    command: "board.delete_items",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Delete",
    buttons: &[],
    default: None,
    modeless: false,
    selection: false,
    load,
    closed: no_close,
};

fn on(values: &Values, name: &str) -> bool {
    values.get(name) == Some(&Value::Bool(true))
}

fn shown(values: &Values, name: &str) -> bool {
    match name {
        "layer" => values.get("layer_scope").and_then(Value::as_str) == Some("current"),
        "locked_graphics" | "unlocked_graphics" => on(values, "graphics") || on(values, "board_edges"),
        "locked_footprints" | "unlocked_footprints" => on(values, "footprints"),
        "locked_tracks" | "unlocked_tracks" | "locked_vias" | "unlocked_vias" => on(values, "tracks"),
        _ => true,
    }
}

fn load(s: &State, form: &mut Form) {
    if let Some(layer) = s.doc.layer(s.doc.active_layer) {
        form.fill("layer", &layer.name);
    }
}

fn args(values: &Values, _: &Form) -> Values {
    let mut args = Values::new();
    for control in CONTROLS.iter().map(|control| control.def.name).filter(|name| !matches!(*name, "layer_scope" | "layer" | "markers")) {
        if let Some(value) = values.get(control) {
            args.insert(control.to_owned(), value.clone());
        }
    }
    if values.get("layer_scope").and_then(Value::as_str) == Some("current")
        && let Some(layer) = values.get("layer").filter(|layer| layer.as_str().is_some_and(|name| !name.is_empty()))
    {
        args.insert("layer".into(), layer.clone());
    }
    args
}
