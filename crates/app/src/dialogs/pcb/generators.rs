// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_generators.cpp (the list of generators, Rebuild Selected, Rebuild this type, Rebuild All).

use kelvin_engine::core::{ArgDef, ArgKind, Call};
use serde_json::json;

use crate::dialogs::{Button, Control, Dialog, Picker, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::Form;

static CONTROLS: [Control; 1] = [Control::new(ArgDef::new("generator", ArgKind::Text, ""), "Generator", "Generators").picker(Picker::Generators("None"))];

static BUTTONS: [Button; 2] = [Button { label: "Rebuild selected", press: rebuild_selected }, Button { label: "Rebuild this type", press: rebuild_type }];

pub static GENERATORS: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Generator Objects",
    command: "board.regenerate_generators",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Rebuild all",
    buttons: &BUTTONS,
    default: None,
    modeless: false,
    selection: false,
    load: no_load,
    closed: no_close,
};

fn args(_: &Values, _: &Form) -> Values {
    Values::new()
}

fn shown(_: &Values, _: &str) -> bool {
    true
}

fn chosen(s: &State) -> Option<String> {
    let value = s.palette.form.as_ref()?.values().get("generator")?.as_str()?.to_owned();
    (!value.is_empty()).then_some(value)
}

fn rebuild(s: &mut State, ids: Vec<String>) {
    if !ids.is_empty() {
        s.engine_call(Call { command: "board.regenerate_generators".into(), args: json!({ "ids": ids }) });
    }
}

fn rebuild_selected(s: &mut State) {
    let ids = chosen(s).into_iter().collect();
    rebuild(s, ids);
}

fn rebuild_type(s: &mut State) {
    let Some(id) = chosen(s) else { return };
    let ids = s
        .engine
        .as_ref()
        .and_then(|engine| engine.design().board.as_ref().map(|(_, board)| board))
        .map(|board| {
            let name = board.generators.iter().find(|generator| generator.uuid.to_string() == id).map(|generator| generator.name.as_str());
            board.generators.iter().filter(|generator| Some(generator.name.as_str()) == name).map(|generator| generator.uuid.to_string()).collect()
        })
        .unwrap_or_default();
    rebuild(s, ids);
}
