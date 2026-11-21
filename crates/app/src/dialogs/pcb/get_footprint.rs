// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_get_footprint_by_name.cpp and EDIT_TOOL::GetAndPlace (pcbnew/tools/edit_tool.cpp): the reference designator of a footprint, then the footprint is selected and carried by the move tool with its origin at the pointer.

use std::collections::HashSet;

use kelvin_engine::core::{ArgDef, ArgKind, Call};
use kelvin_engine::kiid::Kiid;
use serde_json::{Value, json};

use crate::dialogs::{Button, Control, Dialog, Picker, Values, no_check, no_close, no_load, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{self, Form};

static CONTROLS: [Control; 1] = [Control::new(ArgDef::new("reference", ArgKind::Text, "").required(), "Reference designator", "").picker(Picker::References("None")).help("Choose from the available footprints or type the reference.")];

static BUTTONS: [Button; 1] = [Button { label: "Get and Move", press: get_and_move }];

pub static GET_FOOTPRINT: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Get and Move Footprint",
    command: "board.find_footprint",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "",
    buttons: &BUTTONS,
    default: Some(0),
    modeless: false,
    selection: false,
    load: no_load,
    closed: no_close,
};

fn args(values: &Values, _: &Form) -> Values {
    let mut args = Values::new();
    args.insert("reference".into(), values.get("reference").cloned().unwrap_or_else(|| json!("")));
    args
}

fn get_and_move(s: &mut State) {
    let Some(form) = s.palette.form.as_ref() else { return };
    let args = args(&form.values(), form);
    if let Err(error) = s.engine_apply(Call { command: "board.find_footprint".into(), args: Value::Object(args) }) {
        s.toast("Get and Move Footprint", error, false);
        return;
    }
    let Some(id) = s.last_output["id"].as_str().and_then(Kiid::parse) else { return };
    form::close(s);
    s.set_net(None);
    s.set_selection(HashSet::from([id]));
    s.focus_on_selection();
    s.start_move_at_origin();
}
