// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (ROUTER_TOOL::RouterOptions) and the dialog of
// pcbnew/router/dialog_pns_settings.cpp: the mode and the switches of the interactive router.

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::Value;

use crate::dialogs::{Control, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::palette::form::Form;

const OPTIONS: [&str; 11] = [
    "mode",
    "shove_vias",
    "jump_over_obstacles",
    "remove_loops",
    "smart_pads",
    "smooth_dragged_segments",
    "optimize_entire_dragged_track",
    "auto_posture",
    "fix_all_segments",
    "allow_drc_violations",
    "free_angle_mode",
];

const fn switch(name: &'static str, on: bool, label: &'static str, section: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Bool, "").default(if on { "true" } else { "false" }), label, section)
}

static CONTROLS: [Control; 11] = [
    Control::new(ArgDef::new("mode", ArgKind::Text, "").values(&["mark_obstacles", "shove", "walkaround"]).default("\"walkaround\""), "", "Mode")
        .choices(&["Highlight collisions", "Shove", "Walk around"])
        .help("Shove pushes the tracks that are in the way. Walk around routes past them. Highlight collisions routes through them and marks the conflicts."),
    switch("shove_vias", true, "Shove vias", "Shove"),
    switch("jump_over_obstacles", false, "Jump over obstacles", "Shove"),
    switch("allow_drc_violations", false, "Allow DRC violations", "Highlight collisions"),
    switch("free_angle_mode", false, "Free angle mode", "Highlight collisions"),
    switch("remove_loops", true, "Remove redundant tracks", "Routing"),
    switch("smart_pads", true, "Optimize pad connections", "Routing"),
    switch("smooth_dragged_segments", true, "Smooth dragged segments", "Routing"),
    switch("optimize_entire_dragged_track", false, "Optimize entire track being dragged", "Routing"),
    switch("auto_posture", true, "Pick the corner posture from the mouse", "Routing"),
    switch("fix_all_segments", true, "Fix all segments when routing", "Routing"),
];

pub static ROUTER_SETTINGS: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Interactive Router Settings",
    command: "route.set_settings",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "OK",
    buttons: &[],
    default: None,
    modeless: false,
    selection: false,
    load: no_load,
    closed: no_close,
};

fn shown(values: &Values, name: &str) -> bool {
    let mode = values.get("mode").and_then(Value::as_str).unwrap_or("walkaround");
    match name {
        "shove_vias" | "jump_over_obstacles" => mode == "shove",
        "allow_drc_violations" | "free_angle_mode" => mode == "mark_obstacles",
        _ => true,
    }
}

fn args(values: &Values, _: &Form) -> Values {
    CONTROLS.iter().filter_map(|control| Some((control.def.name.to_owned(), values.get(control.def.name)?.clone()))).collect()
}

pub fn fill(form: &mut Form, current: &Value) {
    for name in OPTIONS {
        match &current[*name] {
            Value::Bool(on) => form.toggle(name, *on),
            Value::String(value) => form.choose(name, value),
            _ => {}
        }
    }
}
