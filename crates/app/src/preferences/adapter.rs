use std::path::Path;

use serde_json::{Value, json};

use super::{Preferences, panel};
use crate::dialogs::session_only;
use crate::shell::State;

const FILE: &str = "kelvin.json";
const NAME: &str = "WGPU_ADAPTER_NAME";
const POWER: &str = "WGPU_POWER_PREF";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Adapter {
    Automatic,
    HighPerformance,
    Named(String),
}

impl Adapter {
    fn from_setting(text: &str) -> Self {
        match text {
            "" | "automatic" => Self::Automatic,
            "high" => Self::HighPerformance,
            name => Self::Named(name.to_owned()),
        }
    }

    fn setting(&self) -> &str {
        match self {
            Self::Automatic => "automatic",
            Self::HighPerformance => "high",
            Self::Named(name) => name,
        }
    }

    fn environment(&self) -> Option<(&'static str, String)> {
        match self {
            Self::Automatic => None,
            Self::HighPerformance => Some((POWER, "high".to_owned())),
            Self::Named(name) => Some((NAME, name.clone())),
        }
    }
}

fn read(dir: &Path) -> Value {
    std::fs::read_to_string(dir.join(FILE)).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_else(|| json!({}))
}

pub fn load(dir: &Path) -> Adapter {
    Adapter::from_setting(read(dir).pointer("/rendering/adapter").and_then(Value::as_str).unwrap_or_default())
}

pub fn save(dir: &Path, adapter: &Adapter) -> std::io::Result<()> {
    let mut settings = read(dir);
    settings["rendering"] = json!({ "adapter": adapter.setting() });
    std::fs::create_dir_all(dir)?;
    kelvin_engine::atomic_file::write(&dir.join(FILE), serde_json::to_string_pretty(&settings).expect("a JSON value serializes").as_bytes())
}

pub fn start_up_environment(dir: &Path, is_set: impl Fn(&str) -> bool) -> Option<(&'static str, String)> {
    if is_set(NAME) || is_set(POWER) {
        return None;
    }
    load(dir).environment()
}

pub fn apply_at_start() {
    let Some(dir) = kelvin_engine::project::user_settings_dir() else { return };
    if let Some((variable, value)) = start_up_environment(&dir, |name| std::env::var_os(name).is_some()) {
        unsafe { std::env::set_var(variable, value) };
    }
}

pub(super) fn open_state() -> (Adapter, Vec<String>) {
    if session_only() {
        return (Adapter::Automatic, Vec::new());
    }
    let adapter = kelvin_engine::project::user_settings_dir().map_or(Adapter::Automatic, |dir| load(&dir));
    (adapter, kelvin_render::adapter_names())
}

impl Preferences {
    pub fn adapter_choices(&self) -> Vec<(String, Adapter)> {
        let named = self.adapters.iter().cloned().map(|name| (name.clone(), Adapter::Named(name)));
        let current = match &self.adapter {
            Adapter::Named(name) if !self.adapters.iter().any(|known| known.to_lowercase().contains(&name.to_lowercase())) => Some((format!("{name} (not found)"), self.adapter.clone())),
            _ => None,
        };
        [("Automatic".to_owned(), Adapter::Automatic), ("High performance".to_owned(), Adapter::HighPerformance)].into_iter().chain(named).chain(current).collect()
    }

    pub(super) fn save_adapter(&self, dir: &Path) {
        if self.adapter != self.adapter_before {
            let _ = save(dir, &self.adapter);
        }
    }
}

impl State {
    pub fn preferences_adapter(&mut self, adapter: Adapter) {
        panel(self).adapter = adapter;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kelvin-adapter-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_choice_is_stored_in_a_file_of_its_own_and_sets_the_variable_that_rune_reads() {
        let dir = scratch("store");
        assert_eq!(load(&dir), Adapter::Automatic);
        assert_eq!(start_up_environment(&dir, |_| false), None);

        save(&dir, &Adapter::HighPerformance).unwrap();
        assert_eq!(start_up_environment(&dir, |_| false), Some((POWER, "high".to_owned())));

        save(&dir, &Adapter::Named("RTX 4070".to_owned())).unwrap();
        assert_eq!(load(&dir), Adapter::Named("RTX 4070".to_owned()));
        assert_eq!(start_up_environment(&dir, |_| false), Some((NAME, "RTX 4070".to_owned())));

        save(&dir, &Adapter::Automatic).unwrap();
        assert_eq!(start_up_environment(&dir, |_| false), None);
        assert!(!dir.join("kicad_common.json").exists(), "KiCad's settings files stay as KiCad writes them");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_variable_that_the_user_set_wins_over_the_setting() {
        let dir = scratch("wins");
        save(&dir, &Adapter::Named("RTX".to_owned())).unwrap();
        assert_eq!(start_up_environment(&dir, |name| name == POWER), None);
        assert_eq!(start_up_environment(&dir, |name| name == NAME), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_preferences_page_picks_a_choice_and_ok_stores_it_and_a_missing_name_shows_as_not_found() {
        let mut s = State::blank();
        s.open_preferences();
        panel(&mut s).adapters = vec!["NVIDIA GeForce RTX 4070 Ti".to_owned(), "Intel(R) UHD Graphics 770".to_owned()];
        s.preferences_adapter(Adapter::Named("GeForce".to_owned()));
        let labels: Vec<String> = s.preferences.as_ref().unwrap().adapter_choices().into_iter().map(|(label, _)| label).collect();
        assert_eq!(labels, ["Automatic", "High performance", "NVIDIA GeForce RTX 4070 Ti", "Intel(R) UHD Graphics 770"]);
        s.preferences_adapter(Adapter::Named("Radeon".to_owned()));
        let labels: Vec<String> = s.preferences.as_ref().unwrap().adapter_choices().into_iter().map(|(label, _)| label).collect();
        assert_eq!(labels.last().unwrap(), "Radeon (not found)");

        let dir = scratch("page");
        s.preferences.as_ref().unwrap().save_adapter(&dir);
        assert_eq!(load(&dir), Adapter::Named("Radeon".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
