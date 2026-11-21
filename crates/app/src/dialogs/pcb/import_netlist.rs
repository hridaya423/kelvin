// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_import_netlist.cpp (DIALOG_IMPORT_NETLIST: the netlist file, the way footprints match symbols, the options, Load and Test Netlist as the dry run, Update PCB as the import, the report).

use kelvin_engine::core::{ArgDef, ArgKind, Call};
use serde_json::Value;

use crate::dialogs::{Button, Control, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{self, Form};

const MATCHES: [&str; 2] = ["timestamp", "reference"];

static CONTROLS: [Control; 6] = [
    Control::new(ArgDef::new("netlist", ArgKind::Text, "The path of the netlist file.").required(), "Netlist file", "")
        .help("A netlist in the KiCad or the legacy format."),
    Control::new(ArgDef::new("match", ArgKind::Text, "How footprints match symbols.").values(&MATCHES).default("\"timestamp\""), "Match footprints by", "Options")
        .choices(&["Unique IDs of symbols (timestamps)", "Reference designators"])
        .help("A footprint keeps its symbol through the unique ID. Use the reference designator to link footprints that have no symbol link."),
    Control::new(ArgDef::new("replace_footprints", ArgKind::Bool, "").default("true"), "Replace footprints with those specified by symbols", "Options"),
    Control::new(ArgDef::new("delete_extra_footprints", ArgKind::Bool, "").default("false"), "Delete footprints with no symbols", "Options"),
    Control::new(ArgDef::new("transfer_groups", ArgKind::Bool, "").default("false"), "Group footprints based on symbol group", "Options"),
    Control::new(ArgDef::new("override_locks", ArgKind::Bool, "").default("false"), "Override locks", "Options"),
];

static BUTTONS: [Button; 1] = [Button { label: "Load and Test Netlist", press: dry_run }];

pub static IMPORT_NETLIST: Dialog = Dialog {
    report: "Changes to apply:",
    idle: "Load and Test Netlist reports what the import would do. Update PCB makes the changes.",
    title: "Import Netlist",
    command: "board.import_netlist",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Update PCB",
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
    if let Err(error) = s.engine_apply(Call { command: "board.import_netlist".into(), args: Value::Object(args) }) {
        s.toast("Not done", error, false);
        return;
    }
    form::record_messages(s);
    form::check(s);
}
