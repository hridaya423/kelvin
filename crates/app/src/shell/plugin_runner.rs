// Port of KiCad 10.0.8 pcbnew/python/scripting/pcb_scripting_tool.cpp (SCRIPTING_TOOL::reloadPlugins, the External Plugins menu) and pcbnew/action_plugin.cpp (ACTION_PLUGINS::register_action, GetActionByMenu).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};

use kelvin_engine::project::env_vars::stock_data_dir;
use kelvin_engine::project::platform::user_document_path;
use serde_json::Value;

use super::State;

const REFRESH_TITLE: &str = "Plugins";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub index: usize,
    pub name: String,
    pub category: String,
    pub description: String,
    pub path: String,
    pub show_toolbar_button: bool,
}

struct Running {
    name: String,
    receiver: Receiver<Result<(), String>>,
}

#[derive(Default)]
pub struct Plugins {
    pub entries: Vec<Entry>,
    running: Option<Running>,
}

pub fn parse_entries(text: &str) -> Vec<Entry> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(text.trim().lines().last().unwrap_or_default()) else { return Vec::new() };
    items
        .iter()
        .filter_map(|item| {
            Some(Entry {
                index: item["index"].as_u64()? as usize,
                name: item["name"].as_str()?.to_owned(),
                category: item["category"].as_str().unwrap_or_default().to_owned(),
                description: item["description"].as_str().unwrap_or_default().to_owned(),
                path: item["path"].as_str().unwrap_or_default().to_owned(),
                show_toolbar_button: item["show_toolbar_button"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

pub fn ordered(entries: &[Entry], saved: &Value) -> Vec<(Entry, bool)> {
    let mut rows: Vec<(Entry, bool)> = Vec::new();
    for pair in saved.as_array().into_iter().flatten().filter_map(Value::as_object).flat_map(|object| object.iter()) {
        let (Some(visible), Some(entry)) = (pair.1.as_bool(), entries.iter().find(|entry| entry.path == *pair.0)) else { continue };
        if !rows.iter().any(|(listed, _)| listed.path == entry.path) {
            rows.push((entry.clone(), visible));
        }
    }
    for entry in entries {
        if !rows.iter().any(|(listed, _)| listed.path == entry.path) {
            rows.push((entry.clone(), entry.show_toolbar_button));
        }
    }
    rows
}

fn executable_folder() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

pub(super) fn package_folder() -> Option<PathBuf> {
    let candidates = [
        std::env::var_os("KELVIN_PCBNEW_PATH").map(PathBuf::from),
        executable_folder().map(|folder| folder.join("python")),
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("api").join("python")),
    ];
    candidates.into_iter().flatten().find(|folder| folder.join("pcbnew").is_dir())
}

fn kelvin_program() -> Option<PathBuf> {
    let name = if cfg!(windows) { "kelvin.exe" } else { "kelvin" };
    std::env::var_os("KELVIN_BINARY").map(PathBuf::from).or_else(|| executable_folder().map(|folder| folder.join(name)).filter(|path| path.is_file()))
}

pub(super) fn python_program() -> PathBuf {
    std::env::var_os("KELVIN_PYTHON").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "python" } else { "python3" }))
}

fn plugin_directories() -> [String; 3] {
    let text = |path: Option<PathBuf>| path.map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
    let documents = user_document_path();
    [
        text(stock_data_dir().map(|stock| stock.join("scripting")).filter(|path| path.is_dir())),
        text(documents.as_ref().map(|documents| documents.join("scripting"))),
        text(documents.map(|documents| documents.join("3rdparty").join("plugins"))),
    ]
}

fn runner(arguments: &[&str]) -> Result<Command, String> {
    let package = package_folder().ok_or("The Python package pcbnew of Kelvin is not found: set KELVIN_PCBNEW_PATH.")?;
    let program = kelvin_program().ok_or("The kelvin program is not found next to the app: set KELVIN_BINARY.")?;
    let [bundle, user, third_party] = plugin_directories();
    let mut command = Command::new(python_program());
    command
        .args(["-m", "pcbnew._runner"])
        .args(["--bundle", &bundle, "--user", &user, "--thirdparty", &third_party])
        .args(arguments)
        .env("PYTHONPATH", &package)
        .env("KELVIN_BINARY", program)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    Ok(command)
}

fn last_lines(text: &[u8]) -> String {
    let text = String::from_utf8_lossy(text);
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(4)..].join(" | ")
}

impl State {
    pub fn refresh_plugins(&mut self) {
        let outcome = runner(&["list"]).and_then(|mut command| command.output().map_err(|error| format!("Python did not start: {error}")));
        match outcome {
            Ok(output) if output.status.success() => {
                self.plugins.entries = parse_entries(&String::from_utf8_lossy(&output.stdout));
                let count = self.plugins.entries.len();
                self.toast(REFRESH_TITLE, format!("{count} action plugin{} found.", if count == 1 { "" } else { "s" }), false);
            }
            Ok(output) => self.toast(REFRESH_TITLE, last_lines(&output.stderr), false),
            Err(message) => self.toast(REFRESH_TITLE, message, false),
        }
    }

    pub fn run_plugin(&mut self, index: usize) {
        let Some(entry) = self.plugins.entries.iter().find(|entry| entry.index == index).cloned() else { return };
        if self.plugins.running.is_some() {
            self.toast(entry.name, "Another plugin is running.", false);
            return;
        }
        let Some(engine) = self.engine.as_ref() else { return };
        let Some((path, _)) = engine.design().board.as_ref() else { return };
        let board = path.clone();
        if super::plot::unsaved(engine) {
            self.toast(entry.name, "Unsaved changes are not in the file: save first.", false);
            return;
        }
        let backup = PathBuf::from(format!("{}.before-plugin", board.to_string_lossy()));
        if let Err(error) = std::fs::copy(&board, &backup) {
            self.toast(entry.name, format!("The backup of the board did not write: {error}"), false);
            return;
        }
        let command = runner(&["run", &index.to_string(), &board.to_string_lossy()]);
        let mut command = match command {
            Ok(command) => command,
            Err(message) => {
                self.toast(entry.name, message, false);
                return;
            }
        };
        let (sender, receiver) = channel();
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let outcome = match command.output() {
                Ok(output) if output.status.success() => Ok(()),
                Ok(output) => Err(last_lines(&output.stderr)),
                Err(error) => Err(format!("Python did not start: {error}")),
            };
            let _ = sender.send(outcome);
            if let Some(waker) = waker {
                waker();
            }
        });
        self.toast(entry.name.clone(), "Running...", false);
        self.plugins.running = Some(Running { name: entry.name, receiver });
    }

    pub fn take_plugin_run(&mut self) -> bool {
        let Some(running) = self.plugins.running.as_ref() else { return false };
        let Ok(outcome) = running.receiver.try_recv() else { return false };
        let Running { name, .. } = self.plugins.running.take().expect("a plugin runs");
        match outcome {
            Ok(()) => {
                self.toast(name, "Finished. The board is loaded again; the file before the run is kept as .before-plugin.", false);
                self.reopen();
            }
            Err(message) => self.toast(name, message, false),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_the_runner_gives_one_entry_per_plugin_and_a_log_line_before_it_is_ignored() {
        let text = "a log line\n[{\"index\": 0, \"name\": \"Round Tracks\", \"category\": \"Modify PCB\", \"description\": \"Rounds corners\"}, {\"index\": 1, \"name\": \"B\"}]\n";
        let entries = parse_entries(text);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0], Entry { index: 0, name: "Round Tracks".to_owned(), category: "Modify PCB".to_owned(), description: "Rounds corners".to_owned(), path: String::new(), show_toolbar_button: false });
        assert_eq!(entries[1].category, "");
        assert!(parse_entries("not json").is_empty());
    }

    #[test]
    fn the_package_of_the_repository_is_found_for_the_runner() {
        assert!(package_folder().is_some_and(|folder| folder.join("pcbnew").join("_runner.py").is_file()));
    }
}
