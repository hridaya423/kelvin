// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_cleanup_tracks_and_vias.cpp (the Cleanup Tracks and Vias dialog of the board editor, with its preview of the changes).

use kelvin_engine::core::{ArgDef, ArgKind, Call};
use serde_json::Value;

use crate::dialogs::{Button, Control, Dialog, Picker, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{self, Form};

const fn action(name: &'static str, label: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Bool, "").default("true"), label, "Actions")
}

static CONTROLS: [Control; 11] = [
    Control::new(ArgDef::new("refill_zones", ArgKind::Bool, "").default("false"), "Refill zones before and after cleanup", "Actions"),
    action("remove_shorting", "Delete tracks connecting different nets"),
    action("redundant_vias", "Delete redundant vias"),
    action("dangling_vias", "Delete vias connected on only one layer"),
    action("merge_collinear", "Merge co-linear tracks"),
    action("dangling_tracks", "Delete tracks unconnected at one end"),
    action("tracks_in_pads", "Delete tracks fully inside pads"),
    Control::new(ArgDef::new("net", ArgKind::Text, ""), "Filter items by net", "Filter Items").help("Type to narrow the list.").picker(Picker::Net("Any net")),
    Control::new(ArgDef::new("netclass", ArgKind::Text, ""), "Filter items by net class", "Filter Items").picker(Picker::NetClass("Any net class")),
    Control::new(ArgDef::new("layer", ArgKind::Text, ""), "Filter items by layer", "Filter Items").picker(Picker::Copper("Any layer")),
    Control::new(ArgDef::new("selected_only", ArgKind::Bool, "").default("false"), "Selected items only", "Filter Items"),
];

static BUTTONS: [Button; 1] = [Button { label: "Preview changes", press: preview }];

pub static CLEANUP_TRACKS_AND_VIAS: Dialog = Dialog {
    report: "Changes to apply",
    idle: "Preview changes lists what Update PCB would do. Update PCB makes the changes. Locked items stay.",
    title: "Cleanup Tracks and Vias",
    command: "board.cleanup_tracks_and_vias",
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

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    for control in &CONTROLS {
        let Some(value) = values.get(control.def.name).filter(|value| !value.is_null() && value.as_str() != Some("")) else { continue };
        args.insert(control.def.name.to_owned(), value.clone());
    }
    if values.get("selected_only") == Some(&Value::Bool(true)) {
        args.insert("selection".into(), serde_json::json!(form.ids));
    }
    args
}

fn preview(s: &mut State) {
    let Some(form) = s.palette.form.as_ref() else { return };
    let mut args = args(&form.values(), form);
    args.insert("dry_run".into(), Value::Bool(true));
    if let Err(error) = s.engine_apply(Call { command: "board.cleanup_tracks_and_vias".into(), args: Value::Object(args) }) {
        s.toast("Not done", error, false);
        return;
    }
    form::record_messages(s);
    if let Some(form) = s.palette.form.as_mut().filter(|form| form.messages.is_empty()) {
        form.messages.push(("info".into(), "Nothing to clean up with these options.".into()));
    }
    form::check(s);
}
