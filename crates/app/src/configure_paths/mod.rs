// Port of KiCad 10.0.8 common/dialogs/dialog_configure_paths.cpp (the grid of environment variables of Preferences > Configure Paths: OK checks the names and the paths and stores the variables in kicad_common.json) with common/env_vars.cpp (the predefined variables).

pub mod scenes;
mod view;

use kelvin_engine::project::env_vars::{Environment, stock_data_dir, versioned_env_var_name};
use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::common_settings::{CommonSettings, new_common_settings};
use kelvin_engine::settings::json_settings::JsonSettings;
use rune::TextEdit;
use rune_kit::Kit;
use serde_json::{Map, Value};

pub use view::view;

use crate::dialogs::session_only;
use crate::preferences::loaded;
use crate::shell::State;
use crate::theme::kit;

pub const TITLE: &str = "Configure Paths";
const PROJECT_VAR_NAME: &str = "KIPRJMOD";

pub struct Variable {
    pub name: TextEdit,
    pub value: TextEdit,
    pub immutable: bool,
    pub external: bool,
    pub default: Option<String>,
    pub from_settings: Option<String>,
}

pub struct ConfigurePaths {
    pub common: JsonSettings<CommonSettings>,
    pub rows: Vec<Variable>,
    pub selected: Option<usize>,
    pub status: Option<String>,
    pub kit: Kit,
}

fn predefined() -> Vec<String> {
    let mut names: Vec<String> = ["SYMBOL_DIR", "3DMODEL_DIR", "FOOTPRINT_DIR", "TEMPLATE_DIR"].iter().map(|base| versioned_env_var_name(base)).collect();
    names.extend(["KICAD_USER_TEMPLATE_DIR".to_owned(), "KICAD_PTEMPLATES".to_owned(), versioned_env_var_name("3RD_PARTY")]);
    names
}

fn external_value(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn variable(name: &str, immutable: bool, defaults: &Environment, settings: Option<&Value>) -> Variable {
    let from_settings = settings.and_then(|vars| vars.get(name)).and_then(Value::as_str).map(str::to_owned);
    let default = defaults.get(name).map(str::to_owned);
    let external = external_value(name);
    let shown = external.clone().or_else(|| from_settings.clone()).or_else(|| default.clone()).unwrap_or_default();
    Variable { name: TextEdit::new(name), value: TextEdit::new(shown), immutable, external: external.is_some(), default, from_settings }
}

fn rows_of(common: &JsonSettings<CommonSettings>) -> Vec<Variable> {
    let mut defaults = Environment::new();
    if let Some(stock) = stock_data_dir() {
        defaults.set_stock_defaults(&stock);
    }
    let settings = common.doc.get_json("environment.vars");
    let known = predefined();
    let mut rows: Vec<Variable> = known.iter().map(|name| variable(name, true, &defaults, settings)).filter(|row| !row.value.text.is_empty()).collect();
    if let Some(Value::Object(vars)) = settings {
        rows.extend(vars.keys().filter(|name| !known.contains(name)).map(|name| variable(name, false, &defaults, settings)));
    }
    rows
}

fn panel(s: &mut State) -> &mut ConfigurePaths {
    s.configure_paths.as_mut().expect("Configure Paths is open")
}

pub fn edit_of(s: &mut State, row: usize, value: bool) -> &mut TextEdit {
    let variable = &mut panel(s).rows[row];
    if value { &mut variable.value } else { &mut variable.name }
}

fn valid_name(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

impl State {
    pub fn open_configure_paths(&mut self) {
        let common = loaded(new_common_settings);
        let mut rows = rows_of(&common);
        let environment = crate::library_tables::environment(self);
        for name in crate::library_tables::variables_in_use(self) {
            if name == PROJECT_VAR_NAME || rows.iter().any(|row| row.name.text == name) {
                continue;
            }
            let external = external_value(&name);
            let shown = external.clone().or_else(|| environment.get(&name).map(str::to_owned)).unwrap_or_default();
            rows.push(Variable { name: TextEdit::new(name), value: TextEdit::new(shown), immutable: false, external: external.is_some(), default: None, from_settings: None });
        }
        self.configure_paths = Some(Box::new(ConfigurePaths { common, rows, selected: None, status: None, kit: kit(&self.theme.c) }));
        self.ui.palette_open = false;
    }

    pub fn close_configure_paths(&mut self) {
        self.configure_paths = None;
    }

    pub fn configure_paths_select(&mut self, row: usize) {
        panel(self).selected = Some(row);
    }

    pub fn configure_paths_add(&mut self) {
        let paths = panel(self);
        paths.rows.push(Variable { name: TextEdit::new(""), value: TextEdit::new(""), immutable: false, external: false, default: None, from_settings: None });
        paths.selected = Some(paths.rows.len() - 1);
    }

    pub fn configure_paths_remove(&mut self) {
        let paths = panel(self);
        let Some(row) = paths.selected.filter(|row| *row < paths.rows.len()) else { return };
        if paths.rows[row].immutable {
            return;
        }
        paths.rows.remove(row);
        paths.selected = (!paths.rows.is_empty()).then(|| row.min(paths.rows.len() - 1));
    }

    pub fn configure_paths_ok(&mut self) {
        let paths = panel(self);
        let mut vars = Map::new();
        for (index, row) in paths.rows.iter().enumerate() {
            let (name, value) = (row.name.text.trim().to_owned(), row.value.text.trim().to_owned());
            if row.external {
                if let Some(old) = &row.from_settings {
                    vars.insert(name, Value::String(old.clone()));
                }
                continue;
            }
            if name.is_empty() && value.is_empty() {
                continue;
            }
            let message = if name.is_empty() {
                Some("Environment variable name cannot be empty.".to_owned())
            } else if value.is_empty() {
                Some("Environment variable path cannot be empty.".to_owned())
            } else if name == PROJECT_VAR_NAME {
                Some(format!("The name {PROJECT_VAR_NAME} is reserved, and cannot be used."))
            } else if !valid_name(&name) {
                Some("A name takes upper case letters, digits and underscores only.".to_owned())
            } else {
                None
            };
            if let Some(message) = message {
                paths.selected = Some(index);
                paths.status = Some(message);
                return;
            }
            if row.default.as_deref() != Some(value.as_str()) {
                vars.insert(name, Value::String(value));
            }
        }
        let mut paths = self.configure_paths.take().expect("Configure Paths is open");
        paths.common.doc.set("environment.vars", Value::Object(vars));
        paths.common.load();
        if !session_only()
            && let Some(dir) = user_settings_dir()
        {
            paths.common.save_to_file(Some(&dir), false);
        }
    }
}
