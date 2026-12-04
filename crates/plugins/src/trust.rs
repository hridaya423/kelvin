use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Failure;
use crate::manifest::Runtime;
use crate::registry::{Plugin, Scope, config_dir};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Trusted {
    dir: String,
    sha256: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct TrustList {
    #[serde(default)]
    trusted: Vec<serde_json::Value>,
}

fn list() -> PathBuf {
    config_dir().join("plugin-trust.json")
}

fn read(file: &Path) -> Vec<Trusted> {
    let saved: TrustList = std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    saved.trusted.into_iter().filter_map(|entry| serde_json::from_value(entry).ok()).collect()
}

fn canonical(dir: &Path) -> String {
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()).to_string_lossy().into_owned()
}

fn files(dir: &Path, prefix: &str, depth: u32, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "__pycache__" {
            continue;
        }
        let path = entry.path();
        let relative = format!("{prefix}{name}");
        if path.is_dir() {
            if depth < 3 {
                files(&path, &format!("{relative}/"), depth + 1, out);
            }
        } else {
            out.push((relative, path));
        }
    }
}

fn content_hash(dir: &Path) -> String {
    let mut found = Vec::new();
    files(dir, "", 0, &mut found);
    found.sort();
    let mut bytes = Vec::new();
    for (name, path) in found {
        let content = std::fs::read(&path).unwrap_or_default();
        bytes.extend_from_slice(name.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(content.len().to_string().as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&content);
    }
    kelvin_engine::vcs::sha256::hash256_hex_string(&bytes)
}

pub fn trust(dir: &Path) -> Result<(), Failure> {
    trust_in(&list(), dir)
}

fn trust_in(file: &Path, dir: &Path) -> Result<(), Failure> {
    let entry = Trusted { dir: canonical(dir), sha256: content_hash(dir) };
    let mut trusted: Vec<Trusted> = read(file).into_iter().filter(|old| old.dir != entry.dir).collect();
    trusted.push(entry);
    let failed = |error: std::io::Error| Failure::new("cannot save the trust list", file.display().to_string(), error.to_string(), "");
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(failed)?;
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({ "trusted": trusted })).expect("a trust list serializes");
    kelvin_engine::settings::json_settings::atomic_write(file, text.as_bytes()).map_err(failed)
}

pub fn check(plugin: &Plugin) -> Result<(), Failure> {
    check_in(&list(), plugin)
}

fn check_in(file: &Path, plugin: &Plugin) -> Result<(), Failure> {
    if plugin.manifest.runtime == Runtime::Js || plugin.scope == Scope::User {
        return Ok(());
    }
    let dir = canonical(&plugin.dir);
    let cause = match read(file).into_iter().find(|entry| entry.dir == dir) {
        Some(entry) if entry.sha256 == content_hash(&plugin.dir) => return Ok(()),
        Some(_) => "its files changed after it was trusted, and Python runs without a sandbox",
        None => "it is a Python plugin that came with the project, and Python runs without a sandbox",
    };
    Err(Failure::new(
        "plugin not trusted",
        plugin.manifest.id.clone(),
        cause,
        format!("read {}, then run `kelvin plugin trust {}`", plugin.dir.join(&plugin.manifest.entry).display(), plugin.dir.display()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;

    #[test]
    fn project_python_needs_trust_of_its_content() {
        let root = std::env::temp_dir().join("kelvin-plugins-tests").join("trust");
        let dir = root.join("plugin");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.py"), "def run(kelvin, params):\n    return 1\n").unwrap();
        let file = root.join("trust.json");
        std::fs::remove_file(&file).ok();
        let manifest = Manifest::parse("id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        let mut plugin = Plugin { manifest, dir: dir.clone(), scope: Scope::Project, source: String::new(), stamp: Default::default() };
        assert!(check_in(&file, &plugin).unwrap_err().cause.contains("came with the project"));
        trust_in(&file, &dir).unwrap();
        check_in(&file, &plugin).unwrap();
        std::fs::write(dir.join("p.py"), "import os\ndef run(kelvin, params):\n    return 2\n").unwrap();
        assert!(check_in(&file, &plugin).unwrap_err().cause.contains("changed after it was trusted"));
        trust_in(&file, &dir).unwrap();
        check_in(&file, &plugin).unwrap();
        plugin.dir = root.join("other");
        assert!(check_in(&file, &plugin).is_err());
        plugin.scope = Scope::User;
        check_in(&file, &plugin).unwrap();
    }
}
