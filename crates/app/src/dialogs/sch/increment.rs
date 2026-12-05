// Port of KiCad 10.0.8 eeschema/dialogs/dialog_increment_annotations_base.cpp as SCH_EDITOR_CONTROL::IncrementAnnotations
// (eeschema/tools/sch_editor_control.cpp) shows it.

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::json;

use super::{current_sheet, text};
use crate::dialogs::{Control, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::palette::form::Form;

static CONTROLS: [Control; 3] = [
    Control::new(ArgDef::new("first", ArgKind::Text, "").required(), "Start reference designator", "")
        .help("The symbol name in library and also the default\nsymbol value when loaded in the schematic."),
    Control::new(ArgDef::new("increment", ArgKind::Integer, "").default("1"), "Increment by", ""),
    Control::new(ArgDef::new("sheets", ArgKind::Text, "").values(&["current", "all"]).default("\"current\""), "Scope", "")
        .choices(&["Current sheet only", "All sheets"]),
];

pub static INCREMENT: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Increment Annotations From",
    command: "annotation.increment",
    controls: &CONTROLS,
    args,
    renamed: &[("all_sheets", "sheets"), ("document", "sheets"), ("page", "sheets")],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Increment",
    buttons: &[],
    default: None,
    modeless: false,
    selection: false,
    load: no_load,
    closed: no_close,
};

fn args(values: &Values, form: &Form) -> Values {
    let all_sheets = text(values, "sheets") == "all";
    let mut args = Values::new();
    for name in ["first", "increment"] {
        if let Some(value) = values.get(name) {
            args.insert(name.into(), value.clone());
        }
    }
    args.insert("all_sheets".into(), json!(all_sheets));
    if !all_sheets {
        current_sheet(&mut args, form);
    }
    args
}
