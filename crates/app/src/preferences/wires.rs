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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_keep_their_wires_until_the_user_asks_for_kicads_plain_move() {
        let dir = std::env::temp_dir().join(format!("kelvin-wires-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(load(&dir));
        crate::preferences::appearance::save(&dir, crate::theme::Appearance::Cold).unwrap();
        save(&dir, false).unwrap();
        assert!(!load(&dir));
        assert_eq!(crate::preferences::appearance::load(&dir), crate::theme::Appearance::Cold, "the other Kelvin settings stay");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
