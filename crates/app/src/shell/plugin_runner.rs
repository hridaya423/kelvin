// Port of KiCad 10.0.8 pcbnew/python/scripting/pcb_scripting_tool.cpp (SCRIPTING_TOOL::reloadPlugins, the External Plugins menu) and pcbnew/action_plugin.cpp (ACTION_PLUGINS::register_action, GetActionByMenu).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;

use kelvin_api::plugin::{PluginActionScope, PluginManager, PluginRuntimeType, plugin_directories as api_plugin_directories, python_environments_path};
use kelvin_engine::project::env_vars::stock_data_dir;
use kelvin_engine::project::platform::user_document_path;
use kelvin_engine::settings::settings_manager::{Platform, calculate_user_settings_path};
use serde_json::Value;

use super::State;

const REFRESH_TITLE: &str = "Plugins";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub index: usize,
    pub name: String,
    pub category: String,
    pub class_name: String,
    pub description: String,
    pub path: String,
    pub show_toolbar_button: bool,
}

struct Running {
    name: String,
    receiver: Receiver<Result<(), String>>,
    live_from_undo_depth: Option<usize>,
}

struct ApiRun {
    name: String,
    handle: JoinHandle<()>,
    reports: Receiver<String>,
    reported: bool,
}

#[derive(Default)]
pub struct Plugins {
    pub entries: Vec<Entry>,
    pub trace: String,
    running: Option<Running>,
    api: Option<Box<PluginManager>>,
    api_actions: BTreeMap<usize, String>,
    icons: Option<Box<HashMap<String, rune::Pixels>>>,
    api_run: Option<Box<ApiRun>>,
    #[cfg(test)]
    pub(crate) third_party: Option<PathBuf>,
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
                class_name: item["class_name"].as_str().unwrap_or_default().to_owned(),
                description: item["description"].as_str().unwrap_or_default().to_owned(),
                path: item["path"].as_str().unwrap_or_default().to_owned(),
                show_toolbar_button: item["show_toolbar_button"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

pub fn parse_icons(text: &str) -> Vec<(String, PathBuf)> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(text.trim().lines().last().unwrap_or_default()) else { return Vec::new() };
    items
        .iter()
        .filter_map(|item| {
            let path = item["path"].as_str()?;
            let icon = item["icon"].as_str().filter(|icon| !icon.is_empty())?;
            let file = Path::new(icon);
            let file = if file.is_absolute() { file.to_path_buf() } else { Path::new(path).parent().unwrap_or(Path::new("")).join(file) };
            Some((path.to_owned(), file))
        })
        .collect()
}

pub fn decode_icon(file: &Path) -> Option<rune::Pixels> {
    let image = image::open(file).ok()?.to_rgba8();
    let pixels = rune::Pixels::new();
    pixels.set(image.width(), image.height(), image.into_raw());
    Some(pixels)
}

impl Plugins {
    pub fn set_icons(&mut self, files: Vec<(String, PathBuf)>) {
        self.icons = Some(Box::new(files.into_iter().filter_map(|(path, file)| Some((path, decode_icon(&file)?))).collect()));
    }

    pub fn icon(&self, path: &str) -> Option<&rune::Pixels> {
        self.icons.as_ref()?.get(path)
    }

    pub fn icons(&self) -> HashMap<String, rune::Pixels> {
        self.icons.as_deref().cloned().unwrap_or_default()
    }

    pub fn has_python_environment(&self, path: &str) -> bool {
        self.api.as_ref().and_then(|manager| manager.get_action(path)).is_some_and(|(plugin, _)| plugin.runtime == PluginRuntimeType::Python)
    }

    #[cfg(test)]
    pub(crate) fn set_manager(&mut self, manager: PluginManager) {
        self.api = Some(Box::new(manager));
    }

    pub fn interpreter_changed(&mut self, interpreter: &Path) -> bool {
        let Some(manager) = self.api.as_mut() else { return false };
        let queued = manager.handle_python_interpreter_changed(interpreter);
        if queued {
            drop(manager.start_jobs());
        }
        queued
    }

    pub fn recreate_environment(&mut self, path: &str) -> bool {
        let Some(manager) = self.api.as_mut() else { return false };
        let Some(identifier) = manager.get_action(path).filter(|(plugin, _)| plugin.runtime == PluginRuntimeType::Python).map(|(plugin, _)| plugin.identifier.clone()) else { return false };
        let queued = manager.recreate_plugin_environment(&identifier);
        if queued {
            drop(manager.start_jobs());
        }
        queued
    }
}

pub fn parse_trace(text: &str) -> String {
    text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find_map(|value| value.get("trace")?.as_str().map(str::to_owned)).unwrap_or_default()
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
        cfg!(debug_assertions).then(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("api").join("python")),
    ];
    candidates.into_iter().flatten().find(|folder| folder.join("pcbnew").is_dir())
}

fn kelvin_program() -> Option<PathBuf> {
    let name = if cfg!(windows) { "kelvin.exe" } else { "kelvin" };
    std::env::var_os("KELVIN_BINARY").map(PathBuf::from).or_else(|| executable_folder().map(|folder| folder.join(name)).filter(|path| path.is_file()))
}

fn private_python_next_to(settings: &Path) -> Option<PathBuf> {
    let python = settings.with_file_name("plugin-venv").join(if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" });
    python.is_file().then_some(python)
}

fn private_python() -> Option<PathBuf> {
    private_python_next_to(&calculate_user_settings_path(Platform::current(), &|name| std::env::var(name).ok(), false, true))
}

pub(super) fn python_program() -> PathBuf {
    std::env::var_os("KELVIN_PYTHON").map(PathBuf::from).or_else(private_python).unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "python" } else { "python3" }))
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

impl State {
    fn runner(&self, arguments: &[&str]) -> Result<Command, String> {
        let package = package_folder().ok_or("Python plugins need the pcbnew package of Kelvin, and this installation does not have it.")?;
        let [bundle, user, third_party] = plugin_directories();
        #[cfg(test)]
        let third_party = self.plugins.third_party.as_ref().map_or(third_party, |folder| folder.to_string_lossy().into_owned());
        let mut command = Command::new(self.python_interpreter());
        command
            .args(["-m", "pcbnew._runner"])
            .args(["--bundle", &bundle, "--user", &user, "--thirdparty", &third_party])
            .args(arguments)
            .env("PYTHONPATH", &package)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        kelvin_engine::offline::tell_child(&mut command);
        if let Some(program) = kelvin_program() {
            command.env("KELVIN_BINARY", program);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        Ok(command)
    }
}

fn last_lines(text: &[u8]) -> String {
    let text = String::from_utf8_lossy(text);
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(4)..].join(" | ")
}

impl State {
    pub fn refresh_plugins(&mut self) {
        let outcome = self.runner(&["list"]).and_then(|mut command| command.output().map_err(|error| format!("Python did not start: {error}")));
        let swig = match outcome {
            Ok(output) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout);
                self.plugins.trace = parse_trace(&text);
                Ok((parse_entries(&text), parse_icons(&text)))
            }
            Ok(output) => Err(last_lines(&output.stderr)),
            Err(message) => Err(message),
        };
        let schema = stock_data_dir().map(|stock| stock.join("schemas").join("api.v1.schema.json")).filter(|schema| schema.is_file());
        let directories = api_plugin_directories(stock_data_dir().map(|stock| stock.join("plugins")).filter(|path| path.is_dir()));
        self.install_plugin_lists(swig, schema.as_deref(), &directories);
    }

    fn install_plugin_lists(&mut self, swig: Result<(Vec<Entry>, Vec<(String, PathBuf)>), String>, schema: Option<&Path>, directories: &[PathBuf]) {
        let mut messages = Vec::new();
        let api = schema.map(|schema| self.load_api_plugins(schema, directories, &mut messages)).unwrap_or_default();
        let mut icon_files: Vec<(String, PathBuf)> = Vec::new();
        let mut entries = match swig {
            Ok((entries, icons)) => {
                icon_files = icons;
                entries
            }
            Err(message) if api.is_empty() => {
                self.toast(REFRESH_TITLE, message, false);
                return;
            }
            Err(message) => {
                messages.push(message);
                Vec::new()
            }
        };
        self.plugins.api_actions.clear();
        for (identifier, mut entry, icon) in api {
            icon_files.extend(icon.map(|file| (entry.path.clone(), file)));
            entry.index = entries.len();
            self.plugins.api_actions.insert(entry.index, identifier);
            entries.push(entry);
        }
        self.plugins.icons = Some(Box::new(icon_files.into_iter().filter_map(|(path, file)| Some((path, decode_icon(&file)?))).collect()));
        self.plugins.entries = entries;
        let count = self.plugins.entries.len();
        messages.insert(0, format!("{count} action plugin{} found.", if count == 1 { "" } else { "s" }));
        self.toast(REFRESH_TITLE, messages.join(" "), false);
    }

    fn load_api_plugins(&mut self, schema: &Path, directories: &[PathBuf], messages: &mut Vec<String>) -> Vec<(String, Entry, Option<PathBuf>)> {
        let interpreter = self.python_interpreter();
        let Some(environments) = python_environments_path() else { return Vec::new() };
        let mut manager = match PluginManager::new(schema, &interpreter, &environments) {
            Ok(manager) => manager,
            Err(error) => {
                messages.push(format!("The schema of the plugin files did not load: {error:?}."));
                return Vec::new();
            }
        };
        messages.extend(manager.reload_plugins(directories));
        drop(manager.start_jobs());
        let entries = manager
            .get_actions_for_scope(PluginActionScope::Pcb)
            .into_iter()
            .map(|action| {
                let plugin_name = manager.get_action(&action.identifier).map(|(plugin, _)| plugin.name.clone()).unwrap_or_default();
                let entry = Entry {
                    index: 0,
                    name: action.name.clone(),
                    category: String::new(),
                    class_name: plugin_name,
                    description: action.description.clone(),
                    path: action.identifier.clone(),
                    show_toolbar_button: action.show_button,
                };
                let icon = action.icon_dark.first().or(action.icon_light.first()).cloned();
                (action.identifier.clone(), entry, icon)
            })
            .collect();
        self.plugins.api = Some(Box::new(manager));
        entries
    }

    fn run_api_plugin(&mut self, index: usize, identifier: &str) {
        let name = self.plugins.entries.iter().find(|entry| entry.index == index).map(|entry| entry.name.clone()).unwrap_or_default();
        if self.plugins.api_run.is_some() || self.plugins.running.is_some() {
            self.toast(name, "Another plugin is running.", false);
            return;
        }
        let (Some(socket), Some(token)) = (self.api_socket(), self.api_token()) else {
            self.toast(name, "The API server is off: turn it on in the preferences of the plugins.", false);
            return;
        };
        let (sender, reports) = channel();
        let report = Arc::new(move |message: String| drop(sender.send(message)));
        let Some(manager) = self.plugins.api.as_ref() else { return };
        match manager.invoke_action(identifier, &socket, &token, report) {
            Some(handle) => {
                self.toast(name.clone(), "Running…", false);
                self.plugins.api_run = Some(Box::new(ApiRun { name, handle, reports, reported: false }));
            }
            None => self.toast(name, "The plugin cannot start: its environment is not ready or its entry point is missing.", false),
        }
    }

    pub(crate) fn plugin_runs(&self) -> bool {
        self.plugins.running.is_some() || self.plugins.api_run.is_some() || self.native.running()
    }

    pub(crate) fn plugin_locks_board(&self) -> bool {
        self.plugins.running.as_ref().is_some_and(|run| run.live_from_undo_depth.is_some())
    }

    pub fn python_interpreter(&self) -> PathBuf {
        let configured = &self.ui.common.api_interpreter_path;
        if configured.is_empty() { python_program() } else { PathBuf::from(configured) }
    }

    pub fn run_plugin(&mut self, index: usize) {
        let Some(entry) = self.plugins.entries.iter().find(|entry| entry.index == index).cloned() else { return };
        if let Some(identifier) = self.plugins.api_actions.get(&index).cloned() {
            self.run_api_plugin(index, &identifier);
            return;
        }
        if self.plugins.running.is_some() {
            self.toast(entry.name, "Another plugin is running.", false);
            return;
        }
        let Some(engine) = self.engine.as_ref() else { return };
        let Some((path, _)) = engine.design().board.as_ref() else { return };
        let board = path.clone();
        let undo_depth = engine.undo_depth();
        self.start_api_for_plugin();
        let live = self.api_socket().zip(self.api_token());
        if live.is_none() {
            let Some(engine) = self.engine.as_ref() else { return };
            if super::plot::unsaved(engine) {
                self.toast(entry.name, "Unsaved changes are not in the file: save first.", false);
                return;
            }
            let backup = PathBuf::from(format!("{}.before-plugin", board.to_string_lossy()));
            if let Err(error) = std::fs::copy(&board, &backup) {
                self.toast(entry.name, format!("The backup of the board did not write: {error}"), false);
                return;
            }
        }
        let (index_text, board_text) = (index.to_string(), board.to_string_lossy().into_owned());
        let arguments: &[&str] = if live.is_some() { &["run", &index_text] } else { &["run", &index_text, &board_text] };
        let mut command = match self.runner(arguments) {
            Ok(command) => command,
            Err(message) => {
                self.toast(entry.name, message, false);
                return;
            }
        };
        if let Some((socket, token)) = &live {
            command.env("KICAD_API_SOCKET", socket).env("KICAD_API_TOKEN", token);
        }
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
        self.toast(entry.name.clone(), "Running…", false);
        self.plugins.running = Some(Running { name: entry.name, receiver, live_from_undo_depth: live.map(|_| undo_depth) });
    }

    pub fn take_plugin_run(&mut self) -> bool {
        if let Some(run) = self.plugins.api_run.as_mut() {
            let messages: Vec<String> = run.reports.try_iter().collect();
            let finished = run.handle.is_finished();
            let name = run.name.clone();
            run.reported |= !messages.is_empty();
            let silent = !run.reported;
            for message in &messages {
                self.toast(name.clone(), message.clone(), false);
            }
            if finished {
                self.plugins.api_run = None;
                if silent {
                    self.toast(name, "Finished.", false);
                }
            }
            return finished || !messages.is_empty();
        }
        let Some(running) = self.plugins.running.as_ref() else { return false };
        let Ok(outcome) = running.receiver.try_recv() else { return false };
        let Running { name, live_from_undo_depth, .. } = self.plugins.running.take().expect("a plugin runs");
        if let Some(depth) = live_from_undo_depth {
            if let Some(engine) = self.engine.as_mut() {
                engine.merge_undo_since(depth, "Apply Action Script");
            }
            self.sync_api_server();
            let outcome = outcome.map(|()| "Finished.".to_owned());
            self.toast(name, outcome.unwrap_or_else(|message| message), false);
            return true;
        }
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
    fn a_relative_plugin_icon_is_taken_from_the_folder_of_the_plugin_and_an_absolute_one_as_written() {
        let text = "log\n[{\"path\": \"/plugins/round/plugin.py\", \"icon\": \"icon.png\"}, {\"path\": \"/plugins/b/b.py\", \"icon\": \"/icons/b.png\"}, {\"path\": \"/plugins/c/c.py\", \"icon\": \"\"}]";
        assert_eq!(
            parse_icons(text),
            vec![("/plugins/round/plugin.py".to_owned(), PathBuf::from("/plugins/round/icon.png")), ("/plugins/b/b.py".to_owned(), PathBuf::from("/icons/b.png"))]
        );
    }

    #[test]
    fn the_list_of_the_runner_gives_one_entry_per_plugin_and_a_log_line_before_it_is_ignored() {
        let text = "a log line\n[{\"index\": 0, \"name\": \"Round Tracks\", \"category\": \"Modify PCB\", \"description\": \"Rounds corners\"}, {\"index\": 1, \"name\": \"B\"}]\n";
        let entries = parse_entries(text);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0], Entry { index: 0, name: "Round Tracks".to_owned(), category: "Modify PCB".to_owned(), class_name: String::new(), description: "Rounds corners".to_owned(), path: String::new(), show_toolbar_button: false });
        assert_eq!(entries[1].category, "");
        assert!(parse_entries("not json").is_empty());
    }

    #[test]
    fn an_api_plugin_is_listed_after_the_swig_plugins_and_runs_with_the_socket_and_the_token_of_the_session() {
        let schema = stock_data_dir().map(|stock| stock.join("schemas").join("api.v1.schema.json")).filter(|schema| schema.is_file()).expect("the stock data holds the API schema");
        let (directory, mut s) = crate::shell::plot_board_tests::board_copy("api-plugin");
        s.waker = Some(std::sync::Arc::new(|| {}));
        s.ui.common.api_enable_server = true;
        s.sync_api_server();
        assert!(s.api_socket().is_some(), "the API server of the app starts");
        let root = directory.join("plugins");
        let folder = root.join("a");
        std::fs::create_dir_all(&folder).unwrap();
        let (script_name, script) = if cfg!(windows) {
            ("run.cmd", "@echo off
echo %KICAD_API_SOCKET% %KICAD_API_TOKEN% > out.txt
echo oops 1>&2
exit /b 3
")
        } else {
            ("run.sh", "#!/bin/sh
echo \"$KICAD_API_SOCKET $KICAD_API_TOKEN\" > out.txt
echo oops >&2
exit 3
")
        };
        std::fs::write(folder.join("plugin.json"), format!(r#"{{ "identifier": "org.example.exec", "name": "Test", "description": "A test plugin", "runtime": {{ "type": "exec" }}, "actions": [{{ "identifier": "run", "name": "Run", "description": "Runs", "entrypoint": "{script_name}", "scopes": ["pcb"], "show-button": true }}] }}"#)).unwrap();
        std::fs::write(folder.join(script_name), script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(folder.join(script_name), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let swig = vec![Entry { index: 0, name: "Round Tracks".to_owned(), category: String::new(), class_name: String::new(), description: String::new(), path: String::new(), show_toolbar_button: false }];
        s.install_plugin_lists(Ok((swig, Vec::new())), Some(&schema), &[root]);
        assert_eq!(s.plugins.entries.len(), 2);
        let entry = s.plugins.entries[1].clone();
        assert_eq!((entry.index, entry.name.as_str(), entry.description.as_str(), entry.show_toolbar_button), (1, "Run", "Runs", true));
        s.run_plugin(1);
        assert!(s.plugins.api_run.is_some(), "the plugin process runs");
        while s.plugins.api_run.is_some() {
            s.take_plugin_run();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let written = std::fs::read_to_string(folder.join("out.txt")).expect("the script wrote its output");
        let token = s.api_token().expect("the session has a token");
        assert_eq!(written.trim(), format!("{} {token}", s.api_socket().unwrap()));
        assert!(s.ui.toasts.iter().any(|toast| toast.title == "Run" && toast.detail.contains("oops")), "the report of the plugin is shown");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    #[ignore = "presses the toolbar button of an API plugin with a pointer in a window; run it from C:/kelvin-build/run-interactive-tests.cmd"]
    fn a_pointer_press_on_the_toolbar_button_of_an_api_plugin_starts_it() {
        use crate::shell::layout_tests::{rect_of, runtime};
        let schema = stock_data_dir().map(|stock| stock.join("schemas").join("api.v1.schema.json")).filter(|schema| schema.is_file()).expect("the stock data holds the API schema");
        let (directory, source) = crate::shell::plot_board_tests::board_copy("api-plugin-click");
        drop(source);
        let root = directory.join("plugins");
        let folder = root.join("a");
        std::fs::create_dir_all(&folder).unwrap();
        let (script_name, script) = if cfg!(windows) { ("run.cmd", "@echo off\r\necho clicked > out.txt\r\n") } else { ("run.sh", "#!/bin/sh\necho clicked > out.txt\n") };
        std::fs::write(folder.join("plugin.json"), format!(r#"{{ "identifier": "org.example.click", "name": "Test", "description": "A test plugin", "runtime": {{ "type": "exec" }}, "actions": [{{ "identifier": "run", "name": "Click", "description": "Runs", "entrypoint": "{script_name}", "scopes": ["pcb"], "show-button": true }}] }}"#)).unwrap();
        std::fs::write(folder.join(script_name), script).unwrap();
        let mut rt = runtime(1440.0, 900.0);
        rt.update(|s: &mut crate::shell::State, _| {
            s.install(crate::shell::open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
            s.manager.shown = false;
            s.set_view(crate::shell::View::Board);
            s.waker = Some(std::sync::Arc::new(|| {}));
            s.ui.common.api_enable_server = true;
            s.sync_api_server();
            s.install_plugin_lists(Ok((Vec::new(), Vec::new())), Some(&schema), &[root.clone()]);
        });
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        let [x, y, w, h] = rect_of(&rt, "board-plugin-0");
        rt.pointer_down(x + w / 2.0, y + h / 2.0);
        rt.pointer_up(x + w / 2.0, y + h / 2.0);
        for _ in 0..600 {
            rt.frame(1.0 / 60.0);
            if folder.join("out.txt").is_file() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(folder.join("out.txt").is_file(), "the press started the plugin process");
        let _ = std::fs::remove_dir_all(&directory);
    }

    const SELECTION_PROBE: &str = r#"import json
import os

import pcbnew


class SelectionProbe(pcbnew.ActionPlugin):
    def defaults(self):
        self.name = "Selection probe"
        self.category = "Test"
        self.description = "Reports what the open board shows and moves the selection"

    def Run(self):
        board = pcbnew.GetBoard()
        footprints = {f.GetReference(): f for f in board.GetFootprints()}
        selected = sorted(ref for ref, f in footprints.items() if f.IsSelected())
        current = sorted(item.GetReference() for item in pcbnew.GetCurrentSelection())
        seen = {ref: [f.GetPosition().x, f.GetPosition().y] for ref, f in footprints.items()}
        with open(os.path.join(os.path.dirname(__file__), "report.json"), "w") as handle:
            json.dump({"selected": selected, "current": current, "seen": seen}, handle)
        for number, ref in enumerate(selected):
            f = footprints[ref]
            f.SetPosition(pcbnew.VECTOR2I(f.GetPosition().x + 2000000, f.GetPosition().y))
            if number == 0:
                pcbnew.Refresh()
        chosen = next(ref for ref in sorted(footprints) if ref not in selected)
        footprints[selected[1]].ClearSelected()
        footprints[chosen].SetSelected()
        with open(os.path.join(os.path.dirname(__file__), "chosen.json"), "w") as handle:
            json.dump(chosen, handle)


SelectionProbe().register()
"#;

    #[test]
    #[ignore = "needs a plugin Python (KELVIN_PLUGIN_VENV) and the pcbnew package beside the program"]
    fn a_python_plugin_works_on_the_open_board_sees_the_selection_and_the_unsaved_change_and_one_undo_takes_its_edits_back() {
        let venv = PathBuf::from(std::env::var_os("KELVIN_PLUGIN_VENV").expect("KELVIN_PLUGIN_VENV names the plugin Python environment"));
        let python = venv.join(if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" });
        let (directory, mut s) = crate::shell::plot_board_tests::board_copy("plugin-live");
        assert!(python.is_file() && package_folder().is_some(), "the plugin Python {} and the pcbnew package are there", python.display());
        s.waker = Some(std::sync::Arc::new(|| {}));
        s.start_api_for_plugin();
        assert!(s.api_socket().is_some(), "the API server of the app starts");
        s.ui.common.api_interpreter_path = python.to_string_lossy().into_owned();
        let folder = directory.join("plugins-live");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("selection_probe.py"), SELECTION_PROBE).unwrap();
        s.plugins.third_party = Some(folder.clone());
        let listed = s.runner(&["list"]).unwrap().output().expect("the plugin Python starts");
        let index = parse_entries(&String::from_utf8_lossy(&listed.stdout)).into_iter().find(|entry| entry.name == "Selection probe").unwrap_or_else(|| panic!("the probe is not listed: {}", String::from_utf8_lossy(&listed.stderr))).index;
        s.plugins.entries = vec![Entry { index, name: "Selection probe".to_owned(), category: String::new(), class_name: String::new(), description: String::new(), path: String::new(), show_toolbar_button: false }];
        let footprints: Vec<_> = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().take(3).map(|footprint| (footprint.uuid, footprint.reference().to_owned())).collect();
        let position = |s: &State, id| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|footprint| footprint.uuid == id).map(|footprint| (footprint.pos.x, footprint.pos.y)).unwrap();
        let [(first, first_reference), (second, second_reference), (unsaved, _)]: [_; 3] = footprints.try_into().expect("the board has three footprints");
        s.set_selection([first, second].into_iter().collect());
        s.engine_call(kelvin_engine::core::Call { command: "item.move".into(), args: serde_json::json!({ "ids": [unsaved.to_string()], "dx": 1_000_000, "dy": 0 }) });
        let (before, depth) = ([position(&s, first), position(&s, second), position(&s, unsaved)], s.engine.as_ref().unwrap().undo_depth());
        s.run_plugin(index);
        assert!(s.plugins.running.is_some(), "the plugin process runs: {:?}", s.ui.toasts.iter().map(|toast| toast.detail.clone()).collect::<Vec<_>>());
        let started = std::time::Instant::now();
        while s.plugins.running.is_some() && started.elapsed() < std::time::Duration::from_secs(120) {
            s.take_api();
            s.take_plugin_run();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let toasts: Vec<_> = s.ui.toasts.iter().map(|toast| toast.detail.clone()).collect();
        let report: Value = serde_json::from_str(&std::fs::read_to_string(folder.join("report.json")).unwrap_or_else(|_| panic!("the plugin wrote no report: {toasts:?}"))).unwrap();
        let mut expected = vec![first_reference.clone(), second_reference.clone()];
        expected.sort();
        assert_eq!(report["selected"], serde_json::json!(expected), "IsSelected shows the selection of the app");
        assert_eq!(report["current"], serde_json::json!(expected), "GetCurrentSelection shows it too");
        assert_eq!(report["seen"][s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|footprint| footprint.uuid == unsaved).unwrap().reference()], serde_json::json!([before[2].0, before[2].1]), "the plugin sees the change that is not saved");
        assert!(toasts.iter().any(|detail| detail == "Finished."), "the run ends well: {toasts:?}");
        let chosen: String = serde_json::from_str(&std::fs::read_to_string(folder.join("chosen.json")).unwrap()).unwrap();
        let mut in_app: Vec<String> = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().filter(|footprint| s.selected.contains(&footprint.uuid)).map(|footprint| footprint.reference().to_owned()).collect();
        in_app.sort();
        let mut wanted = vec![expected[0].clone(), chosen];
        wanted.sort();
        assert_eq!(in_app, wanted, "the selection that the plugin leaves is the selection of the app");
        let engine = s.engine.as_ref().unwrap();
        assert_eq!(engine.undo_depth(), depth + 1, "the two commits of the plugin are one undo step");
        assert_eq!(position(&s, first), (before[0].0 + 2_000_000, before[0].1), "the first edit is in the open document");
        assert_eq!(position(&s, second), (before[1].0 + 2_000_000, before[1].1), "the second edit is in the open document");
        let undone = s.engine.as_mut().unwrap().undo().expect("the entry of the run");
        assert_eq!(undone.description, "Undo Apply Action Script");
        assert_eq!([position(&s, first), position(&s, second), position(&s, unsaved)], before, "one undo takes both edits back and keeps the earlier unsaved change");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn the_python_of_an_offline_run_is_told_that_the_network_is_off() {
        kelvin_engine::offline::forbid_network();
        let command = State::blank().runner(&["list"]).expect("the pcbnew package is there");
        assert!(command.get_envs().any(|(name, value)| name == "KELVIN_OFFLINE" && value == Some(std::ffi::OsStr::new("1"))));
    }

    #[test]
    fn no_tab_switch_while_a_plugin_runs() {
        let (directory, mut s) = crate::shell::plot_board_tests::board_copy("plugin-tab");
        crate::shell::workspace::park_and_add(&mut s);
        let (_sender, receiver) = channel();
        s.plugins.running = Some(Running { name: "Plugin".to_owned(), receiver, live_from_undo_depth: None });
        assert!(!crate::shell::workspace::activate(&mut s, 0), "the plugin's requests stay with the tab that started it");
        s.plugins.running = None;
        assert!(crate::shell::workspace::activate(&mut s, 0), "the switch works when the plugin ends");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn the_board_takes_no_edit_and_no_undo_while_a_plugin_runs_on_the_open_document() {
        let (directory, mut s) = crate::shell::plot_board_tests::board_copy("plugin-lock");
        let (_sender, receiver) = channel();
        s.plugins.running = Some(Running { name: "Plugin".to_owned(), receiver, live_from_undo_depth: Some(0) });
        let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[0].uuid;
        let depth = s.engine.as_ref().unwrap().undo_depth();
        let call = kelvin_engine::core::Call { command: "item.move".into(), args: serde_json::json!({ "ids": [footprint.to_string()], "dx": 1_000_000, "dy": 0 }) };
        assert!(s.engine_apply(call.clone()).is_err(), "the edit is refused");
        assert!(s.history_apply(false).is_err(), "the undo is refused");
        assert_eq!(s.engine.as_ref().unwrap().undo_depth(), depth);
        s.plugins.running = None;
        assert!(s.engine_apply(call).is_ok(), "the edit works again when the plugin ends");
        let _ = std::fs::remove_dir_all(&directory);
    }

    fn copy_folder(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap().flatten() {
            let target = to.join(entry.file_name());
            if entry.path().is_dir() { copy_folder(&entry.path(), &target) } else { std::fs::copy(entry.path(), target).unwrap(); }
        }
    }

    #[test]
    #[ignore = "opens the real wx window of two plugins on the desktop for about two seconds each; run it from C:/kelvin-build/run-interactive-tests.cmd"]
    fn a_wx_plugin_shows_its_window_on_the_desktop() {
        let python = PathBuf::from(std::env::var_os("KELVIN_PLUGIN_VENV").expect("KELVIN_PLUGIN_VENV names the plugin Python environment")).join("Scripts/python.exe");
        let fixtures = PathBuf::from(std::env::var_os("KELVIN_PLUGIN_FIXTURES").expect("KELVIN_PLUGIN_FIXTURES names the plugin fixtures"));
        let kelvin = kelvin_program().expect("stage kelvin.exe next to the test program or set KELVIN_BINARY");
        let package = package_folder().expect("the package pcbnew is found");
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../xtask/fixtures/kipy/wx_visible.py");
        let (directory, source) = crate::shell::plot_board_tests::board_copy("wx-plugin");
        drop(source);
        let thirdparty = directory.join("3rdparty");
        let plugins = [("com.github.bennymeg.JLC-Plugin-for-KiCad-5.3.0", "Fabrication Toolkit", "KiCadToJLCForm"), ("org.openscopeproject.InteractiveHtmlBom-2.12.0", "Generate Interactive HTML BOM", "SettingsDialog")];
        for (fixture, _, _) in plugins {
            let identifier = fixture.rsplit_once('-').unwrap().0.replace(['.', '-'], "_");
            copy_folder(&fixtures.join(format!("x-{fixture}/plugins")), &thirdparty.join(identifier));
        }
        let listed = Command::new(&python).args(["-m", "pcbnew._runner", "list", "--thirdparty"]).arg(&thirdparty).env("PYTHONPATH", &package).output().expect("the plugin venv Python starts");
        let names: Vec<String> = parse_entries(&String::from_utf8_lossy(&listed.stdout)).into_iter().map(|entry| entry.name).collect();
        for (index, (_, name, window)) in plugins.iter().enumerate() {
            let position = names.iter().position(|listed| listed == name).unwrap_or_else(|| panic!("{name} is not listed: {names:?}"));
            let report = directory.join(format!("report-{index}.json"));
            let output = Command::new(&python)
                .arg("-I")
                .arg(&script)
                .arg(&package)
                .arg(&thirdparty)
                .arg(position.to_string())
                .arg(directory.join("pic_programmer.kicad_pcb"))
                .arg(&report)
                .env("KELVIN_BINARY", &kelvin)
                .output()
                .expect("the plugin venv Python starts");
            let text = std::fs::read_to_string(&report).unwrap_or_else(|_| panic!("{name} wrote no report: {}", String::from_utf8_lossy(&output.stderr)));
            let report: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(report["exit_code"], 0, "{name}");
            let shown = report["windows"].as_array().unwrap().iter().find(|seen| seen["class"] == *window).unwrap_or_else(|| panic!("{name} showed no {window}: {report}"));
            assert!(shown["shown"] == true && shown["width"].as_i64() > Some(100) && shown["height"].as_i64() > Some(50), "{name}: {shown}");
        }
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn the_private_python_is_the_plugin_venv_next_to_the_settings_folder() {
        let root = std::env::temp_dir().join(format!("kelvin-private-python-{}", std::process::id()));
        let settings = root.join("kicad-config");
        assert_eq!(private_python_next_to(&settings), None);
        let python = root.join("plugin-venv").join(if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" });
        std::fs::create_dir_all(python.parent().unwrap()).unwrap();
        std::fs::write(&python, "").unwrap();
        assert_eq!(private_python_next_to(&settings), Some(python));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_package_of_the_repository_is_found_for_the_runner() {
        assert!(package_folder().is_some_and(|folder| folder.join("pcbnew").join("_runner.py").is_file()));
    }
}
