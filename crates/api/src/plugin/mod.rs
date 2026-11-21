// Port of KiCad 10.0.8 common/api/api_plugin_manager.cpp (ReloadPlugins, GetAction, GetActionsForScope, InvokeAction for the exec runtime).

mod manifest;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread::JoinHandle;

use kelvin_engine::json_schema::JsonSchemaValidator;
use kelvin_engine::project::env_vars::Environment;
use kelvin_engine::project::pcm::third_party_path;
use kelvin_engine::project::platform::user_document_path;

pub use manifest::{ApiPlugin, PluginAction, PluginActionScope, PluginRuntimeType};

pub struct PluginManager {
    validator: JsonSchemaValidator,
    plugins: BTreeMap<String, ApiPlugin>,
    cached: BTreeSet<String>,
    actions: BTreeMap<String, (String, usize)>,
    ready: BTreeSet<String>,
}

pub fn user_plugins_path() -> Option<PathBuf> {
    Some(user_document_path()?.join("plugins"))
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

impl PluginManager {
    pub fn new(schema_file: &Path) -> Result<PluginManager, kelvin_engine::json_schema::SchemaError> {
        Ok(PluginManager { validator: JsonSchemaValidator::from_file(schema_file)?, plugins: BTreeMap::new(), cached: BTreeSet::new(), actions: BTreeMap::new(), ready: BTreeSet::new() })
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
        for plugin in self.plugins.values() {
            if plugin.runtime != PluginRuntimeType::Python {
                self.ready.insert(plugin.identifier.clone());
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
        if plugin.runtime != PluginRuntimeType::Exec {
            return None;
        }
        if !is_file_executable(&entrypoint) {
            report(format!("Plugin action '{}': entrypoint '{}' is not executable", action.name, entrypoint.display()));
            return None;
        }
        let mut command = Command::new(&entrypoint);
        command.args(&action.args).env("KICAD_API_SOCKET", socket_path).env("KICAD_API_TOKEN", token).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(directory) = entrypoint.parent() {
            command.current_dir(directory);
        }
        let name = action.name.clone();
        match command.spawn() {
            Ok(child) => Some(std::thread::spawn(move || match child.wait_with_output() {
                Ok(output) => {
                    let code = output.status.code().unwrap_or(-1);
                    if code != 0 {
                        report(format!("Plugin action '{name}': exited with code {code}"));
                    }
                    report_error_text(&name, &String::from_utf8_lossy(&output.stderr), &*report);
                }
                Err(error) => report(format!("Plugin action '{name}': {error}")),
            })),
            Err(_) => {
                report(format!("Plugin action '{name}': could not launch plugin"));
                None
            }
        }
    }
}

fn report_error_text(name: &str, error: &str, report: &dyn Fn(String)) {
    if let Some(message) = action_message(name, error.trim()) {
        report(message);
    }
}

#[cfg(test)]
mod tests;
