// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_footprint_checker.cpp (the footprint editor's checker: the markers of the open library footprint, filtered by severity).

use serde_json::json;

use crate::dialogs::{Dialog, Values, no_check, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::Form;

pub static FOOTPRINT_CHECKER: Dialog = Dialog {
    report: "Markers",
    idle: "Check Footprint lists the problems of the open footprint.",
    title: "Footprint Checker",
    command: "footprint.checker",
    controls: &[],
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Check Footprint",
    buttons: &[],
    default: None,
    modeless: true,
    selection: false,
    load,
    closed: no_close,
};

fn args(_: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    args.insert("document".into(), json!(form.document));
    args
}

fn load(s: &State, form: &mut Form) {
    form.document = s.footprint_editor.open.clone();
}
