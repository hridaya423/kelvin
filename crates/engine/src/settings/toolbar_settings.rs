// Port of KiCad 10.0.8 common/tool/ui/toolbar_configuration.cpp.

use std::path::Path;

use serde_json::{Value, json};

use crate::settings_struct;

use super::json_settings::{JsonSettings, SettingsError, SettingsLoc};
use super::params::lambda_json;

pub const TOOLBAR_SCHEMA_VERSION: i32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ToolbarLoc {
    Left,
    Right,
    TopMain,
    TopAux,
}

impl ToolbarLoc {
    pub const ALL: [ToolbarLoc; 4] = [ToolbarLoc::Left, ToolbarLoc::Right, ToolbarLoc::TopMain, ToolbarLoc::TopAux];

    pub fn name(self) -> &'static str {
        match self {
            ToolbarLoc::Left => "LEFT",
            ToolbarLoc::Right => "RIGHT",
            ToolbarLoc::TopMain => "TOP_MAIN",
            ToolbarLoc::TopAux => "TOP_AUX",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ToolbarLoc::Left => "Left",
            ToolbarLoc::Right => "Right",
            ToolbarLoc::TopMain => "Top main",
            ToolbarLoc::TopAux => "Top auxiliary",
        }
    }

    pub fn from_name(name: &str) -> Option<ToolbarLoc> {
        ToolbarLoc::ALL.into_iter().find(|loc| loc.name().eq_ignore_ascii_case(name))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ToolbarItem {
    Tool(String),
    Group { name: String, items: Vec<ToolbarItem> },
    Spacer(i32),
    Control(String),
    Separator,
}

impl ToolbarItem {
    pub fn to_json(&self) -> Value {
        match self {
            ToolbarItem::Separator => json!({ "type": "SEPARATOR" }),
            ToolbarItem::Spacer(size) => json!({ "type": "SPACER", "size": size }),
            ToolbarItem::Control(name) => json!({ "type": "CONTROL", "name": name }),
            ToolbarItem::Tool(name) => json!({ "type": "TOOL", "name": name }),
            ToolbarItem::Group { name, items } => json!({ "type": "TB_GROUP", "group_name": name, "group_items": items.iter().map(ToolbarItem::to_json).collect::<Vec<_>>() }),
        }
    }

    pub fn from_json(value: &Value) -> ToolbarItem {
        let kind = value.get("type").and_then(Value::as_str).unwrap_or("TOOL").to_ascii_uppercase();
        let text = |key: &str| value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        match kind.as_str() {
            "SEPARATOR" => ToolbarItem::Separator,
            "SPACER" => ToolbarItem::Spacer(value.get("size").and_then(Value::as_i64).unwrap_or(0) as i32),
            "CONTROL" => ToolbarItem::Control(text("name")),
            "TB_GROUP" => ToolbarItem::Group {
                name: text("group_name"),
                items: value.get("group_items").and_then(Value::as_array).map(|items| items.iter().map(ToolbarItem::from_json).collect()).unwrap_or_default(),
            },
            _ => ToolbarItem::Tool(text("name")),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolbarConfiguration {
    pub items: Vec<ToolbarItem>,
}

impl ToolbarConfiguration {
    pub fn append_action(&mut self, name: &str) -> &mut ToolbarConfiguration {
        self.items.push(ToolbarItem::Tool(name.to_owned()));
        self
    }

    pub fn append_separator(&mut self) -> &mut ToolbarConfiguration {
        self.items.push(ToolbarItem::Separator);
        self
    }

    pub fn append_spacer(&mut self, size: i32) -> &mut ToolbarConfiguration {
        self.items.push(ToolbarItem::Spacer(size));
        self
    }

    pub fn append_control(&mut self, name: &str) -> &mut ToolbarConfiguration {
        self.items.push(ToolbarItem::Control(name.to_owned()));
        self
    }

    pub fn append_group(&mut self, name: &str, items: Vec<ToolbarItem>) -> &mut ToolbarConfiguration {
        self.items.push(ToolbarItem::Group { name: name.to_owned(), items });
        self
    }

    pub fn to_json(&self) -> Value {
        Value::Array(self.items.iter().map(ToolbarItem::to_json).collect())
    }

    pub fn from_json(value: &Value) -> ToolbarConfiguration {
        ToolbarConfiguration { items: value.as_array().map(|items| items.iter().map(ToolbarItem::from_json).collect()).unwrap_or_default() }
    }
}

pub fn toolbar_config(stored: Option<ToolbarConfiguration>, allow_custom: bool, default: ToolbarConfiguration) -> ToolbarConfiguration {
    match stored {
        Some(stored) if allow_custom => stored,
        _ => default,
    }
}

settings_struct! {
    pub struct ToolbarParams {
        param toolbars: Value = lambda_json("toolbars", json!([])),
    }
}

pub struct ToolbarSettings {
    pub file: JsonSettings<ToolbarParams>,
}

impl ToolbarSettings {
    pub fn new(name: &str) -> ToolbarSettings {
        ToolbarSettings { file: JsonSettings::new(name, SettingsLoc::Toolbars, TOOLBAR_SCHEMA_VERSION) }
    }

    pub fn load(&mut self, directory: &Path) -> Result<(), SettingsError> {
        self.file.load_from_file(Some(directory))
    }

    pub fn save(&mut self, directory: &Path) -> bool {
        self.file.save_to_file(Some(directory), false)
    }

    pub fn stored_config(&self, loc: ToolbarLoc) -> Option<ToolbarConfiguration> {
        let entries = self.file.values.toolbars.as_array()?;
        entries.iter().filter(|entry| entry.is_object()).find_map(|entry| {
            let found = entry.get("name").and_then(Value::as_str).and_then(ToolbarLoc::from_name)?;
            (found == loc).then(|| ToolbarConfiguration::from_json(entry.get("contents").unwrap_or(&Value::Null)))
        })
    }

    pub fn remove_stored_config(&mut self, loc: ToolbarLoc) {
        let mut entries: Vec<Value> = self.file.values.toolbars.as_array().cloned().unwrap_or_default();
        entries.retain(|entry| entry.get("name").and_then(Value::as_str).and_then(ToolbarLoc::from_name) != Some(loc));
        self.file.values.toolbars = Value::Array(entries);
    }

    pub fn set_stored_config(&mut self, loc: ToolbarLoc, config: &ToolbarConfiguration) {
        let mut entries: Vec<Value> = self.file.values.toolbars.as_array().cloned().unwrap_or_default();
        entries.retain(|entry| entry.get("name").and_then(Value::as_str).and_then(ToolbarLoc::from_name) != Some(loc));
        entries.push(json!({ "name": loc.name(), "contents": config.to_json() }));
        entries.sort_by_key(|entry| entry.get("name").and_then(Value::as_str).and_then(ToolbarLoc::from_name));
        self.file.values.toolbars = Value::Array(entries);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_configuration_round_trips_through_the_json_of_kicad() {
        let mut config = ToolbarConfiguration::default();
        config.append_action("pcbnew.InteractiveRouter.SingleTrack").append_separator().append_spacer(12).append_control("control.layer");
        config.append_group("Draw", vec![ToolbarItem::Tool("pcbnew.InteractiveDrawing.line".to_owned()), ToolbarItem::Tool("pcbnew.InteractiveDrawing.circle".to_owned())]);
        let json = config.to_json();
        assert_eq!(json[0], json!({ "type": "TOOL", "name": "pcbnew.InteractiveRouter.SingleTrack" }));
        assert_eq!(json[1], json!({ "type": "SEPARATOR" }));
        assert_eq!(json[2], json!({ "type": "SPACER", "size": 12 }));
        assert_eq!(json[3], json!({ "type": "CONTROL", "name": "control.layer" }));
        assert_eq!(json[4]["group_name"], "Draw");
        assert_eq!(ToolbarConfiguration::from_json(&json), config);
        assert_eq!(ToolbarItem::from_json(&json!({ "type": "separator" })), ToolbarItem::Separator, "the type is read without regard to case");
        assert_eq!(ToolbarItem::from_json(&json!({ "name": "common.Control.save" })), ToolbarItem::Tool("common.Control.save".to_owned()), "an item without a type is a tool");
    }

    #[test]
    fn the_stored_toolbar_wins_only_when_custom_toolbars_are_allowed() {
        let mut settings = ToolbarSettings::new("test-toolbars");
        let mut default = ToolbarConfiguration::default();
        default.append_action("a");
        let mut custom = ToolbarConfiguration::default();
        custom.append_action("b").append_separator();
        settings.set_stored_config(ToolbarLoc::Right, &custom);
        assert_eq!(toolbar_config(settings.stored_config(ToolbarLoc::Right), true, default.clone()), custom);
        assert_eq!(toolbar_config(settings.stored_config(ToolbarLoc::Right), false, default.clone()), default);
        assert_eq!(toolbar_config(settings.stored_config(ToolbarLoc::Left), true, default.clone()), default, "a location without a stored toolbar keeps the default");
        settings.set_stored_config(ToolbarLoc::Right, &ToolbarConfiguration::default());
        assert_eq!(settings.stored_config(ToolbarLoc::Right), Some(ToolbarConfiguration::default()), "a second store replaces the first");
        settings.remove_stored_config(ToolbarLoc::Right);
        assert_eq!(settings.stored_config(ToolbarLoc::Right), None);
    }

    #[test]
    fn the_settings_file_holds_the_toolbars_array_and_reads_it_back() {
        let directory = std::env::temp_dir().join(format!("kelvin-toolbars-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let mut settings = ToolbarSettings::new("pcbnew-toolbars");
        let mut config = ToolbarConfiguration::default();
        config.append_action("common.Control.save").append_spacer(4);
        settings.set_stored_config(ToolbarLoc::TopMain, &config);
        assert!(settings.save(&directory));
        let text = std::fs::read_to_string(directory.join("pcbnew-toolbars.json")).unwrap();
        let written: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(written["toolbars"][0]["name"], "TOP_MAIN");
        assert_eq!(written["toolbars"][0]["contents"][1], json!({ "type": "SPACER", "size": 4 }));
        assert_eq!(written["meta"]["version"], TOOLBAR_SCHEMA_VERSION);
        let mut again = ToolbarSettings::new("pcbnew-toolbars");
        again.load(&directory).unwrap();
        assert_eq!(again.stored_config(ToolbarLoc::TopMain), Some(config));
        let _ = std::fs::remove_dir_all(&directory);
    }
}
