// Port of KiCad 10.0.8 eeschema/dialogs/dialog_update_symbol_fields.cpp (the fields to update and the five update options of a derived symbol).

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::{Value, json};

use crate::dialogs::{Control, Dialog, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::Form;

static CONTROLS: [Control; 7] = [
    Control::new(ArgDef::new("fields", ArgKind::Text, ""), "Fields", "Update/reset Fields")
        .help("The names of the fields to update, separated by commas. Empty: every field of the symbol and of its parent symbol."),
    Control::new(ArgDef::new("remove_extra", ArgKind::Bool, "").default("false"), "Remove fields if not in parent symbol", "Update Options"),
    Control::new(ArgDef::new("reset_empty", ArgKind::Bool, "").default("false"), "Reset fields if empty in parent symbol", "Update Options"),
    Control::new(ArgDef::new("reset_text", ArgKind::Bool, "").default("true"), "Update/reset field text", "Update Options"),
    Control::new(ArgDef::new("reset_visibility", ArgKind::Bool, "").default("true"), "Update/reset field visibilities", "Update Options"),
    Control::new(ArgDef::new("reset_effects", ArgKind::Bool, "").default("true"), "Update/reset field sizes and styles", "Update Options"),
    Control::new(ArgDef::new("reset_positions", ArgKind::Bool, "").default("true"), "Update/reset field positions", "Update Options"),
];

pub static UPDATE_SYMBOL_FIELDS: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Update Symbol Fields",
    command: "lib_symbol.update_fields",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "OK",
    buttons: &[],
    default: None,
    modeless: false,
    selection: false,
    load,
    closed: no_close,
};

pub fn open(s: &mut State) {
    if s.symbol_editor.open.is_none() {
        s.toast(UPDATE_SYMBOL_FIELDS.title, "Open a symbol first.", false);
        return;
    }
    if s.symbol_editor.parent.is_empty() {
        s.toast(UPDATE_SYMBOL_FIELDS.title, "The open symbol has no parent symbol.", false);
        return;
    }
    crate::dialogs::open(s, &UPDATE_SYMBOL_FIELDS);
}

fn load(s: &State, form: &mut Form) {
    let Some((library, symbol)) = s.symbol_editor.open.as_deref().and_then(|lib_id| lib_id.split_once(':')) else { return };
    form.pool = vec![library.to_owned(), symbol.to_owned()];
}

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    let pooled = |at: usize| form.pool.get(at).cloned().unwrap_or_default();
    args.insert("library".to_owned(), json!(pooled(0)));
    args.insert("symbol".to_owned(), json!(pooled(1)));
    let names: Vec<&str> = values.get("fields").and_then(Value::as_str).unwrap_or_default().split(',').map(str::trim).filter(|name| !name.is_empty()).collect();
    if !names.is_empty() {
        args.insert("fields".to_owned(), json!(names));
    }
    for name in ["remove_extra", "reset_empty", "reset_text", "reset_visibility", "reset_effects", "reset_positions"] {
        if let Some(value) = values.get(name) {
            args.insert(name.to_owned(), value.clone());
        }
    }
    args
}
