use std::collections::HashSet;
use std::io::Read;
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

pub(crate) fn list() -> PathBuf {
    config_dir().join("plugin-trust.json")
}

fn read(file: &Path) -> Vec<Trusted> {
    let saved: TrustList = std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    saved.trusted.into_iter().filter_map(|entry| serde_json::from_value(entry).ok()).collect()
}

fn canonical(dir: &Path) -> String {
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()).to_string_lossy().into_owned()
}

const MAX_FILES: usize = 4_096;
const MAX_BYTES: u64 = 64 << 20;

struct Walk {
    root: PathBuf,
    seen: HashSet<PathBuf>,
    files: Vec<(String, Source)>,
}

enum Source {
    File(PathBuf),
    LinkedDir(String),
}

fn unhashable(path: &Path, cause: impl Into<String>) -> Failure {
    Failure::new("cannot hash the plugin", path.display().to_string(), cause, "a trusted plugin is a folder of readable files that links to nothing outside itself")
}

fn compiled_cache(dir: &Path, name: &str) -> bool {
    dir.file_name().is_some_and(|parent| parent == "__pycache__") && name.strip_suffix(".pyc").is_some_and(|stem| stem.contains('.'))
}

impl Walk {
    fn inside(&self, path: &Path) -> Result<PathBuf, Failure> {
        let real = std::fs::canonicalize(path).map_err(|error| unhashable(path, error.to_string()))?;
        match real.strip_prefix(&self.root) {
            Ok(relative) if !relative.components().any(|part| part.as_os_str() == ".git") => Ok(real),
            Ok(_) => Err(unhashable(path, "it links into .git, which is not hashed")),
            Err(_) => Err(unhashable(path, "it links to a place outside the plugin folder")),
        }
    }

    fn folder(&mut self, dir: &Path, prefix: &str) -> Result<(), Failure> {
        let failed = |error: std::io::Error| unhashable(dir, error.to_string());
        for entry in std::fs::read_dir(dir).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == ".git" || name == ".DS_Store" {
                continue;
            }
            let path = entry.path();
            let relative = format!("{prefix}{name}");
            let linked = entry.file_type().map_err(failed)?.is_symlink();
            let kind = std::fs::metadata(&path).map_err(|error| unhashable(&path, error.to_string()))?;
            let real = if linked || kind.is_dir() { Some(self.inside(&path)?) } else { None };
            if kind.is_dir() {
                let real = real.expect("a folder was resolved");
                if linked {
                    let target = real.strip_prefix(&self.root).expect("the target is inside").to_string_lossy().replace('\\', "/");
                    self.add(format!("{relative}/"), Source::LinkedDir(target))?;
                } else if self.seen.insert(real) {
                    self.folder(&path, &format!("{relative}/"))?;
                }
            } else if !kind.is_file() {
                return Err(unhashable(&path, "it is neither a file nor a folder"));
            } else if !compiled_cache(dir, &name) {
                self.add(relative, Source::File(path))?;
            }
        }
        Ok(())
    }

    fn add(&mut self, relative: String, source: Source) -> Result<(), Failure> {
        if self.files.len() == MAX_FILES {
            return Err(unhashable(&self.root, format!("it holds more than {MAX_FILES} files")));
        }
        self.files.push((relative, source));
        Ok(())
    }
}

fn content_hash(dir: &Path) -> Result<String, Failure> {
    let root = std::fs::canonicalize(dir).map_err(|error| unhashable(dir, error.to_string()))?;
    let mut walk = Walk { seen: HashSet::from([root.clone()]), root, files: Vec::new() };
    walk.folder(dir, "")?;
    walk.files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut bytes = Vec::new();
    let mut left = MAX_BYTES;
    for (name, source) in walk.files {
        let content = match source {
            Source::LinkedDir(target) => target.into_bytes(),
            Source::File(path) => {
                let mut content = Vec::new();
                std::fs::File::open(&path).and_then(|file| file.take(left + 1).read_to_end(&mut content)).map_err(|error| unhashable(&path, error.to_string()))?;
                left = left.checked_sub(content.len() as u64).ok_or_else(|| unhashable(dir, format!("its files hold more than {} MiB", MAX_BYTES >> 20)))?;
                content
            }
        };
        bytes.extend_from_slice(name.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(content.len().to_string().as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&content);
    }
    Ok(kelvin_engine::vcs::sha256::hash256_hex_string(&bytes))
}

pub fn trust(dir: &Path) -> Result<(), Failure> {
    trust_in(&list(), dir)
}

pub(crate) fn trust_in(file: &Path, dir: &Path) -> Result<(), Failure> {
    let entry = Trusted { dir: canonical(dir), sha256: content_hash(dir)? };
    let mut trusted: Vec<Trusted> = read(file).into_iter().filter(|old| old.dir != entry.dir).collect();
    trusted.push(entry);
    let failed = |error: std::io::Error| Failure::new("cannot save the trust list", file.display().to_string(), error.to_string(), "");
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(failed)?;
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({ "trusted": trusted })).expect("a trust list serializes");
    kelvin_engine::atomic_file::write(file, text.as_bytes()).map_err(failed)
}

pub fn check(plugin: &Plugin) -> Result<Option<String>, Failure> {
    check_in(&list(), plugin)
}

pub(crate) fn check_in(file: &Path, plugin: &Plugin) -> Result<Option<String>, Failure> {
    if plugin.manifest.runtime == Runtime::Js || plugin.scope == Scope::User {
        return Ok(None);
    }
    let dir = canonical(&plugin.dir);
    let cause = match read(file).into_iter().find(|entry| entry.dir == dir) {
        Some(entry) => {
            let live = content_hash(&plugin.dir)?;
            if entry.sha256 == live {
                return Ok(Some(live));
            }
            "its files changed after it was trusted, and Python runs without a sandbox"
        }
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
        let mut plugin = Plugin { manifest, dir: dir.clone(), scope: Scope::Project, source: String::new(), preview: None, stamp: Default::default() };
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

    fn project_plugin(name: &str) -> (PathBuf, Plugin) {
        let root = std::env::temp_dir().join("kelvin-plugins-tests").join(format!("trust-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        let dir = root.join("plugin");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.py"), "def run(kelvin, params):\n    return 1\n").unwrap();
        let manifest = Manifest::parse("id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        (root.join("trust.json"), Plugin { manifest, dir, scope: Scope::Project, source: String::new(), preview: None, stamp: Default::default() })
    }

    fn put(plugin: &Plugin, relative: &str, text: &str) {
        let path = plugin.dir.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn changed(file: &Path, plugin: &Plugin) -> bool {
        match check_in(file, plugin) {
            Ok(_) => false,
            Err(failure) => {
                assert!(failure.cause.contains("changed after it was trusted"), "{failure:?}");
                true
            }
        }
    }

    #[test]
    fn a_file_deep_in_the_plugin_is_part_of_the_trust() {
        let (file, plugin) = project_plugin("deep");
        put(&plugin, "a/b/c/d/e/deep.py", "x = 1\n");
        trust_in(&file, &plugin.dir).unwrap();
        check_in(&file, &plugin).unwrap();
        put(&plugin, "a/b/c/d/e/deep.py", "x = 2\n");
        assert!(changed(&file, &plugin));
    }

    #[test]
    fn hidden_files_are_part_of_the_trust_and_repository_data_is_not() {
        let (file, plugin) = project_plugin("hidden");
        trust_in(&file, &plugin.dir).unwrap();
        put(&plugin, ".git/index", "1");
        put(&plugin, ".DS_Store", "1");
        assert!(!changed(&file, &plugin));
        put(&plugin, ".helper.py", "x = 1\n");
        assert!(changed(&file, &plugin));
        trust_in(&file, &plugin.dir).unwrap();
        put(&plugin, ".helper.py", "x = 2\n");
        assert!(changed(&file, &plugin));
        trust_in(&file, &plugin.dir).unwrap();
        put(&plugin, ".lib/inner.py", "x = 1\n");
        assert!(changed(&file, &plugin));
    }

    fn refusal(file: &Path, plugin: &Plugin, said: &str) {
        for failure in [check_in(file, plugin).unwrap_err(), trust_in(file, &plugin.dir).unwrap_err()] {
            assert_eq!(failure.error, "cannot hash the plugin", "{said}: {failure:?}");
            assert!(failure.cause.contains(said), "{failure:?}");
        }
    }

    fn link_dir(target: &Path, link: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, link).unwrap();
        #[cfg(windows)]
        assert!(std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(link).arg(target).stdout(std::process::Stdio::null()).status().unwrap().success());
    }

    #[test]
    fn a_link_out_of_the_plugin_is_refused_and_a_link_within_it_is_followed_once() {
        let (file, plugin) = project_plugin("links");
        put(&plugin, "lib/a.py", "x = 1\n");
        link_dir(&plugin.dir, &plugin.dir.join("lib").join("again"));
        trust_in(&file, &plugin.dir).unwrap();
        check_in(&file, &plugin).unwrap();
        put(&plugin, "lib/a.py", "x = 2\n");
        assert!(changed(&file, &plugin));
        trust_in(&file, &plugin.dir).unwrap();
        let outside = plugin.dir.with_file_name("outside");
        std::fs::create_dir_all(&outside).unwrap();
        link_dir(&outside, &plugin.dir.join("vendor"));
        refusal(&file, &plugin, "outside the plugin folder");
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_from_outside_is_refused() {
        let (file, plugin) = project_plugin("linked-file");
        trust_in(&file, &plugin.dir).unwrap();
        let outside = plugin.dir.with_file_name("outside.py");
        std::fs::write(&outside, "x = 1\n").unwrap();
        std::os::unix::fs::symlink(&outside, plugin.dir.join("helper.py")).unwrap();
        refusal(&file, &plugin, "outside the plugin folder");
    }

    #[test]
    fn what_cannot_be_hashed_is_refused() {
        let (file, plugin) = project_plugin("closed");
        trust_in(&file, &plugin.dir).unwrap();
        let gone = plugin.dir.join("gone");
        std::fs::create_dir(&gone).unwrap();
        link_dir(&gone, &plugin.dir.join("dangling"));
        std::fs::remove_dir(&gone).unwrap();
        let failure = check_in(&file, &plugin).unwrap_err();
        assert_eq!(failure.error, "cannot hash the plugin", "{failure:?} {:?}", std::fs::metadata(plugin.dir.join("dangling")));

        let (file, plugin) = project_plugin("large");
        trust_in(&file, &plugin.dir).unwrap();
        std::fs::File::create(plugin.dir.join("big.bin")).unwrap().set_len(MAX_BYTES).unwrap();
        refusal(&file, &plugin, "more than 64 MiB");

        let (file, plugin) = project_plugin("crowded");
        trust_in(&file, &plugin.dir).unwrap();
        for number in 0..MAX_FILES {
            std::fs::write(plugin.dir.join(format!("n{number}")), "").unwrap();
        }
        refusal(&file, &plugin, "more than 4096 files");
    }

    #[test]
    fn python_cache_files_are_ignored_and_other_files_beside_them_are_not() {
        let (file, plugin) = project_plugin("pycache");
        trust_in(&file, &plugin.dir).unwrap();
        put(&plugin, "__pycache__/p.cpython-314.pyc", "compiled");
        put(&plugin, "lib/__pycache__/a.cpython-314.opt-1.pyc", "compiled");
        assert!(!changed(&file, &plugin));
        for planted in ["__pycache__/evil.py", "__pycache__/evil.pyc", "evil.pyc"] {
            trust_in(&file, &plugin.dir).unwrap();
            put(&plugin, planted, "x = 1\n");
            assert!(changed(&file, &plugin), "{planted}");
        }
    }

    #[test]
    fn a_plain_plugin_keeps_the_hash_it_was_trusted_with() {
        let (_, plugin) = project_plugin("compatible");
        put(&plugin, "lib/a.py", "x = 1\n");
        let before = b"lib/a.py\x006\x00x = 1\np.py\x0038\x00def run(kelvin, params):\n    return 1\n";
        assert_eq!(content_hash(&plugin.dir).unwrap(), kelvin_engine::vcs::sha256::hash256_hex_string(before));
    }
}
