// Port of KiCad 10.0.8 common/dialogs/dialog_assign_netclass_base.cpp as SCH_EDITOR_CONTROL::AssignNetclass
// (eeschema/tools/sch_editor_control.cpp) shows it, and as BOARD_EDITOR_CONTROL::AssignNetclass (pcbnew/tools/board_editor_control.cpp)
// shows it for the board.

use std::collections::HashSet;

use kelvin_engine::core::{ArgDef, ArgKind, Call, DocId};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::sch::connectivity::netclass::Matcher;
use kelvin_engine::sch::screen::SchItem;
use serde_json::{Value, json};

use super::text;
use crate::dialogs::{Control, Dialog, Values, no_check, title_key};
use crate::shell::{State, View};
use crate::shell::palette::form::{self, Form};

pub fn note(view: View) -> &'static str {
    if view == View::Board { "Note: complete netclass assignments can be edited in Board Setup > Project." } else { "Note: complete netclass assignments can be edited in Schematic Setup > Project." }
}

static CONTROLS: [Control; 2] = [
    Control::new(ArgDef::new("pattern", ArgKind::Text, "").required(), "Pattern", ""),
    Control::new(ArgDef::new("netclass", ArgKind::Text, "").required(), "Net class", ""),
];

pub static ASSIGN_NETCLASS: Dialog = Dialog {
    report: "Currently matching nets",
    idle: "No net matches the pattern.",
    title: "Assign Netclass",
    command: "netclass.assign",
    controls: &CONTROLS,
    args,
    renamed: &[("patterns", "pattern")],
    shown: |_, _| true,
    changed,
    key: title_key,
    check: no_check,
    apply: "OK",
    buttons: &[],
    default: None,
    modeless: false,
    selection: true,
    load,
    closed: restore,
};

fn args(values: &Values, _: &Form) -> Values {
    let mut args = Values::new();
    args.insert("patterns".into(), json!([text(values, "pattern")]));
    args.insert("netclass".into(), json!(text(values, "netclass")));
    args
}

fn query_name(s: &State) -> &'static str {
    if s.ui.view == View::Board { "board.netclass_assignment" } else { "schematic.netclass_assignment" }
}

fn query_args(form: &Form) -> Value {
    let mut args = json!({ "ids": form.ids });
    if let Some(page) = &form.page {
        args["page"] = json!(page);
    }
    args
}

pub fn open(s: &mut State) {
    let ids: Vec<String> = s.shown_selection().iter().map(ToString::to_string).collect();
    if ids.is_empty() {
        s.toast(ASSIGN_NETCLASS.title, "No nets selected.", false);
        return;
    }
    let mut args = json!({ "ids": ids });
    if s.ui.view == View::Schematic {
        if let Some(page) = form::sheet_of(s).1 {
            args["page"] = json!(page);
        }
    }
    match s.engine.as_ref().map(|engine| engine.query(query_name(s), &args)) {
        Some(Err(error)) => s.toast(ASSIGN_NETCLASS.title, s.refusal_words(&error), false),
        Some(Ok(answer)) => {
            if s.ui.view == View::Board {
                let names: Vec<String> = answer["patterns"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
                select_nets(s, &names);
            }
            crate::dialogs::open(s, &ASSIGN_NETCLASS);
        }
        None => {}
    }
}

fn load(s: &State, form: &mut Form) {
    let Some(answer) = s.engine.as_ref().and_then(|engine| engine.query(query_name(s), &query_args(form)).ok()) else { return };
    let names = |key: &str| -> Vec<String> { answer[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect() };
    let classes = names("netclasses");
    if let Some(field) = form.fields.iter_mut().find(|field| field.def.name == "netclass") {
        field.set_choices(&classes, (!classes.is_empty()).then(|| classes.len().min(2) - 1));
    }
    form.fill("pattern", answer["pattern"].as_str().unwrap_or_default());
    form.pool = names("candidates");
    changed(form, "pattern");
}

fn changed(form: &mut Form, name: &str) {
    if name != "pattern" {
        return;
    }
    let values = form.values();
    let pattern = text(&values, "pattern");
    form.messages = match pattern.is_empty() {
        true => Vec::new(),
        false => {
            let matcher = Matcher::new(pattern);
            form.pool.iter().filter(|net| matcher.starts_with(net, &net.chars().collect::<Vec<_>>())).map(|net| ("info".to_owned(), net.clone())).collect()
        }
    };
}

pub fn sync_highlight(s: &mut State) {
    let names: Option<Vec<String>> = s.palette.form.as_ref().filter(|form| form.dialog.is_some_and(|dialog| dialog.command == ASSIGN_NETCLASS.command)).map(|form| form.messages.iter().map(|(_, net)| net.clone()).collect());
    let Some(names) = names else { return };
    light(s, &names);
}

fn select_nets(s: &mut State, names: &[String]) {
    let Some(engine) = s.engine.as_ref() else { return };
    let ids: HashSet<Kiid> = names
        .iter()
        .filter_map(|name| engine.query("board.select_net", &json!({ "net": name })).ok())
        .flat_map(|answer| answer["ids"].as_array().cloned().unwrap_or_default())
        .filter_map(|id| Kiid::parse(id.as_str()?))
        .collect();
    s.set_selection(ids);
}

fn light(s: &mut State, names: &[String]) {
    if s.ui.view == View::Board {
        select_nets(s, names);
        return;
    }
    let (Some(engine), Some(sheets)) = (s.engine.as_ref(), s.sheets.as_mut()) else { return };
    let Some(schematic) = engine.design().schematic.as_ref() else { return };
    if names.is_empty() {
        let current = sheets.highlighted.clone();
        sheets.highlight(schematic, engine.project.as_ref(), current);
    } else {
        sheets.highlight_matches(schematic, engine.project.as_ref(), names);
    }
    s.rebuild_sheet();
}

fn restore(s: &mut State, _: &Values) {
    if s.ui.view == View::Schematic {
        light(s, &[]);
    }
}

pub fn first_label_on_sheet(s: &State) -> Option<Kiid> {
    let shown: HashSet<Kiid> = s.sheets.as_ref()?.items.iter().map(|item| item.uuid).collect();
    let design = s.engine.as_ref()?.design();
    design.documents().into_iter().filter(|doc| matches!(doc, DocId::Screen(_))).flat_map(|doc| design.screen(doc).items.iter()).find_map(|item| match item {
        SchItem::Label(label) if shown.contains(&label.uuid) => Some(label.uuid),
        _ => None,
    })
}

pub fn scene_wide(s: &mut State) {
    scene(s);
    if let Some(form) = s.palette.form.as_mut() {
        form.fill("pattern", "/PC-*");
    }
    form::changed(s, "pattern");
}

pub fn scene(s: &mut State) {
    s.set_view(View::Schematic);
    let classes = json!({ "classes": [{ "name": "Default" }, { "name": "Power" }, { "name": "Signal" }], "patterns": [] });
    if let Some(engine) = s.engine.as_mut() {
        let _ = engine.apply_batch(&[Call { command: "net_classes.set".into(), args: classes }]);
    }
    s.selected = first_label_on_sheet(s).into_iter().collect();
    open(s);
}

pub fn scene_board(s: &mut State) {
    s.set_view(View::Board);
    let classes = json!({ "classes": [{ "name": "Default" }, { "name": "Power" }, { "name": "Signal" }], "patterns": [] });
    if let Some(engine) = s.engine.as_mut() {
        let _ = engine.apply_batch(&[Call { command: "net_classes.set".into(), args: classes }]);
    }
    let track = s.engine.as_ref().and_then(|engine| {
        let board = engine.design().pcb();
        board.tracks.iter().find_map(|track| match track {
            BoardTrack::Track(track) => usize::try_from(track.net).ok().filter(|&code| !board.nets[code].is_empty() && !board.nets[code].starts_with("Net-(")).map(|_| track.uuid),
            BoardTrack::Via(_) => None,
        })
    });
    s.selected = track.into_iter().collect();
    open(s);
}
