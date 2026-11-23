// Port of KiCad 10.0.8 common/dialogs/panel_plugin_settings.cpp (validatePythonInterpreter, OnBtnDetectAutomaticallyClicked).

use std::path::Path;
use std::process::{Command, Stdio};

use kelvin_engine::settings::session_values::find_python_interpreter;
use serde_json::Value;

use super::pages::{File, PAGES, Row};
use super::{Preferences, panel};
use crate::shell::State;

pub(super) const PATH: &str = "api.interpreter_path";

pub fn browse_python(tx: &mut rune::Tx) {
    let options = rune::FileDialogOptions { title: "Python Interpreter".into(), ..rune::FileDialogOptions::default() };
    tx.open_file(options, |s: &mut State, result: rune::FileDialogResult, _: &mut rune::Tx| {
        if let Ok(Some(path)) = result {
            s.preferences_set_interpreter(path.to_string_lossy().into_owned());
        }
    });
}

fn python_version(interpreter: &str) -> Option<String> {
    if !Path::new(interpreter).is_file() {
        return None;
    }
    let output = Command::new(interpreter).arg("--version").stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|output| output.status.success())?;
    Some(String::from_utf8_lossy(&output.stdout).trim().to_owned()).filter(|version| version.contains("Python 3"))
}

pub fn valid_interpreter(interpreter: &str) -> bool {
    python_version(interpreter).is_some()
}

pub fn status(enabled: bool, interpreter: &str) -> String {
    if !enabled {
        return "KiCad API is not enabled; external Python plugins will not be available".to_owned();
    }
    if !Path::new(interpreter).is_file() {
        return "No valid Python interpreter chosen; external Python plugins will not be available".to_owned();
    }
    match python_version(interpreter) {
        Some(version) => format!("Found {version}"),
        None => "Not a valid Python 3 interpreter".to_owned(),
    }
}

impl Preferences {
    pub fn api_status(&self) -> String {
        let enabled = self.json(File::Common, "api.enable_server").and_then(Value::as_bool).unwrap_or(false);
        match (&self.api_socket, enabled) {
            (Some(socket), true) => format!("Listening at {socket}"),
            _ => String::new(),
        }
    }

    pub fn python_status(&self) -> String {
        let file = PAGES[self.page].file;
        let enabled = self.json(file, "api.enable_server").and_then(Value::as_bool).unwrap_or(false);
        let interpreter = self.json(file, PATH).and_then(Value::as_str).unwrap_or_default().to_owned();
        let mut cache = self.python_checked.borrow_mut();
        match cache.as_ref() {
            Some((was_enabled, was_interpreter, message)) if *was_enabled == enabled && *was_interpreter == interpreter => message.clone(),
            _ => {
                let message = status(enabled, &interpreter);
                *cache = Some((enabled, interpreter, message.clone()));
                message
            }
        }
    }
}

impl State {
    pub fn preferences_detect_python(&mut self) {
        let found = find_python_interpreter();
        if !found.is_empty() {
            self.preferences_set_interpreter(found);
        }
    }

    pub fn preferences_set_interpreter(&mut self, found: String) {
        let preferences = panel(self);
        let page = preferences.page;
        let file = PAGES[page].file;
        let Some(row) = PAGES[page].rows.iter().position(|row| matches!(row, Row::Text(_, PATH))) else { return };
        preferences.edits[page][row] = rune::TextEdit::new(found.clone());
        preferences.put(file, PATH, Value::String(found));
    }
}
