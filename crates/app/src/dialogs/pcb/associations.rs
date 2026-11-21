// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_footprint_associations.cpp (the library association and the schematic association of one footprint).

use serde_json::json;

use crate::dialogs::{Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::palette::form::Form;

pub static FOOTPRINT_ASSOCIATIONS: Dialog = Dialog {
    report: "Associations",
    idle: "Select a footprint first.",
    title: "Footprint Associations",
    command: "board.footprint_associations",
    controls: &[],
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Refresh",
    buttons: &[],
    default: None,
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
