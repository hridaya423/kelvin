// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_footprint_associations.cpp (the library link and the schematic link of one footprint).

use serde_json::json;

use crate::dialogs::{Button, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::palette::form::{self, Form};

static BUTTONS: [Button; 1] = [Button { label: "Close", press: form::close }];

pub static FOOTPRINT_ASSOCIATIONS: Dialog = Dialog {
    report: "Associations",
    idle: "",
    title: "Footprint Associations",
    command: "board.footprint_associations",
    controls: &[],
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "",
    buttons: &BUTTONS,
    default: Some(0),
    modeless: true,
    selection: true,
    load: no_load,
    closed: no_close,
};

fn args(_: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    args.insert("ids".into(), json!(form.ids.iter().take(1).collect::<Vec<_>>()));
    args
}
