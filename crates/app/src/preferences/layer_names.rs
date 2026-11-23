// Port of KiCad 10.0.8 pcbnew/dialogs/panel_fp_user_layer_names.cpp (the User Layer Names page of the footprint editor: LAYER_NAMES_GRID_TABLE with AppendRows, DeleteRows, onLayerChange and getNextAvailableLayer, loadFPSettings and TransferDataFromWindow for the map design_settings.default_footprint_layer_names).

use std::collections::BTreeMap;

use kelvin_engine::pcb::layer::{Lset, PcbLayerId};
use rune::TextEdit;
use serde_json::Value;

use super::pages::File;
use super::{Preferences, panel};
use crate::shell::State;

pub const PATH: &str = "design_settings.default_footprint_layer_names";

pub struct LayerNameForm {
    pub editing: Option<String>,
    pub layer: TextEdit,
    pub name: TextEdit,
    pub error: Option<String>,
}

fn user_layers() -> Vec<PcbLayerId> {
    Lset::user_defined_layers().ui_order()
}

fn layer_of(text: &str) -> Option<PcbLayerId> {
    let text = text.trim();
    let number = text.strip_prefix("User.").unwrap_or(text);
    let layer = PcbLayerId::name_to_layer(&format!("User.{}", number.trim().parse::<u32>().ok()?))?;
    user_layers().contains(&layer).then_some(layer)
}

fn next_available(used: &BTreeMap<String, String>) -> Option<PcbLayerId> {
    user_layers().into_iter().find(|layer| !used.contains_key(&layer.name()))
}

impl Preferences {
    pub fn layer_names(&self) -> BTreeMap<String, String> {
        let Some(Value::Object(map)) = self.json(File::FootprintEditor, PATH) else { return BTreeMap::new() };
        map.iter()
            .filter_map(|(key, name)| Some((key.clone(), name.as_str()?.to_owned())))
            .filter(|(key, _)| layer_of(key).is_some())
            .collect()
    }

    fn store_layer_names(&mut self, names: &BTreeMap<String, String>) {
        let map = names.iter().map(|(key, name)| (key.clone(), Value::from(name.clone()))).collect();
        self.put(File::FootprintEditor, PATH, Value::Object(map));
    }

    pub fn layer_name_list(&self) -> Vec<(String, String)> {
        self.layer_names().into_iter().collect()
    }
}

pub fn layer_of_form(s: &mut State) -> &mut TextEdit {
    &mut form(s).layer
}

pub fn name_of_form(s: &mut State) -> &mut TextEdit {
    &mut form(s).name
}

fn form(s: &mut State) -> &mut LayerNameForm {
    panel(s).layer_name_form.as_mut().expect("the layer name form is open")
}

fn accepted(form: &LayerNameForm, mut names: BTreeMap<String, String>) -> Result<(PcbLayerId, BTreeMap<String, String>), String> {
    let name = form.name.text.trim().to_owned();
    let mut layer = layer_of(&form.layer.text).ok_or("The layer is a number from 1 to 45: User.1 to User.45.")?;
    if name.is_empty() {
        return Err("Enter a name for the layer.".to_owned());
    }
    if let Some(editing) = &form.editing {
        names.remove(editing);
    }
    if names.contains_key(&layer.name()) {
        layer = next_available(&names).ok_or("Every user layer has a name.")?;
    }
    if names.values().any(|other| *other == name) {
        return Err(format!("Layer name {name} already in use."));
    }
    names.insert(layer.name(), name);
    Ok((layer, names))
}

impl State {
    pub fn layer_name_select(&mut self, index: usize) {
        panel(self).layer_name_selected = index;
    }

    pub fn layer_name_add(&mut self) {
        let preferences = panel(self);
        let free = next_available(&preferences.layer_names()).map(|layer| layer.name().trim_start_matches("User.").to_owned()).unwrap_or_default();
        preferences.layer_name_form = Some(LayerNameForm { editing: None, layer: TextEdit::new(free), name: TextEdit::new(""), error: None });
    }

    pub fn layer_name_edit(&mut self) {
        let preferences = panel(self);
        let list = preferences.layer_name_list();
        let Some((key, name)) = list.get(preferences.layer_name_selected) else { return };
        preferences.layer_name_form = Some(LayerNameForm {
            editing: Some(key.clone()),
            layer: TextEdit::new(key.trim_start_matches("User.")),
            name: TextEdit::new(name.clone()),
            error: None,
        });
    }

    pub fn layer_name_cancel(&mut self) {
        panel(self).layer_name_form = None;
    }

    pub fn layer_name_ok(&mut self) {
        let preferences = panel(self);
        let Some(mut form) = preferences.layer_name_form.take() else { return };
        match accepted(&form, preferences.layer_names()) {
            Ok((layer, names)) => {
                preferences.store_layer_names(&names);
                preferences.layer_name_selected = names.keys().position(|key| *key == layer.name()).unwrap_or(0);
            }
            Err(error) => {
                form.error = Some(error);
                preferences.layer_name_form = Some(form);
            }
        }
    }

    pub fn layer_name_remove(&mut self) {
        let preferences = panel(self);
        let list = preferences.layer_name_list();
        let row = preferences.layer_name_selected;
        let Some((key, _)) = list.get(row) else { return };
        let mut names = preferences.layer_names();
        names.remove(key);
        preferences.store_layer_names(&names);
        preferences.layer_name_selected = row.saturating_sub(1);
    }
}
