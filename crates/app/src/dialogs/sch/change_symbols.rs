// Port of KiCad 10.0.8 eeschema/dialogs/dialog_change_symbols.cpp (DIALOG_CHANGE_SYMBOLS in its two modes, Update Symbols from Library and Change Symbols).

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::{Value, json};

use super::{on, text};
use crate::dialogs::{Button, Control, Dialog, Values, no_check, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{self, Form};

const fn flag(name: &'static str, default: &'static str, label: &'static str, section: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Bool, "").default(default), label, section)
}

const fn pattern(name: &'static str, label: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Text, ""), label, "")
}

static UPDATE_CONTROLS: [Control; 19] = [
    Control::new(ArgDef::new("scope", ArgKind::Text, "").values(&["all", "selection", "reference", "value", "lib_id"]).default("\"all\""), "Update", "").choices(&[
        "Update all symbols in schematic",
        "Update selected symbol(s)",
        "Update symbols matching reference designator",
        "Update symbols matching value",
        "Update symbols matching library identifier",
    ]),
    pattern("reference", "Reference designator"),
    pattern("value", "Value"),
    pattern("lib_id", "Library identifier"),
    flag("field_reference", "false", "Reference", "Update/Reset Fields"),
    flag("field_value", "false", "Value", "Update/Reset Fields"),
    flag("field_footprint", "true", "Footprint", "Update/Reset Fields"),
    flag("field_datasheet", "true", "Datasheet", "Update/Reset Fields"),
    flag("field_description", "true", "Description", "Update/Reset Fields"),
    flag("user_fields", "true", "User fields", "Update/Reset Fields"),
    flag("remove_extra", "false", "Remove fields if not in library symbol", "Update Options"),
    flag("reset_empty", "false", "Reset fields if empty in library symbol", "Update Options"),
    flag("reset_text", "true", "Update/reset field text", "Update Options"),
    flag("reset_visibility", "false", "Update/reset field visibilities", "Update Options"),
    flag("reset_effects", "false", "Update/reset field text sizes and styles", "Update Options"),
    flag("reset_positions", "false", "Update/reset field positions", "Update Options"),
    flag("reset_attributes", "false", "Update/reset symbol attributes", "Update Options"),
    flag("reset_alternate_pins", "false", "Reset alternate pin functions", "Update Options"),
    flag("reset_custom_power", "false", "Reset custom power symbols", "Update Options"),
];

static CHANGE_CONTROLS: [Control; 20] = [
    Control::new(ArgDef::new("scope", ArgKind::Text, "").values(&["selection", "reference", "value", "lib_id"]).default("\"reference\""), "Change", "").choices(&[
        "Change selected symbol(s)",
        "Change symbols matching reference designator",
        "Change symbols matching value",
        "Change symbols matching library identifier",
    ]),
    pattern("reference", "Reference designator"),
    pattern("value", "Value"),
    pattern("lib_id", "Library identifier"),
    Control::new(ArgDef::new("new_lib_id", ArgKind::Text, "").required(), "New library identifier", ""),
    flag("field_reference", "false", "Reference", "Update Fields"),
    flag("field_value", "false", "Value", "Update Fields"),
    flag("field_footprint", "true", "Footprint", "Update Fields"),
    flag("field_datasheet", "true", "Datasheet", "Update Fields"),
    flag("field_description", "true", "Description", "Update Fields"),
    flag("user_fields", "true", "User fields", "Update Fields"),
    flag("remove_extra", "false", "Remove fields if not in new symbol", "Update Options"),
    flag("reset_empty", "false", "Reset fields if empty in new symbol", "Update Options"),
    flag("reset_text", "true", "Update field text", "Update Options"),
    flag("reset_visibility", "true", "Update field visibilities", "Update Options"),
    flag("reset_effects", "true", "Update field sizes and styles", "Update Options"),
    flag("reset_positions", "true", "Update field positions", "Update Options"),
    flag("reset_attributes", "true", "Update symbol attributes", "Update Options"),
    flag("reset_alternate_pins", "true", "Reset alternate pin functions", "Update Options"),
    flag("reset_custom_power", "false", "Reset custom power symbols", "Update Options"),
];

const OPTIONS: [&str; 9] = ["remove_extra", "reset_empty", "reset_text", "reset_visibility", "reset_effects", "reset_positions", "reset_attributes", "reset_alternate_pins", "reset_custom_power"];
const FIELDS: [(&str, &str); 5] = [("field_reference", "Reference"), ("field_value", "Value"), ("field_footprint", "Footprint"), ("field_datasheet", "Datasheet"), ("field_description", "Description")];

static BUTTONS: [Button; 2] = [Button { label: "Check all", press: check_all }, Button { label: "Uncheck all", press: uncheck_all }];

pub static UPDATE_SYMBOLS: Dialog = Dialog {
    report: "Messages:",
    idle: "Update reports here.",
    title: "Update Symbols from Library",
    command: "symbol.update",
    controls: &UPDATE_CONTROLS,
    args,
    renamed: &[("ids", "scope")],
    shown,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Update",
    buttons: &BUTTONS,
    default: None,
    modeless: true,
    selection: false,
    load: selected_first,
    closed: no_close,
};

pub static CHANGE_SYMBOLS: Dialog = Dialog {
    report: "Messages:",
    idle: "Change reports here.",
    title: "Change Symbols",
    command: "symbol.update",
    controls: &CHANGE_CONTROLS,
    args,
    renamed: &[("ids", "scope")],
    shown,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Change",
    buttons: &BUTTONS,
    default: None,
    modeless: true,
    selection: false,
    load: selected_first,
    closed: no_close,
};

fn selected_first(_: &State, form: &mut Form) {
    if !form.ids.is_empty() {
        form.choose("scope", "selection");
    }
}

fn shown(values: &Values, name: &str) -> bool {
    !matches!(name, "reference" | "value" | "lib_id") || text(values, "scope") == name
}

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    match text(values, "scope") {
        "selection" => {
            args.insert("ids".into(), json!(form.ids));
        }
        scope @ ("reference" | "value" | "lib_id") => {
            args.insert(scope.into(), values.get(scope).cloned().unwrap_or(Value::Null));
        }
        _ => {}
    }
    if let Some(new) = values.get("new_lib_id").filter(|new| new.as_str().is_some_and(|text| !text.trim().is_empty())) {
        args.insert("new_lib_id".into(), new.clone());
    }
    let fields: Vec<&str> = FIELDS.iter().filter(|(control, _)| on(values, control)).map(|(_, name)| *name).collect();
    args.insert("fields".into(), json!(fields));
    args.insert("user_fields".into(), json!(on(values, "user_fields")));
    for name in OPTIONS {
        if let Some(value) = values.get(name) {
            args.insert(name.into(), value.clone());
        }
    }
    args
}

fn set_options(s: &mut State, on: bool) {
    let Some(form) = s.palette.form.as_mut() else { return };
    for name in OPTIONS {
        form.toggle(name, on);
    }
    form::check(s);
}

fn check_all(s: &mut State) {
    set_options(s, true);
}

fn uncheck_all(s: &mut State) {
    set_options(s, false);
}
