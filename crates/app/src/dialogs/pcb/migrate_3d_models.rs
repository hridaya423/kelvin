// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_migrate_3d_models.cpp (the missing WRL references, the ranked STEP candidates, Add Search Directory, Replace Models).

use kelvin_engine::core::{ArgDef, ArgKind, Engine};
use serde_json::{Value, json};

use crate::dialogs::{Button, Control, Dialog, Values, no_check, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{Form, Pick};
use crate::shell::palette::form_report::Details;

static CONTROLS: [Control; 3] = [
    Control::new(ArgDef::new("search_directory", ArgKind::Text, "A folder to search for STEP files in addition to the search paths."), "Search folder", "Search"),
    Control::new(ArgDef::new("choice", ArgKind::Text, ""), "Replacement of one model", "Potential replacements")
        .help("Empty: the first candidate of the model. Choose a candidate to use it for its model instead."),
    Control::new(ArgDef::new("automatic", ArgKind::Bool, "").default("true"), "Replace every missing model that has a candidate by its first candidate", "Potential replacements"),
];

static BUTTONS: [Button; 1] = [Button { label: "Add Search Folder", press: add_search_folder }];

pub static MIGRATE_3D_MODELS: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Migrate 3D Models",
    command: "board.migrate_3d_models_apply",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Replace Models",
    buttons: &BUTTONS,
    default: None,
    modeless: false,
    selection: false,
    load,
    closed: no_close,
};

struct Plan {
    title: String,
    lines: Vec<String>,
    picks: Vec<Pick>,
}

fn plan(engine: Option<&Engine>, directory: &str) -> Plan {
    let directories: Vec<&str> = Some(directory).filter(|directory| !directory.is_empty()).into_iter().collect();
    let listed = engine.and_then(|engine| engine.query("board.migrate_3d_models", &json!({ "search_directories": directories })).ok()).unwrap_or(Value::Null);
    let missing = listed["missing"].as_array().cloned().unwrap_or_default();
    let (mut lines, mut picks) = (Vec::new(), Vec::new());
    for row in &missing {
        let filename = row["filename"].as_str().unwrap_or_default();
        let candidates = row["candidates"].as_array().cloned().unwrap_or_default();
        match candidates.first() {
            Some(best) => lines.push(format!("{filename}  \u{2192}  {}", best["display"].as_str().unwrap_or_default())),
            None => lines.push(format!("{filename}  \u{2192}  no candidate")),
        }
        for candidate in &candidates {
            let (display, path) = (candidate["display"].as_str().unwrap_or_default(), candidate["path"].as_str().unwrap_or_default());
            picks.push(Pick { label: format!("{filename}  \u{2192}  {display}"), value: format!("{filename}\t{path}"), color: None });
        }
    }
    let title = if missing.is_empty() { "No missing 3D models".to_owned() } else { format!("{} missing 3D model(s)", missing.len()) };
    Plan { title, lines, picks }
}

fn show(form: &mut Form, plan: Plan) {
    form.details = Some(Details::list("Missing 3D models", plan.title, plan.lines));
    if let Some(field) = form.fields.iter_mut().find(|field| field.def.name == "choice") {
        field.pick_empty = "First candidate";
        field.by_label = false;
        field.picks = plan.picks;
    }
}

fn load(s: &State, form: &mut Form) {
    let plan = plan(s.engine.as_ref(), "");
    show(form, plan);
}

fn add_search_folder(s: &mut State) {
    let Some(directory) = s.palette.form.as_ref().and_then(|form| form.values().get("search_directory").and_then(Value::as_str).map(str::to_owned)) else { return };
    let plan = plan(s.engine.as_ref(), &directory);
    if let Some(form) = s.palette.form.as_mut() {
        show(form, plan);
    }
}

fn args(values: &Values, _: &Form) -> Values {
    let mut args = Values::new();
    args.insert("automatic".into(), json!(values.get("automatic") != Some(&Value::Bool(false))));
    if let Some(directory) = values.get("search_directory").and_then(Value::as_str).filter(|directory| !directory.is_empty()) {
        args.insert("search_directories".into(), json!([directory]));
    }
    if let Some((from, to)) = values.get("choice").and_then(Value::as_str).and_then(|choice| choice.split_once('\t')) {
        args.insert("replacements".into(), json!([{ "from": from, "to": to }]));
    }
    args
}
