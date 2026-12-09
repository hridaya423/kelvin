use std::path::Path;

use serde_json::{Value, json};

use super::appearance::{FILE, read};
use crate::dialogs::session_only;

pub const LABEL: &str = "Move (M) keeps wires attached";

pub fn load(dir: &Path) -> bool {
    read(dir).pointer("/schematic/move_keeps_wires").and_then(Value::as_bool).unwrap_or(true)
}

pub fn save(dir: &Path, keeps: bool) -> std::io::Result<()> {
    let mut settings = read(dir);
    settings["schematic"]["move_keeps_wires"] = json!(keeps);
    std::fs::create_dir_all(dir)?;
    kelvin_engine::atomic_file::write(&dir.join(FILE), serde_json::to_string_pretty(&settings).expect("a JSON value serializes").as_bytes())
}

pub fn at_start() -> bool {
    if session_only() {
        return true;
    }
    kelvin_engine::project::user_settings_dir().is_none_or(|dir| load(&dir))
}

