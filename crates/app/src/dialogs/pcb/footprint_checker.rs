// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_footprint_checker.cpp (the footprint editor's checker: the markers of the open library footprint, filtered by severity).

use serde_json::json;

use crate::dialogs::{Button, Dialog, Values, no_check, no_close, title_key, unchanged};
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
    buttons: &BUTTONS,
    default: None,
    modeless: true,
    selection: false,
    load,
    closed: no_close,
};

static BUTTONS: [Button; 3] = [
    Button { label: "Exclude Marker", press: exclude_marker },
    Button { label: "Delete Marker", press: delete_marker },
    Button { label: "Delete All Markers", press: delete_all_markers },
];

fn exclude_marker(s: &mut State) {
    let Some(checker) = s.palette.form.as_mut().and_then(|form| form.checker.as_deref_mut()) else { return };
    let Some(message) = checker.selected.clone() else { return };
    match checker.excluded.iter().position(|shown| *shown == message) {
        Some(at) => {
            checker.excluded.remove(at);
        }
        None => checker.excluded.push(message),
    }
}

fn delete_marker(s: &mut State) {
    let Some(form) = s.palette.form.as_mut() else { return };
    let Some(message) = form.checker.as_deref_mut().and_then(|checker| checker.selected.take()) else { return };
    form.messages.retain(|(_, shown)| *shown != message);
    form.targets.retain(|(shown, _, _)| *shown != message);
    if let Some(checker) = form.checker.as_deref_mut() {
        checker.descriptions.retain(|(shown, _)| *shown != message);
        checker.excluded.retain(|shown| *shown != message);
    }
    s.set_selection(std::collections::HashSet::new());
}

fn delete_all_markers(s: &mut State) {
    let Some(form) = s.palette.form.as_mut() else { return };
    form.messages.clear();
    form.targets.clear();
    form.checker = Some(Box::default());
    s.set_selection(std::collections::HashSet::new());
}

fn args(_: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    args.insert("document".into(), json!(form.document));
    args
}

fn load(s: &State, form: &mut Form) {
    form.document = s.footprint_editor.open.clone();
}
