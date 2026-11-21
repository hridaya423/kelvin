// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_find.cpp (DIALOG_FIND::search: Find Next and Find Previous over the hit list of the command `board.find`, the wrap, the status text and the selection of the hit).

use std::collections::HashSet;

use kelvin_engine::core::{ArgDef, ArgKind, Call};
use kelvin_engine::kiid::Kiid;
use rune::TextEdit;
use serde_json::{Value, json};

use crate::dialogs::{Button, Control, Dialog, Values, no_check, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{self, Form};

static CONTROLS: [Control; 11] = [
    Control::new(ArgDef::new("find", ArgKind::Text, "").required(), "Search for", "").help("Text with optional wildcards"),
    Control::new(ArgDef::new("match_case", ArgKind::Bool, "").default("false"), "Match case", "Options"),
    Control::new(ArgDef::new("whole_word", ArgKind::Bool, "").default("false"), "Whole words only", "Options"),
    Control::new(ArgDef::new("wildcards", ArgKind::Bool, "").default("false"), "Wildcards", "Options").help("* and ? match the whole text. Whole words only wins when both are on."),
    Control::new(ArgDef::new("wrap", ArgKind::Bool, "").default("true"), "Wrap", "Options"),
    Control::new(ArgDef::new("references", ArgKind::Bool, "").default("true"), "Search footprint reference designators", "Include"),
    Control::new(ArgDef::new("values", ArgKind::Bool, "").default("true"), "Search footprint values", "Include"),
    Control::new(ArgDef::new("nets", ArgKind::Bool, "").default("true"), "Search net names", "Include"),
    Control::new(ArgDef::new("search_all_fields", ArgKind::Bool, "").default("false"), "Include hidden fields", "Include"),
    Control::new(ArgDef::new("texts", ArgKind::Bool, "").default("true"), "Search other text items", "Include"),
    Control::new(ArgDef::new("markers", ArgKind::Bool, "").default("false"), "Search DRC markers", "Include").help("The engine keeps no DRC markers: this option finds none."),
];

static BUTTONS: [Button; 3] = [
    Button { label: "Show search panel", press: show_search_panel },
    Button { label: "Find Previous", press: previous },
    Button { label: "Find Next", press: next },
];

pub static FIND: Dialog = Dialog {
    report: "Status",
    idle: "",
    title: "Find",
    command: "board.find",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "",
    buttons: &BUTTONS,
    default: Some(2),
    modeless: true,
    selection: false,
    load,
    closed: no_close,
};

fn on(values: &Values, name: &str) -> bool {
    values.get(name) == Some(&Value::Bool(true))
}

fn args(values: &Values, _: &Form) -> Values {
    let mut args = Values::new();
    args.insert("find".into(), values.get("find").cloned().unwrap_or_else(|| json!("")));
    let mode = if on(values, "whole_word") {
        "whole_word"
    } else if on(values, "wildcards") {
        "wildcard"
    } else {
        "plain"
    };
    args.insert("mode".into(), json!(mode));
    for name in ["match_case", "search_all_fields", "references", "values", "nets", "texts"] {
        args.insert(name.into(), json!(on(values, name)));
    }
    args
}

fn load(_: &State, form: &mut Form) {
    form.details = form::Details::of(&json!({ "title": "Enter the text to find.", "groups": [] }));
}

fn show_search_panel(s: &mut State) {
    form::close(s);
    s.ui.palette_open = true;
    s.ui.query = TextEdit::new("@");
    s.ui.palette_index = 0;
}

fn next(s: &mut State) {
    search(s, true);
}

fn previous(s: &mut State) {
    search(s, false);
}

fn search(s: &mut State, forward: bool) {
    let Some(form) = s.palette.form.as_ref() else { return };
    let values = form.values();
    let find = values.get("find").and_then(Value::as_str).unwrap_or_default().to_owned();
    if find.is_empty() {
        return;
    }
    let args = args(&values, form);
    let signature = Value::Object(args.clone()).to_string();
    if let Err(error) = s.engine_apply(Call { command: "board.find".into(), args: Value::Object(args) }) {
        s.toast("Find", error, false);
        return;
    }
    let hits: Vec<Value> = s.last_output["hits"].as_array().cloned().unwrap_or_default();
    let remembered = s.find.pcb_hit.take().filter(|(kept, _)| *kept == signature).map(|(_, id)| id);
    let current = remembered.and_then(|id| hits.iter().position(|hit| hit["id"].as_str() == Some(id.as_str())));
    let wrap = on(&values, "wrap");
    let target = match (forward, current) {
        _ if hits.is_empty() => None,
        (true, None) => Some(0),
        (true, Some(index)) if index + 1 < hits.len() => Some(index + 1),
        (true, Some(_)) => wrap.then_some(0),
        (false, None) => Some(hits.len() - 1),
        (false, Some(index)) if index > 0 => Some(index - 1),
        (false, Some(_)) => wrap.then_some(hits.len() - 1),
    };
    let (title, group) = match target {
        _ if hits.is_empty() => (format!("'{find}' not found"), Value::Null),
        None => ("No more items to show".to_owned(), Value::Null),
        Some(index) => {
            let hit = &hits[index];
            select(s, hit);
            s.find.pcb_hit = Some((signature.clone(), hit["id"].as_str().unwrap_or_default().to_owned()));
            let kind = hit["kind"].as_str().unwrap_or_default();
            (format!("Hit(s): {} / {}", index + 1, hits.len()), json!({ "name": format!("'{find}' found"), "rows": [{ "label": kind[..1].to_uppercase() + &kind[1..], "value": hit["text"], "note": "" }], "missing": null }))
        }
    };
    if target.is_none() && !hits.is_empty() {
        s.find.pcb_hit = Some((signature, current.map_or_else(String::new, |index| hits[index]["id"].as_str().unwrap_or_default().to_owned())));
    }
    let groups: Vec<Value> = group.is_null().then(Vec::new).unwrap_or_else(|| vec![group]);
    if let Some(form) = s.palette.form.as_mut() {
        form.details = form::Details::of(&json!({ "title": title, "groups": groups }));
    }
}

fn select(s: &mut State, hit: &Value) {
    let id = hit["id"].as_str().unwrap_or_default();
    if hit["kind"] == "net" {
        s.set_selection(HashSet::new());
        if let Ok(code) = id.parse::<i32>() {
            s.travel_to_net(code);
        }
        return;
    }
    if let Some(id) = Kiid::parse(id) {
        s.set_net(None);
        s.set_selection(HashSet::from([id]));
        s.focus_on_selection();
    }
}
