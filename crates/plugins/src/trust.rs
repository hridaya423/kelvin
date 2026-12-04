use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::error::Failure;
use crate::manifest::Runtime;
use crate::registry::{Plugin, Scope, config_dir};

fn list() -> PathBuf {
    config_dir().join("plugin-trust.json")
}

fn read(file: &Path) -> Vec<String> {
    let saved: Value = std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    saved["trusted"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

fn canonical(dir: &Path) -> String {
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()).to_string_lossy().into_owned()
}

pub fn trust(dir: &Path) -> Result<(), Failure> {
    trust_in(&list(), dir)
}

fn trust_in(file: &Path, dir: &Path) -> Result<(), Failure> {
    let mut trusted = read(file);
    let dir = canonical(dir);
    if !trusted.contains(&dir) {
        trusted.push(dir);
    }
    let failed = |error: std::io::Error| Failure::new("cannot save the trust list", file.display().to_string(), error.to_string(), "");
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(failed)?;
    }
    let text = serde_json::to_string_pretty(&json!({ "trusted": trusted })).expect("a list of paths serializes");
    kelvin_engine::settings::json_settings::atomic_write(file, text.as_bytes()).map_err(failed)
}

pub fn check(plugin: &Plugin) -> Result<(), Failure> {
    check_in(&list(), plugin)
}

fn check_in(file: &Path, plugin: &Plugin) -> Result<(), Failure> {
    let sandboxed = plugin.manifest.runtime == Runtime::Js;
    if sandboxed || plugin.scope == Scope::User || read(file).contains(&canonical(&plugin.dir)) {
        return Ok(());
    }
    Err(Failure::new(
        "plugin not trusted",
        plugin.manifest.id.clone(),
        "it is a Python plugin that came with the project, and Python runs without a sandbox",
        format!("read {}, then run `kelvin plugin trust {}`", plugin.dir.join(&plugin.manifest.entry).display(), plugin.dir.display()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;

    #[test]
    fn project_python_needs_trust() {
        let dir = std::env::temp_dir().join(format!("kelvin-plugins-trust-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("trust.json");
        std::fs::remove_file(&file).ok();
        let manifest = Manifest::parse("id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        let mut plugin = Plugin { manifest, dir: dir.clone(), scope: Scope::Project, source: String::new(), stamp: Default::default() };
        assert!(check_in(&file, &plugin).unwrap_err().to_string().contains("without a sandbox"));
        trust_in(&file, &dir).unwrap();
        check_in(&file, &plugin).unwrap();
        plugin.dir = dir.join("other");
        assert!(check_in(&file, &plugin).is_err());
        plugin.scope = Scope::User;
        check_in(&file, &plugin).unwrap();
    }
}
