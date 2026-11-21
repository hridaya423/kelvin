// Port of KiCad 10.0.8 common/api/api_plugin_manager.cpp (ReloadPlugins, RecreatePluginEnvironment, GetAction, HandlePythonInterpreterChanged, InvokeAction, GetActionsForScope, processPluginDependencies, processNextJob).

mod manifest;
mod python;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread::JoinHandle;

use kelvin_engine::json_schema::JsonSchemaValidator;
use kelvin_engine::project::env_vars::Environment;
use kelvin_engine::project::pcm::{third_party_path, user_cache_path};
use kelvin_engine::project::platform::user_document_path;

pub use manifest::{ApiPlugin, PluginAction, PluginActionScope, PluginRuntimeType};

#[derive(Clone, Copy, PartialEq, Eq)]
enum JobType {
    CreateEnv,
    SetupEnv,
    InstallRequirements,
}

#[derive(Clone)]
struct Job {
    kind: JobType,
    identifier: String,
    plugin_path: PathBuf,
}

pub struct PluginManager {
    validator: JsonSchemaValidator,
    interpreter: PathBuf,
    environments: PathBuf,
    plugins: BTreeMap<String, ApiPlugin>,
    cached: BTreeSet<String>,
    actions: BTreeMap<String, (String, usize)>,
    ready: BTreeSet<String>,
    busy: BTreeSet<String>,
    jobs: VecDeque<Job>,
}

pub fn user_plugins_path() -> Option<PathBuf> {
    Some(user_document_path()?.join("plugins"))
}

pub fn python_environments_path() -> Option<PathBuf> {
    Some(user_cache_path()?.join("python-environments"))
}

pub fn plugin_directories(stock_plugins: Option<PathBuf>) -> Vec<PathBuf> {
    let third_party = third_party_path(&Environment::from_process());
    stock_plugins.into_iter().chain(third_party).chain(user_plugins_path()).collect()
}

fn find_plugin_files(directory: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            find_plugin_files(&path, found);
        } else if entry.file_name() == "plugin.json" {
            found.push(path);
        }
    }
}

fn normalize_dots(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    normalized.push("..");
                }
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn is_file_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| ["exe", "bat", "cmd", "com"].iter().any(|executable| extension.eq_ignore_ascii_case(executable)))
    }
}

fn action_message(action: &str, message: &str) -> Option<String> {
    (!message.is_empty()).then(|| format!("Plugin action '{action}': {message}"))
}

fn process_environment() -> Vec<(String, String)> {
    std::env::vars().collect()
}

fn system_root() -> Option<(String, String)> {
    cfg!(windows).then(|| ("SYSTEMROOT".to_string(), std::env::var("SYSTEMROOT").unwrap_or_default()))
}

fn environment_error(result: &python::ProcessResult) -> String {
    let error = result.error.trim();
    let error = if error.is_empty() { format!("error code {}", result.code) } else { error.to_string() };
    format!("could not create plugin environment: {error}")
}

impl PluginManager {
    pub fn new(schema_file: &Path, interpreter: &Path, environments: &Path) -> Result<PluginManager, kelvin_engine::json_schema::SchemaError> {
        Ok(PluginManager {
            validator: JsonSchemaValidator::from_file(schema_file)?,
            interpreter: interpreter.to_path_buf(),
            environments: environments.to_path_buf(),
            plugins: BTreeMap::new(),
            cached: BTreeSet::new(),
            actions: BTreeMap::new(),
            ready: BTreeSet::new(),
            busy: BTreeSet::new(),
            jobs: VecDeque::new(),
        })
    }

    pub fn reload_plugins(&mut self, directories: &[PathBuf]) -> Vec<String> {
        self.plugins.clear();
        self.cached.clear();
        self.actions.clear();
        self.ready.clear();
        let mut messages = Vec::new();
        for directory in directories {
            let mut files = Vec::new();
            find_plugin_files(directory, &mut files);
            for file in files {
                let plugin = ApiPlugin::load(&file, &self.validator);
                if !plugin.valid {
                    if !plugin.error_message.is_empty() {
                        messages.push(format!("Plugin '{}': {}", file.display(), plugin.error_message));
                    }
                    continue;
                }
                let identifier = plugin.identifier.clone();
                if self.cached.remove(&identifier) {
                    continue;
                }
                if self.plugins.contains_key(&identifier) {
                    continue;
                }
                self.cached.insert(identifier.clone());
                for (index, action) in plugin.actions.iter().enumerate() {
                    self.actions.insert(action.identifier.clone(), (identifier.clone(), index));
                }
                self.plugins.insert(identifier, plugin);
            }
        }
        self.process_plugin_dependencies();
        messages
    }

    fn process_plugin_dependencies(&mut self) {
        let identifiers: Vec<String> = self.plugins.keys().cloned().collect();
        for identifier in identifiers {
            if self.busy.contains(&identifier) {
                continue;
            }
            let plugin = &self.plugins[&identifier];
            if plugin.runtime != PluginRuntimeType::Python {
                self.ready.insert(identifier);
                continue;
            }
            let plugin_path = plugin.base_path().to_path_buf();
            let Some(environment) = python::python_environment(&self.environments, &identifier) else { continue };
            self.busy.insert(identifier.clone());
            let job = |kind| Job { kind, identifier: identifier.clone(), plugin_path: plugin_path.clone() };
            if environment.join("pyvenv.cfg").is_file() {
                let broken = !python::is_venv_usable(&environment);
                let stale = python::is_venv_stale(&environment, &self.interpreter.to_string_lossy());
                if broken || stale {
                    if self.recreate_plugin_environment(&identifier) {
                        continue;
                    }
                } else {
                    self.jobs.push_back(job(JobType::InstallRequirements));
                    continue;
                }
            }
            self.jobs.push_back(job(JobType::CreateEnv));
        }
    }

    pub fn recreate_plugin_environment(&mut self, identifier: &str) -> bool {
        let Some(plugin) = self.plugins.get(identifier) else { return false };
        if plugin.runtime != PluginRuntimeType::Python {
            return false;
        }
        let plugin_path = plugin.base_path().to_path_buf();
        let Some(environment) = python::python_environment(&self.environments, identifier) else { return false };
        if environment.is_dir() && fs::remove_dir_all(&environment).is_ok() {
            self.jobs.push_back(Job { kind: JobType::CreateEnv, identifier: identifier.to_string(), plugin_path });
            return true;
        }
        false
    }

    pub fn handle_python_interpreter_changed(&mut self, interpreter: &Path) {
        self.interpreter = interpreter.to_path_buf();
        let identifiers: Vec<String> = self.plugins.values().filter(|plugin| plugin.runtime == PluginRuntimeType::Python).map(|plugin| plugin.identifier.clone()).collect();
        for identifier in identifiers {
            let Some(environment) = python::python_environment(&self.environments, &identifier) else { continue };
            if !python::is_venv_stale(&environment, &self.interpreter.to_string_lossy()) {
                continue;
            }
            self.ready.remove(&identifier);
            if self.busy.contains(&identifier) {
                self.jobs.retain(|job| job.identifier != identifier);
                self.busy.remove(&identifier);
            }
            self.busy.insert(identifier.clone());
            if !self.recreate_plugin_environment(&identifier) {
                self.busy.remove(&identifier);
            }
        }
    }

    pub fn run_jobs(&mut self) -> Vec<String> {
        let mut messages = Vec::new();
        while let Some(job) = self.jobs.pop_front() {
            let mut report = |message: &str| messages.push(format!("Plugin '{}': {message}", job.identifier));
            match job.kind {
                JobType::CreateEnv => {
                    let environment = python::python_environment(&self.environments, &job.identifier).unwrap_or_else(|| self.environments.join(&job.identifier));
                    let args = ["-m".to_string(), "venv".to_string(), "--system-site-packages".to_string(), environment.to_string_lossy().into_owned()];
                    let result = python::execute(&self.interpreter, &args, &system_root().into_iter().collect::<Vec<_>>(), None);
                    if result.code != 0 {
                        report(&environment_error(&result));
                    }
                    self.jobs.push_back(Job { kind: JobType::SetupEnv, ..job.clone() });
                }
                JobType::SetupEnv => {
                    let home = python::python_environment(&self.environments, &job.identifier);
                    match python::virtual_python(&self.environments, &job.identifier) {
                        None => report("missing plugin environment"),
                        Some(interpreter) => {
                            let args = ["-m", "pip", "install", "--upgrade", "pip"].map(str::to_string);
                            let environment: Vec<(String, String)> = home.map(|home| ("VIRTUAL_ENV".to_string(), home.to_string_lossy().into_owned())).into_iter().chain(system_root()).collect();
                            let result = python::execute(&interpreter, &args, &environment, None);
                            if result.code != 0 {
                                report(&environment_error(&result));
                            }
                            self.jobs.push_back(Job { kind: JobType::InstallRequirements, ..job.clone() });
                        }
                    }
                }
                JobType::InstallRequirements => {
                    let home = python::python_environment(&self.environments, &job.identifier);
                    let requirements = job.plugin_path.join("requirements.txt");
                    match python::virtual_python(&self.environments, &job.identifier) {
                        None => report("missing plugin environment"),
                        Some(_) if fs::read(&requirements).is_err() => report("requirements.txt could not be read"),
                        Some(interpreter) => {
                            let mut args = ["-m", "pip", "install", "--no-input", "--isolated", "--only-binary", ":all:", "--require-virtualenv", "--exists-action", "i", "-r"].map(str::to_string).to_vec();
                            args.push(requirements.to_string_lossy().into_owned());
                            let environment: Vec<(String, String)> = system_root().into_iter().chain(home.map(|home| ("VIRTUAL_ENV".to_string(), home.to_string_lossy().into_owned()))).collect();
                            let result = python::execute(&interpreter, &args, &environment, None);
                            if result.code != 0 {
                                report(&environment_error(&result));
                            } else {
                                self.ready.insert(job.identifier.clone());
                                self.busy.remove(&job.identifier);
                            }
                        }
                    }
                }
            }
        }
        messages
    }

    pub fn plugin(&self, identifier: &str) -> Option<&ApiPlugin> {
        self.plugins.get(identifier)
    }

    pub fn plugins(&self) -> impl Iterator<Item = &ApiPlugin> {
        self.plugins.values()
    }

    pub fn is_ready(&self, identifier: &str) -> bool {
        self.ready.contains(identifier)
    }

    pub fn get_action(&self, identifier: &str) -> Option<(&ApiPlugin, &PluginAction)> {
        let (plugin, index) = self.actions.get(identifier)?;
        let plugin = self.plugins.get(plugin)?;
        Some((plugin, &plugin.actions[*index]))
    }

    pub fn get_actions_for_scope(&self, scope: PluginActionScope) -> Vec<&PluginAction> {
        self.actions
            .keys()
            .filter_map(|identifier| self.get_action(identifier))
            .filter(|(plugin, action)| self.ready.contains(&plugin.identifier) && action.scopes.contains(&scope))
            .map(|(_, action)| action)
            .collect()
    }

    pub fn invoke_action(&self, identifier: &str, socket_path: &str, token: &str, report: Arc<dyn Fn(String) + Send + Sync>) -> Option<JoinHandle<()>> {
        let (plugin, action) = self.get_action(identifier)?;
        if !self.ready.contains(&plugin.identifier) {
            return None;
        }
        let entrypoint = normalize_dots(&plugin.base_path().join(&action.entrypoint));
        let name = action.name.clone();
        let mut environment = process_environment();
        environment.retain(|(key, _)| key != "KICAD_API_SOCKET" && key != "KICAD_API_TOKEN");
        environment.push(("KICAD_API_SOCKET".to_string(), socket_path.to_string()));
        environment.push(("KICAD_API_TOKEN".to_string(), token.to_string()));
        match plugin.runtime {
            PluginRuntimeType::Python => {
                let Some(interpreter) = python::virtual_python(&self.environments, &plugin.identifier) else {
                    report(format!("Plugin action '{name}': missing plugin environment"));
                    return None;
                };
                if fs::read(&entrypoint).is_err() {
                    report(format!("Plugin action '{name}': entrypoint '{}' could not be read", entrypoint.display()));
                    return None;
                }
                if let Some(home) = python::python_environment(&self.environments, &plugin.identifier) {
                    environment.retain(|(key, _)| key != "VIRTUAL_ENV");
                    environment.push(("VIRTUAL_ENV".to_string(), home.to_string_lossy().into_owned()));
                }
                if let Some((key, value)) = system_root() {
                    environment.retain(|(existing, _)| *existing != key);
                    environment.push((key, value));
                }
                let args = [entrypoint.to_string_lossy().into_owned()];
                let directory = entrypoint.parent().map(Path::to_path_buf);
                Some(std::thread::spawn(move || {
                    let result = python::execute(&interpreter, &args, &environment, directory.as_deref());
                    if result.code == -1 && result.error == "Process could not be created" {
                        report(format!("Plugin action '{name}': process could not be created"));
                        return;
                    }
                    report_result(&name, result.code, &result.error, &*report);
                }))
            }
            PluginRuntimeType::Exec => {
                if !is_file_executable(&entrypoint) {
                    report(format!("Plugin action '{name}': entrypoint '{}' is not executable", entrypoint.display()));
                    return None;
                }
                let mut command = Command::new(&entrypoint);
                command.args(&action.args).env_clear().envs(environment).stdout(Stdio::piped()).stderr(Stdio::piped());
                if let Some(directory) = entrypoint.parent() {
                    command.current_dir(directory);
                }
                match command.spawn() {
                    Ok(child) => Some(std::thread::spawn(move || match child.wait_with_output() {
                        Ok(output) => report_result(&name, output.status.code().unwrap_or(-1), &String::from_utf8_lossy(&output.stderr), &*report),
                        Err(error) => report(format!("Plugin action '{name}': {error}")),
                    })),
                    Err(_) => {
                        report(format!("Plugin action '{name}': could not launch plugin"));
                        None
                    }
                }
            }
            PluginRuntimeType::Invalid => None,
        }
    }
}

fn report_result(name: &str, code: i32, error: &str, report: &dyn Fn(String)) {
    if code != 0 {
        report(format!("Plugin action '{name}': exited with code {code}"));
    }
    if let Some(message) = action_message(name, error.trim()) {
        report(message);
    }
}

#[cfg(test)]
mod tests;
