// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_board_reannotate.cpp (the Geographical Reannotation dialog: footprint order, location, sort grid, scope, exclusions, start numbers and prefixes, with its change log).

use kelvin_engine::core::{ArgDef, ArgKind, Call};
use serde_json::{Value, json};

use super::LENGTH;
use crate::dialogs::{Button, Control, Dialog, Values, no_check, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{self, Form};

static CONTROLS: [Control; 13] = [
    Control::new(ArgDef::new("sort", ArgKind::Text, "").values(&["0", "1", "2", "3", "4", "5", "6", "7"]).default("\"0\""), "Footprint order", "Footprint Order").choices(&[
        "Horizontally: top left to bottom right",
        "Horizontally: top right to bottom left",
        "Horizontally: bottom left to top right",
        "Horizontally: bottom right to top left",
        "Vertically: top left to bottom right",
        "Vertically: bottom left to top right",
        "Vertically: top right to bottom left",
        "Vertically: bottom right to top left",
    ]),
    Control::new(ArgDef::new("location", ArgKind::Text, "").values(&["footprint", "reference"]).default("\"footprint\""), "Based on location of", "Footprint Order").choices(&["Footprint", "Reference"]),
    Control::new(ArgDef::new("grid", ArgKind::Integer, LENGTH).default("0"), "Round locations to", "Footprint Order").help("A position is rounded to this grid before the sort. This helps with parts that are not aligned."),
    Control::new(ArgDef::new("scope", ArgKind::Text, "").values(&["all", "front", "back", "selection"]).default("\"all\""), "Reannotation scope", "Scope").choices(&["All", "Front", "Back", "Selection"]),
    Control::new(ArgDef::new("exclude_locked", ArgKind::Bool, "").default("false"), "Exclude locked footprints", "Scope"),
    Control::new(ArgDef::new("exclude_list", ArgKind::Text, ""), "Exclude references", "Scope").help("Do not reannotate this type of reference (R means R*). A pattern with a star, such as U1*, matches the whole reference."),
    Control::new(ArgDef::new("front_start", ArgKind::Integer, "").default("1"), "Front reference start", "Reference Designators").help("The first number on the front. Zero continues from the numbers that exist."),
    Control::new(ArgDef::new("back_start", ArgKind::Integer, "").default("1"), "Back reference start", "Reference Designators").help("Zero continues from the front. Else use a number greater than the highest on the front."),
    Control::new(ArgDef::new("front_prefix", ArgKind::Text, ""), "Front prefix", "Reference Designators").help("An optional prefix for the front, such as F_."),
    Control::new(ArgDef::new("back_prefix", ArgKind::Text, ""), "Back prefix", "Reference Designators").help("An optional prefix for the back, such as B_."),
    Control::new(ArgDef::new("remove_front_prefix", ArgKind::Bool, "").default("false"), "Remove front prefix", "Reference Designators"),
    Control::new(ArgDef::new("remove_back_prefix", ArgKind::Bool, "").default("false"), "Remove back prefix", "Reference Designators"),
    Control::new(ArgDef::new("accept_invalid", ArgKind::Bool, "").default("false"), "Reannotate even if references are empty or invalid", "Reference Designators")
        .help("KiCad asks \"Reannotate anyway?\" when the board has footprints with an empty reference or one without a number. Tick this to answer yes."),
];

static BUTTONS: [Button; 1] = [Button { label: "Preview changes", press: preview }];

pub static REANNOTATE: Dialog = Dialog {
    report: "Change log:",
    idle: "Preview changes lists the new references. Reannotate PCB makes the changes. Run Update Schematic from PCB after it.",
    title: "Geographical Reannotation",
    command: "board.reannotate",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Reannotate PCB",
    buttons: &BUTTONS,
    default: None,
    modeless: true,
    selection: true,
    load,
    closed: no_close,
};

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    let text = |name: &str| values.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
    let number = |name: &str| values.get(name).and_then(Value::as_f64).unwrap_or(0.0).round() as i64;
    args.insert("sort".into(), json!(text("sort").parse::<i64>().unwrap_or(0)));
    args.insert("location".into(), json!(text("location")));
    args.insert("grid_x".into(), json!(number("grid")));
    args.insert("grid_y".into(), json!(number("grid")));
    args.insert("scope".into(), json!(text("scope")));
    args.insert("selection".into(), json!(form.ids));
    for name in ["exclude_locked", "remove_front_prefix", "remove_back_prefix", "accept_invalid"] {
        args.insert(name.into(), json!(values.get(name) == Some(&Value::Bool(true))));
    }
    for name in ["exclude_list", "front_prefix", "back_prefix"] {
        args.insert(name.into(), json!(text(name)));
    }
    args.insert("front_start".into(), json!(number("front_start").max(0)));
    args.insert("back_start".into(), json!(number("back_start").max(0)));
    args
}

fn load(s: &State, form: &mut Form) {
    form.fill_length("grid", s.grid());
    if !form.ids.is_empty() {
        form.choose("scope", "selection");
    }
}

fn preview(s: &mut State) {
    let Some(form) = s.palette.form.as_ref() else { return };
    let mut args = args(&form.values(), form);
    args.insert("dry_run".into(), Value::Bool(true));
    if let Err(error) = s.engine_apply(Call { command: "board.reannotate".into(), args: Value::Object(args) }) {
        s.toast("Not done", error, false);
        return;
    }
    form::record_messages(s);
    form::check(s);
}
