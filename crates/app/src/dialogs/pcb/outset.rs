// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_outset_items.cpp with the board editor's first values of
// pcbnew/tools/convert_tool.cpp (CONVERT_TOOL::OutsetItems).

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::{Value, json};

use super::LENGTH;
use crate::dialogs::{Control, Dialog, Values, no_close, no_load, title_key, unchanged};
use crate::shell::palette::form::Form;

const ITEM_WIDTHS: &str = "This is not possible for items like pads, which will still use the value below.";

static CONTROLS: [Control; 9] = [
    Control::new(ArgDef::new("outset", ArgKind::Integer, LENGTH).default("1000000"), "Outset", ""),
    Control::new(ArgDef::new("round_to_grid", ArgKind::Bool, "").default("false"), "Round outwards to grid multiples (when possible)", "")
        .help("This is only possible for rectangular outsets."),
    Control::new(ArgDef::new("round_corners", ArgKind::Bool, "").default("true"), "Round corners (when possible)", ""),
    Control::new(ArgDef::new("grid_size", ArgKind::Integer, LENGTH).default("10000"), "Grid size", ""),
    Control::new(ArgDef::new("copy_layers", ArgKind::Bool, "").default("true"), "Copy item layers", ""),
    Control::new(ArgDef::new("layer", ArgKind::Text, "").default("\"Edge.Cuts\""), "Layer", ""),
    Control::new(ArgDef::new("copy_widths", ArgKind::Bool, "").default("true"), "Copy item widths (if possible)", "").help(ITEM_WIDTHS),
    Control::new(ArgDef::new("width", ArgKind::Integer, LENGTH), "Line width", "").help("Empty: the Edge.Cuts line width of the board setup."),
    Control::new(ArgDef::new("delete_source", ArgKind::Bool, "").default("false"), "Delete source items after outset", ""),
];

pub static OUTSET: Dialog = Dialog {
    report: "",
    title: "Outset Items",
    command: "board_item.outset",
    controls: &CONTROLS,
    args,
    renamed: &[
        ("use_source_layers", "copy_layers"),
        ("use_source_widths", "copy_widths"),
        ("grid_rounding", "grid_size"),
        ("delete_source_items", "delete_source"),
    ],
    shown,
    changed: unchanged,
    key: title_key,
    check,
    apply: "OK",
    buttons: &[],
    default: None,
    modeless: false,
    selection: true,
    load: no_load,
    closed: no_close,
};

fn on(values: &Values, name: &str) -> bool {
    values.get(name) == Some(&Value::Bool(true))
}

fn shown(values: &Values, name: &str) -> bool {
    match name {
        "grid_size" => on(values, "round_to_grid"),
        "layer" => !on(values, "copy_layers"),
        _ => true,
    }
}

/// `TransferDataFromWindow`.
fn check(values: &Values) -> Option<(&'static str, String)> {
    let width = values.get("width").and_then(Value::as_i64)?;
    (width <= 0).then(|| ("width", "Line width must be a positive value.".to_owned()))
}

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    args.insert("ids".into(), json!(form.ids));
    let mut copy = |from: &str, to: &str| {
        if let Some(value) = values.get(from) {
            args.insert(to.to_owned(), value.clone());
        }
    };
    copy("outset", "outset");
    copy("round_corners", "round_corners");
    copy("copy_layers", "use_source_layers");
    copy("copy_widths", "use_source_widths");
    copy("layer", "layer");
    copy("width", "width");
    copy("delete_source", "delete_source_items");
    if on(values, "round_to_grid") {
        copy("grid_size", "grid_rounding");
    }
    args
}
