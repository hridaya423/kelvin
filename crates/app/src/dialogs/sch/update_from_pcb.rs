// Port of KiCad 10.0.8 eeschema/dialogs/dialog_update_from_pcb.cpp (DIALOG_UPDATE_FROM_PCB: the options, the dry run, the update, the report).

use kelvin_engine::core::{ArgDef, ArgKind, Call};
use serde_json::Value;

use crate::dialogs::{Button, Control, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{self, Form};

static CONTROLS: [Control; 7] = [
    Control::new(ArgDef::new("relink_footprints", ArgKind::Bool, "").default("false"), "Re-link footprints to schematic symbols based on their reference designators", "Options"),
    Control::new(ArgDef::new("references", ArgKind::Bool, "").default("true"), "Reference designators", "Update Symbols"),
    Control::new(ArgDef::new("footprints", ArgKind::Bool, "").default("true"), "Footprint assignments", "Update Symbols"),
    Control::new(ArgDef::new("values", ArgKind::Bool, "").default("true"), "Values", "Update Symbols"),
    Control::new(ArgDef::new("net_names", ArgKind::Bool, "").default("true"), "Net names", "Update Symbols"),
    Control::new(ArgDef::new("attributes", ArgKind::Bool, "").default("true"), "Attributes", "Update Symbols"),
    Control::new(ArgDef::new("other_fields", ArgKind::Bool, "").default("true"), "Other fields", "Update Symbols"),
];

static BUTTONS: [Button; 1] = [Button { label: "Perform dry run", press: dry_run }];

pub static UPDATE_FROM_PCB: Dialog = Dialog {
    report: "Changes to Be Applied",
    idle: "Perform dry run reports what Update Schematic would do. Update Schematic makes the changes.",
    title: "Update Schematic from PCB",
    command: "schematic.update_from_board",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Update Schematic",
    buttons: &BUTTONS,
    default: None,
    modeless: true,
    selection: false,
    load: no_load,
    closed: no_close,
};

fn args(values: &Values, _: &Form) -> Values {
    values.clone()
}

fn dry_run(s: &mut State) {
    let Some(form) = s.palette.form.as_ref() else { return };
    let mut args = form.values();
    args.insert("dry_run".into(), Value::Bool(true));
    let result = s.engine_apply(Call { command: "schematic.update_from_board".into(), args: Value::Object(args) });
    if let Err(error) = result {
        s.toast("Not done", error, false);
        return;
    }
    form::record_messages(s);
    form::check(s);
}
