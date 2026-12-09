// Port of KiCad 10.0.8 common/dialog_shim.cpp (SaveControlState, LoadControlState) for the dialogs that set the
// arguments of one engine command.

pub mod page_settings;
pub mod pcb;
pub mod sch;

use std::collections::HashMap;
use std::path::Path;

use kelvin_engine::core::ArgDef;
use kelvin_engine::properties::CoordType;
use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::common_settings::new_common_settings;
use kelvin_engine::settings::json_settings::JsonSettings;
use kelvin_engine::settings::maintenance::unreadable_settings;
use kelvin_engine::settings::params::Params;
use serde_json::{Map, Value};

use crate::shell::State;
use crate::shell::palette::form::{self, Form};

pub type Values = Map<String, Value>;

pub(crate) fn text<'a>(values: &'a Values, name: &str) -> &'a str {
    values.get(name).and_then(Value::as_str).unwrap_or_default()
}

pub(crate) fn on(values: &Values, name: &str) -> bool {
    values.get(name) == Some(&Value::Bool(true))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Picker {
    None,
    Layer(&'static str),
    Copper(&'static str),
    NonCopper(&'static str),
    Net(&'static str),
    NetClass(&'static str),
    Font(&'static str),
    Sheets(&'static str),
    Groups(&'static str),
    ComponentClasses(&'static str),
    Footprints(&'static str),
    References,
    Lengths(&'static [i32]),
    Colors(&'static str),
    DrawingSheets(&'static str),
    LibrarySymbols(&'static str),
}

#[derive(Clone, Copy)]
pub struct Control {
    pub def: ArgDef,
    pub label: &'static str,
    pub section: &'static str,
    pub help: &'static str,
    pub choices: &'static [&'static str],
    pub beside: Option<(usize, &'static str)>,
    pub picker: Picker,
    pub source: Option<usize>,
    pub row: Option<usize>,
    pub zone: Option<usize>,
    pub three_state: bool,
    pub coord: CoordType,
    pub read_only: bool,
    pub browse: Option<fn(&mut State)>,
}

impl Control {
    pub const fn new(def: ArgDef, label: &'static str, section: &'static str) -> Control {
        Control { def, label, section, help: "", choices: &[], beside: None, picker: Picker::None, source: None, row: None, zone: None, three_state: false, coord: CoordType::NotACoord, read_only: false, browse: None }
    }

    pub const fn help(self, help: &'static str) -> Control {
        Control { help, ..self }
    }

    pub const fn choices(self, choices: &'static [&'static str]) -> Control {
        Control { choices, ..self }
    }

    pub const fn coord(self, coord: CoordType) -> Control {
        Control { coord, ..self }
    }

    pub const fn picker(self, picker: Picker) -> Control {
        Control { picker, ..self }
    }

    pub const fn browse(self, press: fn(&mut State)) -> Control {
        Control { browse: Some(press), ..self }
    }

    pub const fn read_only(self) -> Control {
        Control { read_only: true, ..self }
    }

    pub const fn three_state(self) -> Control {
        Control { three_state: true, ..self }
    }

    pub const fn source(self, copper: usize) -> Control {
        Control { source: Some(copper), ..self }
    }

    pub const fn row(self, layer: usize) -> Control {
        Control { row: Some(layer), ..self }
    }

    pub const fn zone(self, row: usize) -> Control {
        Control { zone: Some(row), ..self }
    }

    pub const fn beside(self, choice: usize, input: &'static str) -> Control {
        Control { beside: Some((choice, input)), ..self }
    }
}

pub struct Button {
    pub label: &'static str,
    pub press: fn(&mut State),
}

pub struct Dialog {
    pub report: &'static str,
    pub idle: &'static str,
    pub title: &'static str,
    pub command: &'static str,
    pub controls: &'static [Control],
    pub args: fn(&Values, &Form) -> Values,
    pub renamed: &'static [(&'static str, &'static str)],
    pub shown: fn(&Values, &str) -> bool,
    pub changed: fn(&mut Form, &str),
    pub key: fn(&Form) -> String,
    pub check: fn(&Values) -> Option<(&'static str, String)>,
    pub apply: &'static str,
    pub buttons: &'static [Button],
    pub default: Option<usize>,
    pub modeless: bool,
    pub selection: bool,
    pub load: fn(&State, &mut Form),
    pub closed: fn(&mut State, &Values),
}

impl Dialog {
    pub fn control(&self, arg: &str) -> Option<&'static str> {
        let renamed = self.renamed.iter().find(|(from, _)| *from == arg).map(|(_, to)| *to);
        renamed.or_else(|| self.controls.iter().find(|c| c.def.name == arg).map(|c| c.def.name))
    }

    pub fn of_command(command: &str) -> Option<&'static Dialog> {
        pcb::DIALOGS.iter().chain(sch::DIALOGS).chain(&[&page_settings::SCHEMATIC, &page_settings::BOARD]).copied().find(|d| d.command == command)
    }
}

pub fn refusal_words(command: Option<&str>, message: String) -> String {
    match command {
        Some("board_item.set_track_via_properties") => pcb::track_via_properties::refusal_words(&message),
        _ => message,
    }
}

pub fn unchanged(_: &mut Form, _: &str) {}

pub fn no_load(_: &State, _: &mut Form) {}

pub fn no_close(_: &mut State, _: &Values) {}

pub fn no_check(_: &Values) -> Option<(&'static str, String)> {
    None
}

pub fn title_key(form: &Form) -> String {
    form.dialog.map_or_else(String::new, |d| d.title.to_owned())
}

pub fn open(s: &mut State, dialog: &'static Dialog) {
    let Some(form) = Form::of_dialog(s, dialog) else { return };
    if dialog.selection && form.ids.is_empty() {
        s.toast(dialog.title, "Select the items first.", false);
        return;
    }
    show(s, dialog, form);
}

pub fn open_new(s: &mut State, dialog: &'static Dialog, creating: crate::shell::palette::form::Creating) {
    let Some(mut form) = Form::of_dialog(s, dialog) else { return };
    form.ids.clear();
    form.name = creating.command;
    form.creating = Some(Box::new(creating));
    show(s, dialog, form);
}

pub(crate) fn show(s: &mut State, dialog: &'static Dialog, mut form: Form) {
    (dialog.changed)(&mut form, "");
    let key = (dialog.key)(&form);
    if let Some(saved) = memory(s).get(&key) {
        form.restore(saved);
    }
    (dialog.load)(s, &mut form);
    form.undo_depth = s.engine.as_ref().map_or(0, |engine| engine.undo_depth());
    s.ui.palette_open = true;
    s.palette.form = Some(form);
    form::check(s);
    sch::assign_netclass::sync_highlight(s);
}

pub fn remember(s: &mut State) {
    let Some((dialog, form)) = s.palette.form.as_ref().and_then(|f| Some((f.dialog?, f))) else { return };
    let key = (dialog.key)(form);
    let (saved, values) = (form.saved(), form.values());
    if !rune::is_headless() && !cfg!(test) {
        write_settings(&key, &saved);
    }
    memory(s).entry(key).or_default().extend(saved);
    (dialog.closed)(s, &values);
}

pub fn session_only() -> bool {
    rune::is_headless() || cfg!(test)
}

pub fn app_settings<T: Params + Default>(new: fn() -> JsonSettings<T>) -> T {
    if session_only() {
        return new().values;
    }
    load_app_settings(new, user_settings_dir().as_deref())
}

fn load_app_settings<T: Params + Default>(new: fn() -> JsonSettings<T>, dir: Option<&Path>) -> T {
    let mut settings = new();
    let _ = settings.load_from_file(dir);
    settings.values
}

pub(crate) fn warn_of_unreadable_settings(s: &mut State, dir: &Path) {
    let files = unreadable_settings(dir);
    if !files.is_empty() {
        let list = files.iter().map(|file| file.display().to_string()).collect::<Vec<_>>().join("\n");
        s.toast("Settings not read", format!("Kelvin uses its defaults. Before it writes one of these files, it keeps yours beside it, ending in .unreadable.\n{list}"), false);
    }
}

pub fn save_app_settings<T: Params + Default + Clone>(new: fn() -> JsonSettings<T>, values: &T) {
    if let Some(dir) = user_settings_dir().filter(|_| !session_only()) {
        write_app_settings(new, values, &dir);
    }
}

pub(crate) fn write_app_settings<T: Params + Default + Clone>(new: fn() -> JsonSettings<T>, values: &T, dir: &Path) {
    let mut settings = new();
    let _ = settings.load_from_file(Some(dir));
    settings.values = values.clone();
    settings.save_to_file(Some(dir), false);
}

pub(crate) fn remembered_values(s: &mut State, dialog: &'static Dialog) -> Option<Values> {
    let mut form = Form::of_dialog(s, dialog)?;
    (dialog.changed)(&mut form, "");
    let key = (dialog.key)(&form);
    if let Some(saved) = memory(s).get(&key) {
        form.restore(saved);
    }
    Some((dialog.args)(&form.values(), &form))
}

fn memory(s: &mut State) -> &mut HashMap<String, Values> {
    s.palette.dialogs.get_or_insert_with(|| if rune::is_headless() || cfg!(test) { HashMap::new() } else { read_settings() })
}

fn read_settings() -> HashMap<String, Values> {
    let mut common = new_common_settings();
    let _ = common.load_from_file(user_settings_dir().as_deref());
    let Value::Object(dialogs) = common.values.dialog_controls else { return HashMap::new() };
    dialogs.into_iter().filter_map(|(key, value)| Some((key, value.as_object()?.clone()))).collect()
}

fn write_settings(key: &str, saved: &Values) {
    let Some(dir) = user_settings_dir() else { return };
    let mut common = new_common_settings();
    let _ = common.load_from_file(Some(&dir));
    merge(&mut common.values.dialog_controls, key, saved);
    common.values.fill_session_values();
    common.save_to_file(Some(&dir), false);
}

pub(crate) fn merge(controls: &mut Value, key: &str, saved: &Values) {
    if !controls.is_object() {
        *controls = Value::Object(Map::new());
    }
    let dialogs = controls.as_object_mut().expect("controls is an object");
    let entry = dialogs.entry(key).or_insert_with(|| Value::Object(Map::new()));
    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }
    entry.as_object_mut().expect("the entry is an object").extend(saved.clone());
}

#[cfg(test)]
mod tests {
    use kelvin_engine::settings::eeschema_settings::new_eeschema_settings;
    use serde_json::Value;

    use super::{load_app_settings, write_app_settings};

    #[test]
    fn the_editor_settings_file_keeps_kicads_names_and_the_keys_kelvin_does_not_know() {
        let dir = std::env::temp_dir().join(format!("kelvin-app-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("eeschema.json");
        std::fs::write(&file, r#"{"meta":{"version":3},"annotation":{"options":1},"kicad_only":{"kept":true}}"#).unwrap();
        let mut values = load_app_settings(new_eeschema_settings, Some(&dir));
        assert_eq!(values.annotation_options, 1);
        values.annotation_scope = 2;
        values.base.params.find_replace_find_string = "R1".into();
        write_app_settings(new_eeschema_settings, &values, &dir);
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((saved["annotation"]["scope"].clone(), saved["annotation"]["options"].clone()), (2.into(), 1.into()));
        assert_eq!(saved["find_replace"]["find_string"], "R1");
        assert_eq!(saved["kicad_only"]["kept"], true);
    }
}
