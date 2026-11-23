// Port of KiCad 10.0.8 common/project/project_local_settings.cpp.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::json;
use crate::pcb::layer::Lset;
use crate::settings::layer_settings_utils::{VISIBILITY_LAYERS, render_layer_from_visibility_string};
use super::project_file::ProjectFileError;

#[derive(Debug, Clone, PartialEq)]
pub struct LocalSettings {
    document: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Opacity {
    pub tracks: f64,
    pub vias: f64,
    pub pads: f64,
    pub zones: f64,
    pub images: f64,
    pub shapes: f64,
}

impl Default for Opacity {
    fn default() -> Opacity {
        Opacity { tracks: 1.0, vias: 1.0, pads: 1.0, zones: 0.6, images: 0.6, shapes: 1.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PcbSelectionFilter {
    pub footprints: bool,
    pub text: bool,
    pub tracks: bool,
    pub vias: bool,
    pub pads: bool,
    pub graphics: bool,
    pub zones: bool,
    pub keepouts: bool,
    pub dimensions: bool,
    pub locked_items: bool,
    pub other_items: bool,
}

impl Default for PcbSelectionFilter {
    fn default() -> PcbSelectionFilter {
        PcbSelectionFilter {
            footprints: true,
            text: true,
            tracks: true,
            vias: true,
            pads: true,
            graphics: true,
            zones: true,
            keepouts: true,
            dimensions: true,
            locked_items: true,
            other_items: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchSelectionFilter {
    pub symbols: bool,
    pub text: bool,
    pub wires: bool,
    pub labels: bool,
    pub pins: bool,
    pub graphics: bool,
    pub images: bool,
}

impl Default for SchSelectionFilter {
    fn default() -> SchSelectionFilter {
        SchSelectionFilter { symbols: true, text: true, wires: true, labels: true, pins: true, graphics: true, images: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoardLocalSettings {
    pub active_layer: i64,
    pub active_layer_preset: String,
    pub auto_track_width: bool,
    pub hidden_netclasses: Vec<String>,
    pub hidden_nets: Vec<String>,
    pub high_contrast_mode: i64,
    pub net_color_mode: i64,
    pub opacity: Opacity,
    pub selection_filter: PcbSelectionFilter,
    pub visible_items: Vec<String>,
    pub visible_layers: String,
    pub zone_display_mode: i64,
    pub prototype_zone_fills: bool,
}

pub fn visible_user_layers(items: &[String]) -> BTreeSet<i32> {
    let all = || VISIBILITY_LAYERS.iter().map(|&(_, layer)| layer).collect();
    if items.is_empty() {
        return all();
    }
    let visible: BTreeSet<i32> = items.iter().filter_map(|item| render_layer_from_visibility_string(item)).collect();
    if visible.is_empty() && !items.iter().any(|item| item == "none") { all() } else { visible }
}

pub fn visible_items_names(visible: &BTreeSet<i32>) -> Vec<String> {
    let mut layers: Vec<(i32, &str)> = VISIBILITY_LAYERS.iter().map(|&(name, layer)| (layer, name)).filter(|(layer, _)| visible.contains(layer)).collect();
    layers.sort();
    let names: Vec<String> = layers.into_iter().map(|(_, name)| name.to_string()).collect();
    if names.is_empty() { vec!["none".to_string()] } else { names }
}

impl LocalSettings {
    pub fn new_default(file_name: &str) -> LocalSettings {
        let visible_items: Vec<&str> = {
            let mut layers: Vec<(i32, &str)> = VISIBILITY_LAYERS.iter().map(|&(name, layer)| (layer, name)).collect();
            layers.sort();
            layers.into_iter().map(|(_, name)| name).collect()
        };
        let pcb_filter = serde_json::json!({
            "dimensions": true, "footprints": true, "graphics": true, "keepouts": true, "lockedItems": false,
            "otherItems": true, "pads": true, "text": true, "tracks": true, "vias": true, "zones": true,
        });
        let sch_filter = serde_json::json!({
            "graphics": true, "images": true, "labels": true, "lockedItems": false, "otherItems": true, "pins": true,
            "ruleAreas": true, "symbols": true, "text": true, "wires": true,
        });
        let document = serde_json::json!({
            "board": {
                "active_layer": 0,
                "active_layer_preset": "",
                "auto_track_width": true,
                "hidden_netclasses": [],
                "hidden_nets": [],
                "high_contrast_mode": 0,
                "net_color_mode": 1,
                "opacity": serde_json::to_value(Opacity::default()).expect("opacities are JSON"),
                "prototype_zone_fills": false,
                "selection_filter": pcb_filter,
                "visible_items": visible_items,
                "visible_layers": "ffffffff_ffffffff_ffffffff_ffffffff",
                "zone_display_mode": 0,
            },
            "git": { "integration_disabled": false, "repo_type": "", "repo_username": "", "ssh_key": "" },
            "meta": { "filename": file_name, "version": 5 },
            "net_inspector_panel": {
                "col_hidden": [], "col_order": [], "col_widths": [], "custom_group_rules": [], "expanded_rows": [],
                "filter_by_net_name": true, "filter_by_netclass": true, "filter_text": "", "group_by_constraint": false,
                "group_by_netclass": false, "show_time_domain_details": false, "show_unconnected_nets": false,
                "show_zero_pad_nets": false, "sort_ascending": true, "sorting_column": -1,
            },
            "open_jobsets": [],
            "project": { "files": [] },
            "schematic": { "hierarchy_collapsed": [], "selection_filter": sch_filter },
        });
        LocalSettings { document }
    }

    pub fn parse(text: &str) -> Result<LocalSettings, ProjectFileError> {
        let document = json::parse(text).map_err(ProjectFileError::Json)?;
        if !document.is_object() {
            return Err(ProjectFileError::NotAnObject);
        }
        Ok(LocalSettings { document })
    }

    pub fn apply_defaults(&mut self) {
        super::project_file::defaults::merge_missing(&mut self.document, LocalSettings::new_default("").document);
    }

    pub fn write(&self) -> String {
        json::dump(&self.document)
    }

    pub fn get(&self, path: &str) -> Option<&Value> {
        json::at(&self.document, path)
    }

    pub fn set(&mut self, path: &str, value: Value) {
        json::set(&mut self.document, path, value);
    }

    pub fn board(&self) -> BoardLocalSettings {
        let get = |path: &str| self.get(&format!("board.{path}"));
        let text = |path: &str| get(path).and_then(Value::as_str).map(String::from);
        let flag = |path: &str, default: bool| get(path).and_then(Value::as_bool).unwrap_or(default);
        let number = |path: &str, default: i64| get(path).and_then(Value::as_i64).unwrap_or(default);
        let strings = |path: &str| -> Vec<String> {
            get(path).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default()
        };
        BoardLocalSettings {
            active_layer: number("active_layer", 0),
            active_layer_preset: text("active_layer_preset").unwrap_or_default(),
            auto_track_width: flag("auto_track_width", true),
            hidden_netclasses: strings("hidden_netclasses"),
            hidden_nets: strings("hidden_nets"),
            high_contrast_mode: number("high_contrast_mode", 0),
            net_color_mode: number("net_color_mode", 1),
            opacity: get("opacity").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(),
            selection_filter: get("selection_filter").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(),
            visible_items: strings("visible_items"),
            visible_layers: text("visible_layers").unwrap_or_default(),
            zone_display_mode: number("zone_display_mode", 0),
            prototype_zone_fills: flag("prototype_zone_fills", false),
        }
    }

    pub fn set_board(&mut self, board: &BoardLocalSettings) {
        let Value::Object(members) = serde_json::to_value(board).expect("board settings are JSON") else {
            unreachable!("a struct serializes to an object")
        };
        for (key, value) in members {
            self.set(&format!("board.{key}"), value);
        }
    }

    pub fn set_legacy_view(&mut self, layers: Option<Lset>, items: Option<&BTreeSet<i32>>) {
        if let Some(layers) = layers {
            self.set("board.visible_layers", Value::String(layers.fmt_hex()));
        }
        if let Some(items) = items {
            self.set("board.visible_items", serde_json::json!(visible_items_names(items)));
        }
    }

    pub fn schematic_selection_filter(&self) -> SchSelectionFilter {
        self.get("schematic.selection_filter").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_settings_round_trip_and_keep_other_keys() {
        let mut local = LocalSettings::parse(
            "{\"board\": {\"active_layer\": 4, \"net_color_mode\": 0, \"extra\": true}, \"git\": {\"ssh_key\": \"\"}}",
        )
        .unwrap();
        let mut board = local.board();
        assert_eq!((board.active_layer, board.net_color_mode, board.opacity.zones), (4, 0, 0.6));
        board.active_layer = 31;
        local.set_board(&board);
        assert_eq!(local.board(), board);
        assert_eq!(local.get("board.extra"), Some(&Value::Bool(true)));
        assert_eq!(local.get("git.ssh_key"), Some(&Value::String(String::new())));
    }

    #[test]
    fn apply_defaults_fills_missing_keys_and_keeps_present_ones() {
        let mut local = LocalSettings::parse("{\"board\": {\"active_layer\": 4, \"extra\": true}}").unwrap();
        local.apply_defaults();
        assert_eq!(local.get("board.active_layer"), Some(&Value::from(4)));
        assert_eq!(local.get("board.extra"), Some(&Value::Bool(true)));
        assert_eq!(local.get("board.net_color_mode"), Some(&Value::from(1)));
        assert_eq!(local.get("meta.version"), Some(&Value::from(5)));
        assert_eq!(local.get("git.repo_type"), Some(&Value::String(String::new())));
    }
}
