// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_push_pad_properties.cpp (the footprint editor's "Change Pads on Current Footprint").

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::json;

use crate::dialogs::{Control, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::palette::form::Form;

static CONTROLS: [Control; 4] = [
    Control::new(ArgDef::new("same_shape", ArgKind::Bool, "").default("true"), "Do not modify pads having a different shape", "Options"),
    Control::new(ArgDef::new("same_layers", ArgKind::Bool, "").default("true"), "Do not modify pads having different layers", "Options"),
    Control::new(ArgDef::new("same_orientation", ArgKind::Bool, "").default("true"), "Do not modify pads having a different orientation", "Options"),
    Control::new(ArgDef::new("same_type", ArgKind::Bool, "").default("true"), "Do not modify pads having a different type", "Options"),
];

pub static PUSH_PAD: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Push Pad Properties",
    command: "footprint.push_pad_settings",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Change Pads on Current Footprint",
    buttons: &[],
    default: None,
    modeless: false,
    selection: true,
    load: no_load,
    closed: no_close,
};

fn args(values: &Values, form: &Form) -> Values {
    let mut args = values.clone();
    args.insert("id".into(), json!(form.ids.first()));
    args
}
