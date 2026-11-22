// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_global_edit_text_and_graphics.cpp (the board editor's Edit Text and Graphic Properties).

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::{Value, json};

use super::LENGTH;
use crate::dialogs::{Control, Dialog, Picker, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::palette::form::Form;

const LEAVE: &[&str] = &["leave", "on", "off"];
const LEAVE_LABELS: &[&str] = &["Leave unchanged", "Yes", "No"];
const EMPTY: &str = "Empty: leave unchanged.";

const fn scope(name: &'static str, label: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Bool, "").default("true"), label, "Scope")
}

const fn tri(name: &'static str, label: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Text, "").values(LEAVE).default("\"leave\""), label, "Set to Specified Values").choices(LEAVE_LABELS)
}

const fn length(name: &'static str, label: &'static str) -> Control {
    Control::new(ArgDef::new(name, ArgKind::Integer, LENGTH), label, "Set to Specified Values").help(EMPTY)
}

static CONTROLS: [Control; 26] = [
    scope("references", "Reference designators"),
    scope("values", "Values"),
    scope("other_fields", "Other footprint fields"),
    scope("board_graphics", "PCB graphic items"),
    scope("board_text", "PCB text items"),
    scope("board_dimensions", "PCB dimensions"),
    scope("footprint_graphics", "Footprint graphic items"),
    scope("footprint_text", "Footprint text items"),
    scope("footprint_dimensions", "Footprint dimensions"),
    Control::new(ArgDef::new("filter_layer", ArgKind::Text, ""), "By layer", "Filter Items").help("Type to narrow the list.").picker(Picker::Layer("Any layer")),
    Control::new(ArgDef::new("filter_reference", ArgKind::Text, ""), "By parent reference designator", "Filter Items").help("A pattern with * and ?. Empty: every footprint."),
    Control::new(ArgDef::new("filter_footprint", ArgKind::Text, ""), "By parent footprint library link", "Filter Items").help("A pattern with * and ?. Empty: every footprint."),
    Control::new(ArgDef::new("selected_only", ArgKind::Bool, "").default("false"), "Selected items only", "Filter Items"),
    Control::new(ArgDef::new("action", ArgKind::Text, "").values(&["specified", "defaults"]).default("\"specified\""), "Action", "Action").choices(&["Set to specified values", "Set to layer default values"]),
    Control::new(ArgDef::new("layer", ArgKind::Text, ""), "Layer", "Set to Specified Values").help("Type to narrow the list.").picker(Picker::Layer("No change")),
    length("line_width", "Line thickness"),
    length("text_width", "Text width"),
    length("text_height", "Text height"),
    length("thickness", "Text thickness"),
    Control::new(ArgDef::new("auto_thickness", ArgKind::Bool, "").default("false"), "Text thickness from the text size", "Set to Specified Values"),
    tri("bold", "Bold"),
    tri("italic", "Italic"),
    tri("keep_upright", "Keep upright"),
    tri("visible", "Visible (fields only)"),
    Control::new(ArgDef::new("font", ArgKind::Text, ""), "Font", "Set to Specified Values").help("Type to narrow the list.").picker(Picker::Font("No change")),
    Control::new(ArgDef::new("center_on_footprint", ArgKind::Bool, "").default("false"), "Center on footprint", "Set to Specified Values").help("Moves the text of each footprint to its center."),
];

pub static EDIT_TEXT_AND_GRAPHICS: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Edit Text and Graphic Properties",
    command: "board.edit_text_and_graphics",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Apply and Close",
    buttons: &[],
    default: None,
    modeless: false,
    selection: true,
    load: no_load,
    closed: no_close,
};

fn text<'a>(values: &'a Values, name: &str) -> &'a str {
    values.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn shown(values: &Values, name: &str) -> bool {
    !matches!(name, "layer" | "line_width" | "text_width" | "text_height" | "thickness" | "auto_thickness" | "bold" | "italic" | "keep_upright" | "visible" | "font" | "center_on_footprint") || text(values, "action") != "defaults"
}

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    for control in CONTROLS.iter().map(|control| control.def.name).filter(|name| !matches!(*name, "selected_only" | "bold" | "italic" | "keep_upright" | "visible")) {
        if let Some(value) = values.get(control).filter(|value| !value.is_null() && value.as_str() != Some("")) {
            args.insert(control.to_owned(), value.clone());
        }
    }
    for name in ["bold", "italic", "keep_upright", "visible"] {
        match text(values, name) {
            "on" => args.insert(name.to_owned(), json!(true)),
            "off" => args.insert(name.to_owned(), json!(false)),
            _ => None,
        };
    }
    if values.get("selected_only") == Some(&Value::Bool(true)) {
        args.insert("selection".into(), json!(form.ids));
    }
    args
}
