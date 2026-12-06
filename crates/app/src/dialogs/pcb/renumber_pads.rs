// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_enum_pads.cpp (the prefix, the first number and the step of the pad numbering tool).

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::Value;

use crate::dialogs::{Control, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::palette::form::Form;

static CONTROLS: [Control; 3] = [
    Control::new(ArgDef::new("prefix", ArgKind::Text, "The text before each number.").default("\"\""), "Pad name prefix", "Numbering").help("Pad names are restricted to 4 characters (including number)."),
    Control::new(ArgDef::new("start", ArgKind::Integer, "The first number.").default("1"), "First pad number", "Numbering"),
    Control::new(ArgDef::new("step", ArgKind::Integer, "The increment.").default("1"), "Numbering step", "Numbering"),
];

pub static RENUMBER_PADS: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Pad Enumeration Settings",
    command: "footprint.renumber_pads",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Renumber",
    buttons: &[],
    default: None,
    modeless: false,
    selection: false,
    load: no_load,
    closed: no_close,
};

fn args(values: &Values, _: &Form) -> Values {
    let mut args = Values::new();
    for name in ["prefix", "start", "step"] {
        if let Some(value) = values.get(name).filter(|value| !value.is_null() && *value != &Value::String(String::new())) {
            args.insert(name.to_owned(), value.clone());
        }
    }
    args
}
