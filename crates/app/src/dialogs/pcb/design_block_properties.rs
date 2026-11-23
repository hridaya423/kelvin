// Port of KiCad 10.0.8 common/dialogs/dialog_design_block_properties.cpp (the name, the keywords, the description and the grid of the default fields of a design block).

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::{Value, json};

use crate::dialogs::{Button, Control, Dialog, Values, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::Form;

const ROWS: usize = 12;
const NAMES: [&str; ROWS] = ["field_name_0", "field_name_1", "field_name_2", "field_name_3", "field_name_4", "field_name_5", "field_name_6", "field_name_7", "field_name_8", "field_name_9", "field_name_10", "field_name_11"];
const VALUES: [&str; ROWS] = ["field_value_0", "field_value_1", "field_value_2", "field_value_3", "field_value_4", "field_value_5", "field_value_6", "field_value_7", "field_value_8", "field_value_9", "field_value_10", "field_value_11"];

static CONTROLS: [Control; 29] = [
    Control::new(ArgDef::new("block", ArgKind::Text, ""), "Block", ""),
    Control::new(ArgDef::new("rows", ArgKind::Text, ""), "Rows", ""),
    Control::new(ArgDef::new("name", ArgKind::Text, ""), "Name", ""),
    Control::new(ArgDef::new("keywords", ArgKind::Text, ""), "Keywords", ""),
    Control::new(ArgDef::new("description", ArgKind::Text, ""), "Description", ""),
    Control::new(ArgDef::new("field_name_0", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_0", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_1", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_1", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_2", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_2", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_3", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_3", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_4", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_4", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_5", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_5", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_6", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_6", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_7", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_7", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_8", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_8", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_9", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_9", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_10", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_10", ArgKind::Text, ""), "Value", "Default fields"),
    Control::new(ArgDef::new("field_name_11", ArgKind::Text, ""), "Field name", "Default fields"),
    Control::new(ArgDef::new("field_value_11", ArgKind::Text, ""), "Value", "Default fields"),
];

pub static DESIGN_BLOCK_PROPERTIES: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Design Block Properties",
    command: "design_block.set_properties",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown,
    changed: unchanged,
    key: title_key,
    check,
    apply: "OK",
    buttons: &[Button { label: "Add Field", press: add_field }, Button { label: "Delete Field", press: delete_field }],
    default: None,
    modeless: false,
    selection: false,
    load,
    closed: no_close,
};

pub fn open(s: &mut State, block: &str) {
    let Some(mut form) = Form::of_dialog(s, &DESIGN_BLOCK_PROPERTIES) else { return };
    form.fill("block", block);
    crate::dialogs::show(s, &DESIGN_BLOCK_PROPERTIES, form);
}

fn count(values: &Values) -> usize {
    values.get("rows").and_then(Value::as_str).and_then(|rows| rows.parse().ok()).unwrap_or(0).min(ROWS)
}

fn shown(values: &Values, name: &str) -> bool {
    match name {
        "block" | "rows" => false,
        _ => NAMES.iter().chain(VALUES.iter()).position(|row| *row == name).is_none_or(|at| at % ROWS < count(values)),
    }
}

fn load(s: &State, form: &mut Form) {
    let Some(engine) = s.engine.as_ref() else { return };
    let block = form.values().get("block").and_then(Value::as_str).unwrap_or_default().to_owned();
    let Ok(info) = engine.query("design_block.info", &json!({ "block": block })) else { return };
    let text = |name: &str| info[name].as_str().unwrap_or_default().to_owned();
    form.fill("name", block.split_once(':').map_or(block.as_str(), |(_, name)| name));
    form.fill("keywords", &text("keywords"));
    form.fill("description", &text("description"));
    let fields = info["fields"].as_array().cloned().unwrap_or_default();
    form.fill("rows", &fields.len().min(ROWS).to_string());
    for (at, field) in fields.iter().take(ROWS).enumerate() {
        form.fill(NAMES[at], field[0].as_str().unwrap_or_default());
        form.fill(VALUES[at], field[1].as_str().unwrap_or_default());
    }
}

fn add_field(s: &mut State) {
    let Some(form) = s.palette.form.as_mut() else { return };
    let at = count(&form.values());
    if at < ROWS {
        form.fill(NAMES[at], "Untitled Field");
        form.fill(VALUES[at], "");
        form.fill("rows", &(at + 1).to_string());
    }
    crate::shell::palette::form::check(s);
}

fn delete_field(s: &mut State) {
    let Some(form) = s.palette.form.as_mut() else { return };
    let at = count(&form.values());
    if at > 0 {
        form.fill(NAMES[at - 1], "");
        form.fill(VALUES[at - 1], "");
        form.fill("rows", &(at - 1).to_string());
    }
    crate::shell::palette::form::check(s);
}

fn check(values: &Values) -> Option<(&'static str, String)> {
    let mut seen: Vec<&str> = Vec::new();
    for name in NAMES.iter().take(count(values)) {
        let field = values.get(*name).and_then(Value::as_str).unwrap_or_default().trim();
        if seen.contains(&field) {
            return Some((name, "Duplicate fields are not allowed.".to_owned()));
        }
        seen.push(field);
    }
    None
}

fn args(values: &Values, _: &Form) -> Values {
    let text = |name: &str| values.get(name).and_then(Value::as_str).unwrap_or_default().to_owned();
    let fields: Vec<Value> = (0..count(values)).map(|at| json!([text(NAMES[at]), text(VALUES[at])])).collect();
    let mut args = Values::new();
    args.insert("block".to_owned(), json!(text("block")));
    for name in ["name", "keywords", "description"] {
        args.insert(name.to_owned(), json!(text(name)));
    }
    args.insert("fields".to_owned(), Value::Array(fields));
    args
}
