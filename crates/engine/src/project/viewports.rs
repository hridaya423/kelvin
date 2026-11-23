// Port of KiCad 10.0.8 common/project/board_project_settings.cpp: PARAM_VIEWPORT (the "board.viewports" list of the project file) and the struct VIEWPORT of include/project/board_project_settings.h.

use serde_json::{Value, json};

use super::project_file::ProjectFile;

pub const PATH: &str = "board.viewports";

#[derive(Clone, Debug, PartialEq)]
pub struct Viewport {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Viewport {
    pub fn to_json(&self) -> Value {
        json!({ "name": self.name, "x": self.x, "y": self.y, "w": self.w, "h": self.h })
    }

    pub fn from_json(value: &Value) -> Option<Viewport> {
        let name = value.get("name")?.as_str()?.to_owned();
        let number = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(0.0);
        Some(Viewport { name, x: number("x"), y: number("y"), w: number("w"), h: number("h") })
    }
}

pub fn viewports(file: &ProjectFile) -> Vec<Viewport> {
    let Some(Value::Array(items)) = file.get(PATH) else { return Vec::new() };
    let mut viewports: Vec<Viewport> = Vec::new();
    for viewport in items.iter().filter_map(Viewport::from_json) {
        if !viewports.iter().any(|existing| existing.name == viewport.name) {
            viewports.push(viewport);
        }
    }
    viewports.sort_by(|a, b| a.name.cmp(&b.name));
    viewports
}
