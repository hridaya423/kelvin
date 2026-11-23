// Port of KiCad 10.0.8 eeschema/dialogs/dialog_lib_new_symbol.cpp (the name, the parent, the reference, the units and the options of a new library symbol).

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::{Value, json};

use crate::dialogs::{Control, Dialog, Values, no_check, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::Form;

const LENGTH: &str = "A length in nanometres.";

static CONTROLS: [Control; 17] = [
    Control::new(ArgDef::new("name", ArgKind::Text, "").required(), "Symbol name", "Symbol"),
    Control::new(ArgDef::new("parent", ArgKind::Text, ""), "Derive from existing symbol", "Symbol")
        .help("A symbol of the same library to derive from. Empty: a new symbol without a parent."),
    Control::new(ArgDef::new("reference", ArgKind::Text, "").default("\"U\""), "Default reference designator", "Symbol"),
    Control::new(ArgDef::new("unit_count", ArgKind::Integer, "").default("1"), "Number of units per package", "Symbol"),
    Control::new(ArgDef::new("units_interchangeable", ArgKind::Bool, "").default("false"), "All units are interchangeable", "Symbol"),
    Control::new(ArgDef::new("alternate_body_style", ArgKind::Bool, "").default("false"), "Create symbol with alternate body style (De Morgan)", "Symbol"),
    Control::new(ArgDef::new("power", ArgKind::Bool, "").default("false"), "Create symbol as power symbol", "Symbol"),
    Control::new(ArgDef::new("exclude_from_bom", ArgKind::Bool, "").default("false"), "Exclude from bill of materials", "Symbol"),
    Control::new(ArgDef::new("exclude_from_board", ArgKind::Bool, "").default("false"), "Exclude from board", "Symbol"),
    Control::new(ArgDef::new("keep_datasheet", ArgKind::Bool, "").default("false"), "Keep linked datasheet", "Derived symbol"),
    Control::new(ArgDef::new("keep_footprint", ArgKind::Bool, "").default("false"), "Keep linked footprint", "Derived symbol"),
    Control::new(ArgDef::new("transfer_user_fields", ArgKind::Bool, "").default("false"), "Transfer user-defined fields", "Derived symbol"),
    Control::new(ArgDef::new("keep_user_field_content", ArgKind::Bool, "").default("false"), "Keep content of user-defined fields", "Derived symbol"),
    Control::new(ArgDef::new("pin_text_position", ArgKind::Integer, LENGTH).default("508000"), "Pin name position offset", "Pins"),
    Control::new(ArgDef::new("show_pin_number", ArgKind::Bool, "").default("true"), "Show pin number text", "Pins"),
    Control::new(ArgDef::new("show_pin_name", ArgKind::Bool, "").default("true"), "Show pin name text", "Pins"),
    Control::new(ArgDef::new("pin_name_inside", ArgKind::Bool, "").default("true"), "Pin name inside", "Pins"),
];

pub static NEW_SYMBOL: Dialog = Dialog {
    report: "",
    idle: "",
    title: "New Symbol",
    command: "lib_symbol.create",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown,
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

fn shown(values: &Values, name: &str) -> bool {
    let derived = values.get("parent").and_then(Value::as_str).is_some_and(|parent| !parent.is_empty());
    match name {
        "keep_datasheet" | "keep_footprint" | "transfer_user_fields" | "keep_user_field_content" => derived,
        "pin_text_position" => values.get("pin_name_inside").and_then(Value::as_bool).unwrap_or(true),
        _ => true,
    }
}

pub fn open(s: &mut State) {
    if s.symbol_library_target().is_none() {
        s.toast(NEW_SYMBOL.title, "Select a library first.", false);
        return;
    }
    crate::dialogs::open(s, &NEW_SYMBOL);
}

fn load(s: &State, form: &mut Form) {
    let Some((library, _)) = s.symbol_library_target() else { return };
    form.pool = vec![library];
}

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    args.insert("library".to_owned(), json!(form.pool.first().cloned().unwrap_or_default()));
    for (name, value) in values {
        if value.as_str() != Some("") {
            args.insert(name.clone(), value.clone());
        }
    }
    args
}
