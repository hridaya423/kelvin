// Port of KiCad 10.0.8 common/settings/json_settings.cpp and common/settings/nested_settings.cpp.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::project::json::{self, JsonError};

use super::params::{ParamValue, Params};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsLoc {
    User,
    Project,
    Colors,
    Toolbars,
    Nested,
    None,
}

#[derive(Debug)]
pub enum SettingsError {
    Io(PathBuf, io::Error),
    Parse(PathBuf, JsonError),
    Missing(PathBuf),
    VersionUnreadable,
    MigrationFailed(i32),
    NestedMissing(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingsError::Io(path, error) => write!(f, "{}: {error}", path.display()),
            SettingsError::Parse(path, error) => write!(f, "{}: {error}", path.display()),
            SettingsError::Missing(path) => write!(f, "{}: no such file", path.display()),
            SettingsError::VersionUnreadable => write!(f, "meta.version is missing or not an integer"),
            SettingsError::MigrationFailed(version) => write!(f, "migration from schema version {version} failed"),
            SettingsError::NestedMissing(path) => write!(f, "the parent has no nested settings at {path}"),
        }
    }
}

impl std::error::Error for SettingsError {}

pub type Migrator = fn(&mut Value) -> bool;

/// The JSON data that a settings object and its parent share: `JSON_SETTINGS_INTERNALS` with the state of the owning `JSON_SETTINGS`.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonDocument {
    pub internals: Value,
    pub original: Value,
    pub modified: bool,
}

impl JsonDocument {
    pub fn contains(&self, path: &str) -> bool {
        json::at(&self.internals, path).is_some()
    }

    pub fn get_json(&self, path: &str) -> Option<&Value> {
        json::at(&self.internals, path)
    }

    pub fn get<T: ParamValue>(&self, path: &str) -> Option<T> {
        self.get_json(path).and_then(T::from_json)
    }

    pub fn set(&mut self, path: &str, value: Value) {
        json::set(&mut self.internals, path, value);
    }

    /// `ReleaseNestedSettings`: flush the nested state into this document and keep the modified flag honest.
    pub fn release_nested_settings<N: Params + Default>(&mut self, nested: &mut NestedSettings<N>) {
        self.modified |= nested.save_to_file(self, false);
    }
}

fn update_merge(target: &mut Value, source: &Value) {
    let Value::Object(source_members) = source else {
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let target_members = target.as_object_mut().expect("the target is an object");
    for (key, value) in source_members {
        match target_members.get_mut(key) {
            Some(existing) if existing.is_object() && value.is_object() => update_merge(existing, value),
            _ => {
                target_members.insert(key.clone(), value.clone());
            }
        }
    }
}

fn update_shallow(target: &mut Value, source: &Value) {
    let Value::Object(source_members) = source else {
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let target_members = target.as_object_mut().expect("the target is an object");
    for (key, value) in source_members {
        target_members.insert(key.clone(), value.clone());
    }
}

#[derive(Debug)]
pub struct JsonSettings<T: Params + Default> {
    pub values: T,
    pub doc: JsonDocument,
    pub filename: String,
    pub file_ext: &'static str,
    pub location: SettingsLoc,
    pub schema_version: i32,
    pub create_if_missing: bool,
    pub create_if_default: bool,
    pub write_file: bool,
    pub reset_params_if_missing: bool,
    pub is_future_format: bool,
    migrators: BTreeMap<i32, (i32, Migrator)>,
}

impl<T: Params + Default> JsonSettings<T> {
    pub fn new(filename: &str, location: SettingsLoc, schema_version: i32) -> JsonSettings<T> {
        JsonSettings::with_flags(filename, location, schema_version, true, true, true)
    }

    pub fn with_flags(filename: &str, location: SettingsLoc, schema_version: i32, create_if_missing: bool, create_if_default: bool, write_file: bool) -> JsonSettings<T> {
        let mut settings = JsonSettings {
            values: T::default(),
            doc: JsonDocument { internals: Value::Null, original: Value::Null, modified: false },
            filename: filename.to_string(),
            file_ext: "json",
            location,
            schema_version,
            create_if_missing,
            create_if_default,
            write_file,
            reset_params_if_missing: true,
            is_future_format: false,
            migrators: BTreeMap::new(),
        };
        let full_filename = settings.full_filename();
        settings.doc.set("meta.filename", Value::String(full_filename));
        settings
    }

    pub fn full_filename(&self) -> String {
        match self.filename.rsplit_once('.') {
            Some((_, ext)) if ext == self.file_ext => self.filename.clone(),
            _ => format!("{}.{}", self.filename, self.file_ext),
        }
    }

    pub fn get<V: ParamValue>(&self, path: &str) -> Option<V> {
        self.doc.get(path)
    }

    pub fn set(&mut self, path: &str, value: Value) {
        self.doc.set(path, value);
    }

    pub fn contains(&self, path: &str) -> bool {
        self.doc.contains(path)
    }

    pub fn register_migration(&mut self, old_schema_version: i32, new_schema_version: i32, migrator: Migrator) {
        assert!(new_schema_version > old_schema_version && new_schema_version <= self.schema_version);
        self.migrators.insert(old_schema_version, (new_schema_version, migrator));
    }

    pub fn load(&mut self) {
        self.values.load(&self.doc.internals, self.reset_params_if_missing);
    }

    pub fn store(&mut self) -> bool {
        let modified_version = match self.doc.get::<i32>("meta.version") {
            Some(file_version) => file_version != self.schema_version,
            None => !self.reset_params_if_missing,
        };
        let modified = self.values.store(&mut self.doc.internals, self.reset_params_if_missing);
        self.doc.set("meta.version", Value::from(self.schema_version));
        self.doc.modified |= modified | modified_version;
        self.doc.modified
    }

    pub fn reset_to_defaults(&mut self) {
        self.values.set_defaults();
    }

    pub fn migrate(&mut self) -> bool {
        let Some(mut file_version) = self.doc.get::<i32>("meta.version") else {
            return false;
        };
        while file_version < self.schema_version {
            let Some(&(new_version, migrator)) = self.migrators.get(&file_version) else {
                return false;
            };
            if !migrator(&mut self.doc.internals) {
                return false;
            }
            file_version = new_version;
            self.doc.set("meta.version", Value::from(file_version));
        }
        true
    }

    fn path_in(&self, dir: Option<&Path>) -> PathBuf {
        let name = format!("{}.{}", self.filename, self.file_ext);
        match dir {
            Some(dir) => dir.join(name),
            None => PathBuf::from(name),
        }
    }

    /// Loads defaults first, then the file. A missing, unreadable or unmigratable file reports an error and leaves the defaults and whatever loaded.
    pub fn load_from_file(&mut self, dir: Option<&Path>) -> Result<(), SettingsError> {
        self.doc.internals = Value::Null;
        self.load();
        let path = self.path_in(dir);
        let mut outcome = Ok(());
        let mut migrated = false;

        if !path.exists() {
            outcome = Err(SettingsError::Missing(path.clone()));
        } else {
            if fs::metadata(&path).map(|meta| meta.permissions().readonly()).unwrap_or(false) {
                self.write_file = false;
            }
            match fs::read_to_string(&path).map_err(|error| SettingsError::Io(path.clone(), error)).and_then(|text| json::parse(&text).map_err(|error| SettingsError::Parse(path.clone(), error))) {
                Ok(document) => {
                    self.doc.internals = document.clone();
                    self.doc.original = document;
                    match self.doc.get::<i32>("meta.version") {
                        None => outcome = Err(SettingsError::VersionUnreadable),
                        Some(file_version) if file_version >= 0 && file_version < self.schema_version => {
                            if self.migrate() {
                                migrated = true;
                            } else {
                                outcome = Err(SettingsError::MigrationFailed(file_version));
                            }
                        }
                        Some(file_version) if file_version > self.schema_version => self.is_future_format = true,
                        Some(_) => {}
                    }
                }
                Err(error) => outcome = Err(error),
            }
        }

        self.load();
        self.doc.modified = false;

        if self.write_file && migrated {
            let _ = self.save_to_file(dir, true);
        }
        outcome
    }

    pub fn load_from_raw_file(&mut self, path: &Path) -> Result<(), SettingsError> {
        let text = fs::read_to_string(path).map_err(|error| SettingsError::Io(path.to_path_buf(), error))?;
        self.doc.internals = json::parse(&text).map_err(|error| SettingsError::Parse(path.to_path_buf(), error))?;
        self.load();
        Ok(())
    }

    /// `JSON_SETTINGS::formatFileContents`: the original file contents with the current values merged in, so unknown keys survive.
    pub fn format_file_contents(&self) -> String {
        let mut to_save = self.doc.original.clone();
        let mut cleared = Vec::new();
        self.values.clear_unknown_key_paths("", &mut cleared);
        for path in cleared {
            json::set(&mut to_save, &path, Value::Object(Map::new()));
        }
        update_merge(&mut to_save, &self.doc.internals);
        json::dump(&to_save)
    }

    pub fn format_as_string(&mut self) -> String {
        self.store();
        json::dump(&self.doc.internals)
    }

    /// Returns `Ok(true)` when the file was written and `Ok(false)` when KiCad would skip the write.
    pub fn save_to_file(&mut self, dir: Option<&Path>, force: bool) -> bool {
        self.try_save_to_file(dir, force).unwrap_or(false)
    }

    pub fn try_save_to_file(&mut self, dir: Option<&Path>, force: bool) -> Result<bool, SettingsError> {
        if !self.write_file || self.filename.is_empty() {
            return Ok(false);
        }
        let path = self.path_in(dir);
        if !self.create_if_missing && !path.is_file() {
            return Ok(false);
        }
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty() && !parent.is_dir()) {
            if fs::create_dir(parent).is_err() {
                return Ok(false);
            }
        }
        if path.is_file() && fs::metadata(&path).map(|meta| meta.permissions().readonly()).unwrap_or(false) {
            return Ok(false);
        }

        let modified = self.store();
        if !modified && !force && path.is_file() {
            return Ok(false);
        }
        if !modified && !force && !self.create_if_default {
            return Ok(false);
        }

        let payload = self.format_file_contents();
        if !force {
            if let Ok(current) = fs::read(&path) {
                if current == payload.as_bytes() {
                    self.doc.modified = false;
                    return Ok(false);
                }
            }
        }
        atomic_write(&path, payload.as_bytes()).map_err(|error| SettingsError::Io(path.clone(), error))?;
        self.doc.modified = false;
        Ok(true)
    }
}

fn atomic_write(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut temp_name = path.file_name().map(|name| name.to_os_string()).unwrap_or_default();
    temp_name.push(".tmp");
    let temp = path.with_file_name(temp_name);
    fs::write(&temp, contents)?;
    fs::rename(&temp, path).inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })
}

/// A settings object that lives at `path` inside its parent's document instead of in a file of its own.
#[derive(Debug)]
pub struct NestedSettings<T: Params + Default> {
    pub settings: JsonSettings<T>,
    pub path: String,
}

impl<T: Params + Default> NestedSettings<T> {
    pub fn new(name: &str, schema_version: i32, path: &str) -> NestedSettings<T> {
        NestedSettings { settings: JsonSettings::with_flags(name, SettingsLoc::Nested, schema_version, true, true, true), path: path.to_string() }
    }

    pub fn load_from_file(&mut self, parent: &JsonDocument) -> Result<(), SettingsError> {
        let settings = &mut self.settings;
        settings.doc.internals = Value::Null;
        let mut outcome = Err(SettingsError::NestedMissing(self.path.clone()));
        if let Some(nested) = parent.get_json(&self.path) {
            if nested.is_object() {
                update_shallow(&mut settings.doc.internals, nested);
                outcome = Ok(());
            }
        }
        if outcome.is_ok() {
            match settings.doc.get::<i32>("meta.version") {
                None => outcome = Err(SettingsError::VersionUnreadable),
                Some(file_version) if file_version >= 0 && file_version < settings.schema_version => {
                    if !settings.migrate() {
                        outcome = Err(SettingsError::MigrationFailed(file_version));
                    }
                }
                Some(_) => {}
            }
        }
        settings.load();
        outcome
    }

    /// Returns whether the nested document differs from the parent's copy or any parameter changed.
    pub fn save_to_file(&mut self, parent: &mut JsonDocument, force: bool) -> bool {
        let settings = &mut self.settings;
        let in_parent = parent.get_json(&self.path).cloned();
        let mut modified = in_parent.as_ref() != Some(&settings.doc.internals);
        modified |= settings.store();

        let mut cleared = Vec::new();
        settings.values.clear_unknown_key_paths("", &mut cleared);
        for param_path in cleared {
            let full_path = format!("{}.{}", self.path, param_path);
            if json::at(&parent.original, &full_path).is_some() {
                json::set(&mut parent.original, &full_path, Value::Object(Map::new()));
            }
        }

        if modified || force {
            let mut merged = in_parent.unwrap_or(Value::Null);
            update_shallow(&mut merged, &settings.doc.internals);
            json::set(&mut parent.internals, &self.path, merged);
        }
        modified
    }
}

pub fn at_mut<'a>(root: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    path.split('.').try_fold(root, |node, key| node.get_mut(key))
}

pub fn erase(root: &mut Value, path: &str) {
    let (parent, key) = path.rsplit_once('.').map_or((None, path), |(parent, key)| (Some(parent), key));
    let node = match parent {
        Some(parent) => at_mut(root, parent),
        None => Some(root),
    };
    if let Some(members) = node.and_then(Value::as_object_mut) {
        members.remove(key);
    }
}
