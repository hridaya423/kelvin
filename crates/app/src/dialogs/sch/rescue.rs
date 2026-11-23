// Port of KiCad 10.0.8 eeschema/dialogs/dialog_rescue_each.cpp (DIALOG_RESCUE_EACH, the Project Rescue Helper), RESCUER::RescueProject
// (eeschema/project_rescue.cpp) as SCH_EDITOR_CONTROL::RescueSymbols runs it, and eeschema/dialogs/dialog_symbol_remap.cpp (DIALOG_SYMBOL_REMAP).

use kelvin_engine::core::{ArgDef, ArgKind};
use serde_json::Value;

use crate::dialogs::{Control, Dialog, Values, no_check, no_load, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{Form, Pick};

static RESCUE_CONTROLS: [Control; 1] = [Control::new(ArgDef::new("symbols", ArgKind::Texts, ""), "Symbols to update", "Accept")];

pub static RESCUE_SYMBOLS: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Project Rescue Helper",
    command: "project.rescue_symbols",
    controls: &RESCUE_CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Rescue Symbols",
    buttons: &[],
    default: None,
    modeless: false,
    selection: false,
    load: no_load,
    closed: none_rescued,
};

pub static REMAP_SYMBOLS: Dialog = Dialog {
    report: "Remap report",
    idle: "This schematic currently uses the project symbol library list look up method for loading library symbols.  KiCad will attempt to map the existing symbols to use the new symbol library table.  Remapping will change some project files and schematics may not be compatible with older versions of KiCad.  All files that are changed will be backed up to the \"rescue-backup\" folder in the project folder should you need to revert any changes.  If you choose to skip this step, you will be responsible for manually remapping the symbols.",
    title: "Remap Symbols",
    command: "project.remap_symbols",
    controls: &[],
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Remap Symbols",
    buttons: &[],
    default: None,
    modeless: true,
    selection: false,
    load: no_load,
    closed: |_, _| {},
};

fn args(values: &Values, _: &Form) -> Values {
    values.clone()
}

fn none_rescued(s: &mut State, values: &Values) {
    if values.get("symbols").and_then(Value::as_array).is_some_and(Vec::is_empty) {
        s.toast("Project Rescue Helper", "No symbols were rescued.", false);
    }
}

fn label(row: &Value) -> String {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let instances: Vec<String> = row["instances"].as_array().into_iter().flatten().map(|instance| format!("{} {}", text(&instance["reference"]), text(&instance["value"])).trim_end().to_owned()).collect();
    format!("{}\nInstances of this symbol ({} items): {}", text(&row["action"]), instances.len(), instances.join(", "))
}

pub fn open_rescue(s: &mut State) {
    let Some(answer) = s.engine.as_ref().and_then(|engine| engine.query("project.rescue_candidates", &Value::Null).ok()) else { return };
    let candidates = answer["candidates"].as_array().cloned().unwrap_or_default();
    if candidates.is_empty() {
        s.toast("Project Rescue Helper", "This project has nothing to rescue.", false);
        return;
    }
    crate::dialogs::open(s, &RESCUE_SYMBOLS);
    let picks: Vec<Pick> = candidates
        .iter()
        .map(|row| Pick { label: label(row), value: row["symbol"].as_str().unwrap_or_default().to_owned(), color: None })
        .collect();
    let ticked = vec![true; picks.len()];
    if let Some(form) = s.palette.form.as_mut() {
        form.set_ticks("symbols", picks, ticked);
    }
}
