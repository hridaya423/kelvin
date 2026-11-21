// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_tuning_pattern_properties.cpp (the amplitude, spacing, corner style and
// target length of the length tuning tools).

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::Value;

use super::LENGTH;
use crate::dialogs::{Control, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::palette::form::Form;

const KEEP: &str = "The value in force; the project's tuning defaults until you change it.";

static CONTROLS: [Control; 8] = [
    Control::new(ArgDef::new("override_custom_rules", ArgKind::Bool, "").default("false"), "Override custom rules", "Target"),
    Control::new(ArgDef::new("target_length", ArgKind::Integer, LENGTH), "Target length", "Target").help("The length that the pattern tunes to. It needs Override custom rules."),
    Control::new(ArgDef::new("min_amplitude", ArgKind::Integer, LENGTH), "Minimum amplitude (A)", "Pattern").help(KEEP),
    Control::new(ArgDef::new("max_amplitude", ArgKind::Integer, LENGTH), "Maximum amplitude (A)", "Pattern").help(KEEP),
    Control::new(ArgDef::new("spacing", ArgKind::Integer, LENGTH), "Spacing (s)", "Pattern").help(KEEP),
    Control::new(ArgDef::new("corner_style", ArgKind::Text, "").values(&["chamfer", "round"]), "Corner style", "Pattern").choices(&["Chamfer", "Fillet"]).help(KEEP),
    Control::new(ArgDef::new("corner_radius_percentage", ArgKind::Integer, "A percentage."), "Radius (r)", "Pattern").help(KEEP),
    Control::new(ArgDef::new("single_sided", ArgKind::Bool, "").default("false"), "Single-sided", "Pattern"),
];

pub static TUNING_SETTINGS: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Tuning Pattern Properties",
    command: "board.place_tuning_pattern",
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

fn overriding(values: &Values) -> bool {
    values.get("override_custom_rules").and_then(Value::as_bool).unwrap_or(false)
}

fn shown(values: &Values, name: &str) -> bool {
    name != "target_length" || overriding(values)
}

fn args(values: &Values, _: &Form) -> Values {
    let overriding = overriding(values);
    CONTROLS
        .iter()
        .filter(|control| overriding || control.def.name != "target_length")
        .filter_map(|control| Some((control.def.name.to_owned(), values.get(control.def.name).filter(|value| !value.is_null() && **value != Value::String(String::new()))?.clone())))
        .collect()
}

pub fn fill(form: &mut Form, current: &Value) {
    for name in ["target_length", "min_amplitude", "max_amplitude", "spacing"] {
        if let Some(nm) = current[name].as_i64() {
            form.fill_length(name, nm);
        }
    }
    if let Some(percent) = current["corner_radius_percentage"].as_i64() {
        form.fill("corner_radius_percentage", &percent.to_string());
    }
    for name in ["override_custom_rules", "single_sided"] {
        if let Some(on) = current[name].as_bool() {
            form.toggle(name, on);
        }
    }
    if let Some(style) = current["corner_style"].as_str() {
        form.choose("corner_style", style);
    }
}
