// Port of KiCad 10.0.8 common/dialogs/dialog_multi_unit_entry.cpp (WX_MULTI_ENTRY_DIALOG) with the two entries of GetDogboneParams in pcbnew/tools/edit_tool.cpp.

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::json;

use super::LENGTH;
use crate::dialogs::{Control, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::palette::form::Form;

static CONTROLS: [Control; 2] = [
    Control::new(ArgDef::new("radius", ArgKind::Integer, LENGTH).default("1000000"), "Arc radius", ""),
    Control::new(ArgDef::new("add_slots", ArgKind::Bool, "").default("true"), "Add slots in acute corners", "")
        .help("Add slots in acute corners to allow access to a cutter of the given radius"),
];

pub static DOGBONE_CORNERS: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Dogbone Corner Settings",
    command: "board_item.dogbone_corners",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Add dogbones",
    buttons: &[],
    default: None,
    modeless: false,
    selection: true,
    load: no_load,
    closed: no_close,
};

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    args.insert("ids".into(), json!(form.ids));
    for name in ["radius", "add_slots"] {
        if let Some(value) = values.get(name) {
            args.insert(name.to_owned(), value.clone());
        }
    }
    args
}
