// Port of KiCad 10.0.8 eeschema/dialogs/dialog_sch_find.cpp as the Find and Replace dialog of the schematic editor,
// with SCH_FIND_REPLACE_TOOL::FindNext (eeschema/tools/sch_find_replace_tool.cpp) over the matches of the query
// `schematic.find`.

use std::collections::{HashMap, HashSet};

use kelvin_engine::core::{ArgDef, ArgKind, Call};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::settings::eeschema_settings::{EeschemaSettings, new_eeschema_settings};
use rune::{KeyEvent, Tx};
use serde_json::{Value, json};

use super::{on, text};
use crate::dialogs::{Button, Control, Dialog, Values, no_check, save_app_settings, title_key, unchanged};
use crate::shell::State;
use crate::shell::keymap::{Action, Area};
use crate::shell::palette::form::{self, Form};

const PLAIN: i32 = 0;
const WHOLE_WORD: i32 = 1;
const WILDCARD: i32 = 2;

static CONTROLS: [Control; 8] = [
    Control::new(ArgDef::new("find", ArgKind::Text, "").required(), "Search for", "").help("Text with optional wildcards"),
    Control::new(ArgDef::new("replace", ArgKind::Text, "").default("\"\""), "Replace with", ""),
    Control::new(ArgDef::new("match_case", ArgKind::Bool, "").default("false"), "Match case", ""),
    Control::new(ArgDef::new("whole_word", ArgKind::Bool, "").default("false"), "Whole words only", ""),
    Control::new(ArgDef::new("search_all_pins", ArgKind::Bool, "").default("false"), "Search pin names and numbers", ""),
    Control::new(ArgDef::new("search_all_fields", ArgKind::Bool, "").default("false"), "Include hidden fields", ""),
    Control::new(ArgDef::new("current_sheet_only", ArgKind::Bool, "").default("false"), "Search the current sheet only", ""),
    Control::new(ArgDef::new("replace_references", ArgKind::Bool, "").default("false"), "Replace matches in reference designators", ""),
];

static BUTTONS: [Button; 2] = [Button { label: "Find", press: find }, Button { label: "Replace", press: replace }];

pub static FIND_REPLACE: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Find and Replace",
    command: "schematic.replace_all",
    controls: &CONTROLS,
    args,
    renamed: &[("mode", "whole_word"), ("document", "current_sheet_only")],
    shown: |_, _| true,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "Replace All",
    buttons: &BUTTONS,
    default: Some(0),
    modeless: true,
    selection: false,
    load,
    closed,
};

#[derive(Default)]
pub struct Tool {
    after: Option<Value>,
    last: String,
    pub pcb: Box<PcbFind>,
}

#[derive(Default)]
pub struct PcbFind {
    pub hit: Option<(String, String)>,
    pub text: String,
}

fn args(values: &Values, form: &Form) -> Values {
    let mut args = Values::new();
    for name in ["find", "replace", "match_case", "search_all_fields", "replace_references"] {
        if let Some(value) = values.get(name) {
            args.insert(name.into(), value.clone());
        }
    }
    args.insert("mode".into(), json!(if on(values, "whole_word") { "whole_word" } else { "plain" }));
    if on(values, "current_sheet_only")
        && let Some(document) = &form.document
    {
        args.insert("document".into(), json!(document));
    }
    args
}

fn load(s: &State, form: &mut Form) {
    let cfg = &s.ui.eeschema;
    let params = &cfg.base.params;
    form.fill("find", &params.find_replace_find_string);
    form.fill("replace", &params.find_replace_replace_string);
    form.toggle("match_case", params.find_replace_match_case);
    form.toggle("whole_word", params.find_replace_match_mode == WHOLE_WORD);
    form.toggle("search_all_fields", cfg.find_replace_search_all_fields);
    form.toggle("search_all_pins", cfg.find_replace_search_all_pins);
    form.toggle("current_sheet_only", cfg.find_replace_search_current_sheet_only);
    form.toggle("replace_references", cfg.find_replace_replace_references);
}

fn store(s: &mut State, values: &Values) {
    let cfg = &mut s.ui.eeschema;
    cfg.base.params.find_replace_find_string = text(values, "find").to_owned();
    cfg.base.params.find_replace_replace_string = text(values, "replace").to_owned();
    cfg.base.params.find_replace_match_case = on(values, "match_case");
    cfg.base.params.find_replace_match_mode = if on(values, "whole_word") { WHOLE_WORD } else { PLAIN };
    cfg.find_replace_search_all_fields = on(values, "search_all_fields");
    cfg.find_replace_search_all_pins = on(values, "search_all_pins");
    cfg.find_replace_search_current_sheet_only = on(values, "current_sheet_only");
    cfg.find_replace_replace_references = on(values, "replace_references");
}

fn closed(s: &mut State, values: &Values) {
    store(s, values);
    save_app_settings(new_eeschema_settings, &s.ui.eeschema);
}

fn find(s: &mut State) {
    if let Some(values) = s.palette.form.as_ref().map(Form::values) {
        store(s, &values);
    }
    next(s, false);
}

fn replace(s: &mut State) {
    if let Some(values) = s.palette.form.as_ref().map(Form::values) {
        store(s, &values);
    }
    replace_and_find_next(s);
}

pub fn replace_and_find_next(s: &mut State) {
    if s.ui.eeschema.base.params.find_replace_find_string.is_empty() {
        crate::dialogs::open(s, &FIND_REPLACE);
        return;
    }
    let Some(hit) = s.find.after.clone() else { return };
    let mut args = query(&s.ui.eeschema);
    if let Some(fields) = args.as_object_mut() {
        fields.remove("search_all_pins");
    }
    args["replace"] = json!(s.ui.eeschema.base.params.find_replace_replace_string);
    args["replace_references"] = json!(s.ui.eeschema.find_replace_replace_references);
    for key in ["document", "sheet", "item"] {
        args[key] = hit[key].clone();
    }
    if hit["kind"] == "field" {
        args["field"] = hit["name"].clone();
    }
    let before = matches_now(s);
    let call = Call { command: "schematic.replace".into(), args };
    if let Err(error) = s.engine_apply(call) {
        s.toast("Replace", error, false);
        return;
    }
    let after = matches_now(s);
    let at = before.iter().position(|m| *m == hit).unwrap_or(0);
    s.find.after = before[..at].iter().rev().find(|m| after.contains(m)).cloned();
    next(s, false);
}

fn matches_now(s: &State) -> Vec<Value> {
    let Some(engine) = s.engine.as_ref() else { return Vec::new() };
    match engine.query("schematic.find", &query(&s.ui.eeschema)) {
        Ok(mut answer) => answer["matches"].as_array_mut().map(|list| list.drain(..).map(found).collect()).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub struct Bar {
    pub find: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub wildcards: bool,
    pub hidden: bool,
    pub pins: bool,
    pub sheet_only: bool,
    pub references: bool,
}

pub fn bar_settings(s: &State) -> Bar {
    let (cfg, params) = (&s.ui.eeschema, &s.ui.eeschema.base.params);
    Bar {
        find: params.find_replace_find_string.clone(),
        match_case: params.find_replace_match_case,
        whole_word: params.find_replace_match_mode == WHOLE_WORD,
        wildcards: params.find_replace_match_mode == WILDCARD,
        hidden: cfg.find_replace_search_all_fields,
        pins: cfg.find_replace_search_all_pins,
        sheet_only: cfg.find_replace_search_current_sheet_only,
        references: cfg.find_replace_replace_references,
    }
}

pub fn bar_store(s: &mut State, bar: &Bar) {
    let cfg = &mut s.ui.eeschema;
    cfg.base.params.find_replace_find_string = bar.find.clone();
    cfg.base.params.find_replace_match_case = bar.match_case;
    cfg.base.params.find_replace_match_mode = if bar.whole_word { WHOLE_WORD } else if bar.wildcards { WILDCARD } else { PLAIN };
    cfg.find_replace_search_all_fields = bar.hidden;
    cfg.find_replace_search_all_pins = bar.pins;
    cfg.find_replace_search_current_sheet_only = bar.sheet_only;
    cfg.find_replace_replace_references = bar.references;
}

pub fn bar_search(s: &mut State, bar: &Bar, reversed: bool) -> Option<(usize, usize)> {
    bar_store(s, bar);
    next(s, reversed);
    position(s)
}

pub fn position(s: &State) -> Option<(usize, usize)> {
    let hit = s.find.after.clone()?;
    let all = matches_now(s);
    Some((all.iter().position(|m| *m == hit)? + 1, all.len()))
}

pub fn bar_replace(s: &mut State, replace: &str, all: bool) -> Option<usize> {
    s.ui.eeschema.base.params.find_replace_replace_string = replace.to_owned();
    if !all {
        if s.find.after.is_none() {
            next(s, false);
        } else {
            replace_and_find_next(s);
        }
        return None;
    }
    let mut args = query(&s.ui.eeschema);
    if let Some(fields) = args.as_object_mut() {
        fields.remove("search_all_pins");
    }
    args["replace"] = json!(replace);
    args["replace_references"] = json!(s.ui.eeschema.find_replace_replace_references);
    if s.ui.eeschema.find_replace_search_current_sheet_only {
        args["document"] = json!(form::sheet_of(s).0);
    }
    let changed = match s.engine_apply(Call { command: "schematic.replace_all".into(), args }) {
        Ok(applied) => applied.map_or(0, |(_, count)| count),
        Err(error) => {
            s.toast("Replace", error, false);
            return None;
        }
    };
    s.find.after = None;
    Some(changed)
}

pub fn bar_closed(s: &State) {
    save_app_settings(new_eeschema_settings, &s.ui.eeschema);
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !s.palette.form.as_ref().and_then(|f| f.dialog).is_some_and(|d| std::ptr::eq(d, &FIND_REPLACE)) {
        return false;
    }
    let reversed = match s.keymap.action(ev, tx, Area::Schematic) {
        Some(Action::FindNext) => false,
        Some(Action::FindPrevious) => true,
        _ => return false,
    };
    tx.instant();
    if let Some(values) = s.palette.form.as_ref().map(Form::values) {
        store(s, &values);
    }
    next(s, reversed);
    true
}

fn query(cfg: &EeschemaSettings) -> Value {
    let params = &cfg.base.params;
    let mode = match params.find_replace_match_mode {
        WHOLE_WORD => "whole_word",
        WILDCARD => "wildcard",
        _ => "plain",
    };
    json!({
        "find": params.find_replace_find_string,
        "mode": mode,
        "match_case": params.find_replace_match_case,
        "search_all_fields": cfg.find_replace_search_all_fields,
        "search_all_pins": cfg.find_replace_search_all_pins,
    })
}

fn found(mut value: Value) -> Value {
    if let Some(fields) = value.as_object_mut() {
        fields.remove("text");
    }
    value
}

fn sheet_of(found: &Value) -> &str {
    found["sheet"].as_str().unwrap_or_default()
}

pub fn next(s: &mut State, reversed: bool) {
    let find = s.ui.eeschema.base.params.find_replace_find_string.clone();
    if find.is_empty() {
        crate::dialogs::open(s, &FIND_REPLACE);
        return;
    }
    let Some(current) = s.sheets.as_ref().map(|sheets| sheets.entries[sheets.current].path.clone()) else { return };
    let Some(engine) = s.engine.as_ref() else { return };
    if s.find.after.as_ref().is_some_and(|after| sheet_of(after) != current) || find != s.find.last {
        s.find.after = None;
        s.find.last = find;
    }
    let mut matches: Vec<Value> = match engine.query("schematic.find", &query(&s.ui.eeschema)) {
        Ok(mut answer) => answer["matches"].as_array_mut().map(|list| list.drain(..).map(found).collect()).unwrap_or_default(),
        Err(error) => {
            s.toast("Find", error.to_string(), false);
            return;
        }
    };
    if reversed {
        matches.reverse();
    }
    let Some(sheets) = s.sheets.as_ref() else { return };
    let rank: HashMap<&str, usize> = sheets.page_order().into_iter().enumerate().map(|(rank, k)| (sheets.entries[k].path.as_str(), rank)).collect();
    let here = rank.get(current.as_str()).copied().unwrap_or(0);
    let later = |m: &Value| rank.get(sheet_of(m)).is_some_and(|&r| if reversed { r < here } else { r > here });
    let all_sheets = !s.ui.eeschema.find_replace_search_current_sheet_only;
    let mut after = s.find.after.clone();
    let mut wrapped = false;
    let mut hit = None;
    for attempt in 0..2 {
        if attempt == 1 {
            if after.is_none() {
                break;
            }
            after = None;
            wrapped = true;
        }
        let fresh = after.is_none();
        if attempt == 0 || !all_sheets {
            let past = after.as_ref().map_or(0, |a| matches.iter().position(|m| m == a).map_or(matches.len(), |i| i + 1));
            hit = matches[past..].iter().find(|m| sheet_of(m) == current).cloned();
        }
        if hit.is_none() && all_sheets {
            hit = matches.iter().find(|m| fresh || later(m)).cloned();
        }
        if hit.is_some() {
            break;
        }
    }
    let Some(hit) = hit else {
        s.find.after = None;
        s.toast("Find", "No matches found.", false);
        return;
    };
    let sheet = sheets.entries.iter().position(|e| e.path == sheet_of(&hit));
    if let Some(index) = sheet {
        s.go_to_sheet(index);
    }
    if let Some(id) = hit["item"].as_str().and_then(Kiid::parse) {
        s.set_selection(HashSet::from([id]));
        s.focus_on_selection();
    }
    s.find.after = Some(hit);
    let (document, page) = form::sheet_of(s);
    if let Some(form) = s.palette.form.as_mut() {
        (form.document, form.page) = (document, page);
    }
    if wrapped {
        s.toast("Find", if all_sheets { "Reached end of schematic." } else { "Reached end of sheet." }, false);
    }
}

#[cfg(test)]
impl State {
    pub fn find_after_item(&self) -> Option<String> {
        self.find.after.as_ref().and_then(|hit| hit["item"].as_str()).map(str::to_owned)
    }
}
