// Port of KiCad 10.0.8 common/dialog_shim.cpp (SaveControlState, LoadControlState) for the dialogs that set the
// arguments of one engine command.

pub mod pcb;
pub mod sch;

use std::collections::HashMap;
use std::path::Path;

use kelvin_engine::core::ArgDef;
use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::common_settings::new_common_settings;
use kelvin_engine::settings::json_settings::JsonSettings;
use kelvin_engine::settings::params::Params;
use serde_json::{Map, Value};

use crate::shell::State;
use crate::shell::palette::form::{self, Form};

pub type Values = Map<String, Value>;

/// One control of a KiCad dialog. `def` gives its kind, its unit (a length when the description names nanometres,
/// degrees when it names degrees) and KiCad's first value.
pub struct Control {
    pub def: ArgDef,
    pub label: &'static str,
    pub section: &'static str,
    pub help: &'static str,
    pub choices: &'static [&'static str],
}

impl Control {
    pub const fn new(def: ArgDef, label: &'static str, section: &'static str) -> Control {
        Control { def, label, section, help: "", choices: &[] }
    }

    pub const fn help(self, help: &'static str) -> Control {
        Control { help, ..self }
    }

    pub const fn choices(self, choices: &'static [&'static str]) -> Control {
        Control { choices, ..self }
    }
}

/// A button of a dialog beside the one that runs its command. The dialog stays open.
pub struct Button {
    pub label: &'static str,
    pub press: fn(&mut State),
}

/// A KiCad dialog that sets the arguments of one engine command.
pub struct Dialog {
    /// The title of the panel for the messages that the command returns, as KiCad's Annotate has; empty for none.
    pub report: &'static str,
    pub title: &'static str,
    pub command: &'static str,
    pub controls: &'static [Control],
    /// The command's arguments from the control values, the selected items and the sheet that the form shows.
    pub args: fn(&Values, &Form) -> Values,
    /// Engine arguments whose errors show at a control of another name.
    pub renamed: &'static [(&'static str, &'static str)],
    pub shown: fn(&Values, &str) -> bool,
    /// Runs after a switch or a choice changes, and with an empty name when the dialog opens.
    pub changed: fn(&mut Form, &str),
    /// The key of the remembered state: KiCad's `m_hash_key`, else the title.
    pub key: fn(&Form) -> String,
    /// The dialog's own refusal of the values, at a control.
    pub check: fn(&Values) -> Option<(&'static str, String)>,
    /// KiCad's label of the button that runs the command.
    pub apply: &'static str,
    pub buttons: &'static [Button],
    /// The button that Enter presses, KiCad's `SetDefault`; `None` is the button that runs the command.
    pub default: Option<usize>,
    /// KiCad shows the dialog with `Show`, not `ShowModal`: it stays open after its command runs.
    pub modeless: bool,
    /// The dialog acts on the selected items and does not open without them.
    pub selection: bool,
    /// `TransferDataToWindow`, after the remembered values: the values that KiCad keeps in its settings.
    pub load: fn(&State, &mut Form),
    /// Runs when the dialog closes, with the values of its controls, as KiCad's destructor and `OnClose` do.
    pub closed: fn(&mut State, &Values),
}

impl Dialog {
    pub fn control(&self, arg: &str) -> Option<&'static str> {
        let renamed = self.renamed.iter().find(|(from, _)| *from == arg).map(|(_, to)| *to);
        renamed.or_else(|| self.controls.iter().find(|c| c.def.name == arg).map(|c| c.def.name))
    }

    pub fn of_command(command: &str) -> Option<&'static Dialog> {
        pcb::DIALOGS.iter().chain(&sch::DIALOGS).copied().find(|d| d.command == command)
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

/// Opens the dialog over the view for the items that the view shows selected, with the values it had when it closed.
pub fn open(s: &mut State, dialog: &'static Dialog) {
    let Some(mut form) = Form::of_dialog(s, dialog) else { return };
    if dialog.selection && form.ids.is_empty() {
        s.toast(dialog.title, "Select the items first.", false);
        return;
    }
    (dialog.changed)(&mut form, "");
    let key = (dialog.key)(&form);
    if let Some(saved) = memory(s).get(&key) {
        form.restore(saved);
    }
    (dialog.load)(s, &mut form);
    s.ui.palette_open = true;
    s.palette.form = Some(form);
    form::check(s);
}

/// `DIALOG_SHIM::SaveControlState`, which runs whenever a dialog closes: the values go to the session and to
/// `kicad_common.json`. Then the dialog's own close.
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

fn session_only() -> bool {
    rune::is_headless() || cfg!(test)
}

/// `SETTINGS_MANAGER::GetAppSettings`: an editor's settings file (`eeschema.json`, `pcbnew.json`) with KiCad's
/// parameter names, KiCad's defaults where the file or a key is missing. Headless runs keep the defaults.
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

/// `JSON_SETTINGS::SaveToFile` when a dialog that keeps its values in the editor's settings closes. The file is read
/// again first, so that the keys Kelvin does not know stay.
pub fn save_app_settings<T: Params + Default + Clone>(new: fn() -> JsonSettings<T>, values: &T) {
    if let Some(dir) = user_settings_dir().filter(|_| !session_only()) {
        write_app_settings(new, values, &dir);
    }
}

fn write_app_settings<T: Params + Default + Clone>(new: fn() -> JsonSettings<T>, values: &T, dir: &Path) {
    let mut settings = new();
    let _ = settings.load_from_file(Some(dir));
    settings.values = values.clone();
    settings.save_to_file(Some(dir), false);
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
    common.save_to_file(Some(&dir), false);
}

/// `dialog.controls` keeps the controls of each dialog under its key; a save replaces the controls it names.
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
