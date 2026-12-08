use std::path::Path;

use kelvin_engine::pcb::model3d::cache::ModelCache;
use kelvin_engine::project::{user_settings_dir, Project};
use serde_json::{Value, json};

use crate::dialogs::session_only;
use super::Viewer3d;
use crate::shell::State;

const FILE: &str = "kelvin.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    pub fill_missing: bool,
    pub hide_synthesized: bool,
}

impl Parts {
    pub fn synthesized(self) -> bool {
        self.fill_missing && !self.hide_synthesized
    }

    pub fn model_cache(self, project: Option<&Project>, board_dir: &Path) -> ModelCache {
        let cache = ModelCache::new(project, board_dir);
        if self.fill_missing { cache.with_installed_libraries() } else { cache }
    }
}

fn read(dir: &Path) -> Result<Value, String> {
    let path = dir.join(FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map_err(|error| format!("{} is not valid JSON ({error}); fix or delete it", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

pub fn load(dir: &Path) -> Parts {
    let settings = read(dir).unwrap_or_else(|_| json!({}));
    let flag = |pointer: &str| settings.pointer(pointer).and_then(Value::as_bool).unwrap_or(false);
    Parts { fill_missing: flag("/missing_models/fill"), hide_synthesized: flag("/missing_models/hide_synthesized") }
}

pub fn save(dir: &Path, parts: Parts) -> Result<(), String> {
    let mut settings = read(dir)?;
    settings["missing_models"] = json!({ "fill": parts.fill_missing, "hide_synthesized": parts.hide_synthesized });
    std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let path = dir.join(FILE);
    kelvin_engine::atomic_file::write(&path, serde_json::to_string_pretty(&settings).expect("a JSON value serializes").as_bytes()).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn at_start() -> Parts {
    if session_only() {
        return Parts::default();
    }
    user_settings_dir().map_or_else(Parts::default, |dir| load(&dir))
}

impl Viewer3d {
    pub fn shown_parts(&self) -> Parts {
        Parts { fill_missing: self.parts.fill_missing || self.studio_shown(), ..self.parts }
    }
}

impl State {
    pub(super) fn refresh_model_parts(&mut self) {
        let shown = self.viewer3d.built.is_some() || self.viewer3d.building();
        self.viewer3d.forget_models();
        self.set_selection(std::collections::HashSet::clone(&self.selected));
        if shown {
            self.start_3d_build(true);
        }
    }

    pub fn show_synthesized_parts(&mut self) {
        let fill_missing = self.viewer3d.parts.fill_missing || !self.viewer3d.studio_shown();
        self.set_missing_model_parts(Parts { fill_missing, hide_synthesized: false });
    }

    pub fn set_missing_model_parts(&mut self, parts: Parts) {
        if self.viewer3d.parts == parts {
            return;
        }
        self.viewer3d.parts = parts;
        self.refresh_model_parts();
        if !session_only()
            && let Some(dir) = user_settings_dir()
            && let Err(error) = save(&dir, parts)
        {
            self.toast("3D view", format!("The choice could not be saved: {error}"), false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_models_are_filled_in_where_the_studio_picture_shows_and_otherwise_on_the_switch() {
        let mut viewer = Viewer3d::default();
        assert!(viewer.shown_parts().synthesized());
        viewer.cfg.render_engine = 1;
        assert!(!viewer.shown_parts().fill_missing);
        viewer.cfg.render_engine = 0;
        viewer.look.studio = false;
        assert!(!viewer.shown_parts().fill_missing);
        viewer.parts.fill_missing = true;
        assert!(viewer.shown_parts().synthesized());
        viewer.look.studio = true;
        viewer.parts.hide_synthesized = true;
        assert!(viewer.shown_parts().fill_missing && !viewer.shown_parts().synthesized());
    }

    #[test]
    fn kicad_behaviour_is_the_default_and_the_choice_keeps_other_settings() {
        let dir = std::env::temp_dir().join(format!("kelvin-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load(&dir), Parts::default());
        assert!(!load(&dir).synthesized());
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        std::fs::write(dir.join(FILE), r#"{"appearance":{"theme":"dark"}}"#).expect("settings");
        let chosen = Parts { fill_missing: true, hide_synthesized: true };
        save(&dir, chosen).expect("saved");
        assert_eq!(load(&dir), chosen);
        assert!(!chosen.synthesized());
        assert_eq!(read(&dir).expect("json")["appearance"]["theme"], "dark");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
