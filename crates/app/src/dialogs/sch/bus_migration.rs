// Port of KiCad 10.0.8 eeschema/dialogs/dialog_migrate_buses.cpp (the list of buses with several vector bus labels, the proposed new labels and Accept Name), as SCH_EDIT_FRAME::OpenProjectFiles (eeschema/files-io.cpp) shows it after a load.

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::{Value, json};

use super::text;
use crate::dialogs::{Control, Dialog, no_check, no_close, title_key};
use crate::dialogs::Values;
use crate::shell::palette::form::Form;
use crate::shell::palette::form_report::Details;
use crate::shell::{State, View};

static CONTROLS: [Control; 2] = [
    Control::new(ArgDef::new("entry", ArgKind::Text, ""), "Bus", "").help("The bus whose vector bus labels conflict, with the sheet that holds it."),
    Control::new(ArgDef::new("text", ArgKind::Text, ""), "New label", "").help("The name that every label of the bus takes."),
];

pub static MIGRATE_BUSES: Dialog = Dialog {
    report: "Status",
    idle: "No bus is updated yet.",
    title: "Migrate Buses",
    command: "bus_migration.apply",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed,
    key: title_key,
    check: no_check,
    apply: "Accept Name",
    buttons: &[],
    default: None,
    modeless: true,
    selection: false,
    load,
    closed: no_close,
};

fn migrations(s: &State) -> Vec<Value> {
    let answer = s.engine.as_ref().and_then(|engine| engine.query("schematic.bus_migrations", &json!({})).ok());
    answer.and_then(|answer| answer["migrations"].as_array().cloned()).unwrap_or_default()
}

fn entry_label(entry: &Value) -> String {
    let labels: Vec<&str> = entry["labels"].as_array().into_iter().flatten().filter_map(|label| label["text"].as_str()).collect();
    format!("{}: {}", entry["path"].as_str().unwrap_or_default(), labels.join(", "))
}

pub fn open(s: &mut State) {
    let Some(first) = migrations(s).into_iter().next() else {
        s.toast(MIGRATE_BUSES.title, "No bus needs migration.", false);
        return;
    };
    s.set_view(View::Schematic);
    if let Some(sheet) = first["sheet"].as_u64() {
        s.go_to_sheet(sheet as usize);
    }
    crate::dialogs::open(s, &MIGRATE_BUSES);
}

pub fn open_after_load(s: &mut State) {
    if !crate::dialogs::session_only() && !migrations(s).is_empty() {
        open(s);
    }
}

fn load(s: &State, form: &mut Form) {
    let entries = migrations(s);
    let labels: Vec<String> = entries.iter().map(entry_label).collect();
    if let Some(field) = form.fields.iter_mut().find(|field| field.def.name == "entry") {
        field.set_choices(&labels, (!labels.is_empty()).then_some(0));
    }
    form.pool = entries.iter().map(Value::to_string).collect();
    let rows = entries
        .iter()
        .map(|entry| {
            let conflicting: Vec<&str> = entry["labels"].as_array().into_iter().flatten().filter_map(|label| label["text"].as_str()).collect();
            [entry["path"].as_str().unwrap_or_default().to_owned(), conflicting.join(", "), entry["proposals"][0].as_str().unwrap_or_default().to_owned(), "Needs migration".to_owned()]
        })
        .collect();
    form.details = Some(Details::table("Buses that need migration", ["Sheet", "Conflicting Labels", "New Label", "Status"], rows));
    changed(form, "entry");
}

fn selected(form: &Form) -> Option<Value> {
    let values = form.values();
    let wanted = text(&values, "entry").to_owned();
    form.pool.iter().filter_map(|entry| serde_json::from_str::<Value>(entry).ok()).find(|entry| entry_label(entry) == wanted)
}

pub fn sync_sheet(s: &mut State, name: &str) {
    if name != "entry" {
        return;
    }
    let Some(form) = s.palette.form.as_ref().filter(|form| form.dialog.is_some_and(|dialog| dialog.command == MIGRATE_BUSES.command)) else { return };
    let Some(entry) = selected(form) else { return };
    let sheet = entry["sheet"].as_u64();
    let driver = entry["driver_at"].as_array().and_then(|at| Some([at.first()?.as_f64()?, at.get(1)?.as_f64()?]));
    if let Some(sheet) = sheet {
        s.go_to_sheet(sheet as usize);
    }
    if let Some(at) = driver {
        s.focus_on_location(at);
    }
}

fn changed(form: &mut Form, name: &str) {
    if name != "entry" {
        return;
    }
    let proposals: Vec<String> = selected(form).map(|entry| entry["proposals"].as_array().into_iter().flatten().filter_map(|text| text.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    if let Some(field) = form.fields.iter_mut().find(|field| field.def.name == "text") {
        field.set_choices(&proposals, (!proposals.is_empty()).then_some(0));
    }
}

fn args(values: &Values, form: &Form) -> Values {
    let ids: Vec<Value> = selected(form).map(|entry| entry["labels"].as_array().into_iter().flatten().map(|label| label["id"].clone()).collect()).unwrap_or_default();
    let mut args = Values::new();
    args.insert("ids".into(), Value::Array(ids));
    args.insert("text".into(), json!(text(values, "text")));
    args
}

const ROOT: &str = "dddddddd-0000-4000-8000-0000000000ff";

pub fn sample_project(name: &str, labels: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-bus-migration-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.kicad_pro"), "{}").unwrap();
    let items: String = labels
        .iter()
        .enumerate()
        .map(|(i, (text, id))| format!("(label \"{text}\" (at {} 25.4 0) (effects (font (size 1.27 1.27)) (justify left bottom)) (uuid \"{id}\"))", 30.48 + 30.48 * i as f64))
        .collect();
    std::fs::write(
        dir.join("t.kicad_sch"),
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{ROOT}\") (paper \"A4\") (lib_symbols) \
             (bus (pts (xy 25.4 25.4) (xy 76.2 25.4)) (stroke (width 0) (type default)) (uuid \"dddddddd-0000-4000-8000-000000000009\")) {items} (embedded_fonts no))\n"
        ),
    )
    .unwrap();
    dir.join("t.kicad_pro")
}

pub fn scene(s: &mut State) {
    let path = sample_project("scene", &[("DATA[0..7]", "dddddddd-0000-4000-8000-000000000001"), ("ADR[0..7]", "dddddddd-0000-4000-8000-000000000002")]);
    if let Ok(opened) = crate::shell::open::open(&path, s.look(), None) {
        s.install(opened);
    }
    s.set_view(View::Schematic);
    open(s);
}

pub fn scene_accepted(s: &mut State) {
    scene(s);
    crate::shell::palette::form::apply(s);
}
