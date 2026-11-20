// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_cleanup_graphics.cpp (the Cleanup Graphics dialog of the board editor, with its preview of the changes).

use kelvin_engine::core::{ArgDef, ArgKind, Call};
use serde_json::Value;

use super::LENGTH;
use crate::dialogs::{Button, Control, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{self, Form};

static CONTROLS: [Control; 4] = [
    Control::new(ArgDef::new("merge_rects", ArgKind::Bool, "").default("false"), "Merge lines into rectangles", "Options"),
    Control::new(ArgDef::new("delete_redundant", ArgKind::Bool, "").default("false"), "Delete redundant graphics", "Options"),
    Control::new(ArgDef::new("fix_board_outlines", ArgKind::Bool, "").default("false"), "Fix discontinuities in board outlines", "Options")
        .help("Joins the end points of the board outline shapes that lie within the tolerance. The preview does not show this change."),
    Control::new(ArgDef::new("tolerance", ArgKind::Integer, LENGTH).default("2000000"), "Tolerance", "Options"),
];

static BUTTONS: [Button; 1] = [Button { label: "Preview changes", press: preview }];

pub static CLEANUP_GRAPHICS: Dialog = Dialog {
    report: "Changes to apply:",
    idle: "Preview changes lists what Update PCB would do. Update PCB makes the changes.",
    title: "Cleanup Graphics",
    command: "board.cleanup_graphics",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |values, name| name != "tolerance" || values.get("fix_board_outlines") == Some(&Value::Bool(true)),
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

fn preview(s: &mut State) {
    let Some(form) = s.palette.form.as_ref() else { return };
    let mut args = form.values();
    args.insert("dry_run".into(), Value::Bool(true));
    if let Err(error) = s.engine_apply(Call { command: "board.cleanup_graphics".into(), args: Value::Object(args) }) {
        s.toast("Not done", error, false);
        return;
    }
    form::record_messages(s);
    if let Some(form) = s.palette.form.as_mut().filter(|form| form.messages.is_empty()) {
        form.messages.push(("info".into(), "Nothing to clean up with these options.".into()));
    }
    form::check(s);
}
