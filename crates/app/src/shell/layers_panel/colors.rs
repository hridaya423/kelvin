// Port of KiCad 10.0.8 common/dialogs/panel_color_settings.cpp (New Theme), pcbnew/dialogs/panel_pcbnew_color_settings.cpp
// (m_validLayers), common/widgets/color_swatch.cpp (GetNewSwatchColor) and pcbnew/widgets/appearance_controls.cpp
// (OnColorSwatchChanged, onReadOnlySwatch).

use std::collections::HashMap;
use std::sync::Arc;

use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::*;
use kelvin_engine::settings::settings_manager::SettingsManager;
use rune::{Align, El, Side};

use super::super::inspector::color::{self, Host, Picker};
use super::super::{State, View};
use super::appearance::Tab;
use crate::theme::LayerPalette;

pub type Theme = Arc<HashMap<i32, Color4d>>;

/// The file stem and name of the theme that the panel creates, as KiCad names the theme it migrates.
const USER: &str = "user";

fn manager() -> Option<SettingsManager> {
    user_settings_dir().map(SettingsManager::new)
}

/// The user's theme, when its file exists.
pub fn load_user_theme() -> Option<Theme> {
    let mut manager = manager()?;
    if !manager.color_settings_path().join(format!("{USER}.json")).exists() {
        return None;
    }
    Some(Arc::new(manager.get_color_settings(USER).values.colors.clone()))
}

/// `PANEL_PCBNEW_COLOR_SETTINGS::m_validLayers`: the board layers, the view layers less those the panel leaves out,
/// and the view layers past the bitmask.
fn valid_layers() -> impl Iterator<Item = i32> {
    let excluded = [
        LAYER_VIAS,
        LAYER_VIA_THROUGH,
        LAYER_VIA_BLIND,
        LAYER_VIA_BURIED,
        LAYER_VIA_MICROVIA,
        LAYER_FOOTPRINTS_FR,
        LAYER_FOOTPRINTS_BK,
        LAYER_FP_VALUES,
        LAYER_FP_REFERENCES,
        LAYER_TRACKS,
        LAYER_FP_TEXT,
        GAL_LAYER_ID_START + 6,
        GAL_LAYER_ID_START + 7,
        GAL_LAYER_ID_START + 9,
        GAL_LAYER_ID_START + 10,
        GAL_LAYER_ID_START + 14,
        GAL_LAYER_ID_START + 20,
        LAYER_PAD_PLATEDHOLES,
        LAYER_PAD_HOLEWALLS,
        LAYER_GP_OVERLAY,
        LAYER_DRAW_BITMAPS,
        LAYER_MARKER_SHADOWS,
    ];
    let past_bitmask = [
        LAYER_LOCKED_ITEM_SHADOW,
        LAYER_CONFLICTS_SHADOW,
        LAYER_BOARD_OUTLINE_AREA,
        LAYER_PAGE_LIMITS,
        LAYER_DRC_WARNING,
        LAYER_DRC_EXCLUSION,
        NETNAMES_LAYER_ID_START,
        LAYER_PAD_NETNAMES,
    ];
    (0..PCB_LAYER_ID_COUNT).chain((GAL_LAYER_ID_START..GAL_LAYER_ID_BITMASK_END).filter(move |id| !excluded.contains(id))).chain(past_bitmask)
}

/// `PANEL_COLOR_SETTINGS::OnThemeChanged`, `New Theme...`: a theme with the current colours of the board's layers.
fn create_user_theme(current: &HashMap<i32, Color4d>) -> Option<Theme> {
    let mut manager = manager()?;
    let directory = manager.color_settings_path();
    let settings = manager.add_new_color_settings(USER);
    settings.values.set_name("User");
    settings.values.read_only = false;
    for layer in valid_layers() {
        if let Some(color) = current.get(&layer) {
            settings.values.set_color(layer, color.clone());
        }
    }
    std::fs::create_dir_all(&directory).ok()?;
    settings.save_to_file(Some(&directory), false);
    Some(Arc::new(settings.values.colors.clone()))
}

/// `APPEARANCE_CONTROLS::OnColorSwatchChanged`: the theme takes the colour and writes its board section.
fn store_color(layer: i32, color: Color4d) -> Option<Theme> {
    let mut manager = manager()?;
    manager.get_color_settings(USER).values.set_color(layer, color);
    manager.save_color_settings(USER, "board").ok()?;
    Some(Arc::new(manager.get_color_settings(USER).values.colors.clone()))
}

fn default_color(layer: i32) -> Color4d {
    manager().map_or(Color4d::UNSPECIFIED, |mut manager| manager.get_color_settings(USER).values.get_default_color(layer))
}

pub fn swatch_key(layer: i32) -> String {
    format!("swatch{layer}")
}

/// `DIALOG_COLOR_PICKER` beside the panel, level with the row whose swatch opened it.
pub fn overlay(s: &State) -> Option<El> {
    let picker = s.ui.layer_picker.as_ref()?;
    let Host::Layer(layer) = picker.host else { return None };
    if !s.ui.panels || !s.ui.layers_open || s.ui.view != View::Board {
        return None;
    }
    let row = match s.appearance.tab {
        Tab::Layers => format!("layer{layer}"),
        Tab::Objects => format!("object{layer}"),
    };
    Some(color::view(picker, &s.theme.c).anchored_fit(row, Side::Right, Align::Start, 12.0).modal(true, |s: &mut State| s.ui.layer_picker = None))
}

impl State {
    /// The colour theme that the board draws with: the user's theme when it is chosen.
    pub fn board_theme(&self) -> Option<Theme> {
        (self.ui.layer_colors == LayerPalette::User).then(|| self.ui.user_theme.clone()).flatten()
    }

    /// The palettes that the layer colours cycle through: the built-in ones and the user's theme when it exists.
    pub fn layer_palettes(&self) -> Vec<LayerPalette> {
        LayerPalette::ALL.into_iter().chain(self.ui.user_theme.is_some().then_some(LayerPalette::User)).collect()
    }

    /// `COLOR_SWATCH::GetNewSwatchColor` on a layer's swatch: the picker for the user's theme, `onReadOnlySwatch` for a
    /// built-in one.
    pub fn press_swatch(&mut self, layer: i32) {
        let Some(theme) = self.board_theme() else {
            self.toast("Read-only colour theme", "The current colour theme is read-only. Create a new theme in Layer Display Options to enable colour editing.", false);
            return;
        };
        let current = theme.get(&layer).cloned().unwrap_or(Color4d::UNSPECIFIED);
        self.ui.layer_picker = Some(Picker::new(current, default_color(layer), Host::Layer(layer)));
    }

    /// The picker's OK: the swatch takes the colour and sends its change, as `GetNewSwatchColor` does.
    pub fn apply_layer_color(&mut self) {
        let Some(picker) = self.ui.layer_picker.take() else { return };
        let Host::Layer(layer) = picker.host else { return };
        match store_color(layer, picker.color()) {
            Some(theme) => {
                self.ui.user_theme = Some(theme);
                self.show_layers();
            }
            None => self.toast("Layer colours", "The colour theme could not be written.", false),
        }
    }

    /// `New Theme...` from the colours on screen; the board then draws with it.
    pub fn new_color_theme(&mut self) {
        let current = match self.board_theme() {
            Some(theme) => (*theme).clone(),
            None => self.ui.layer_colors.board().theme(),
        };
        match create_user_theme(&current) {
            Some(theme) => {
                self.ui.user_theme = Some(theme);
                self.ui.layer_colors = LayerPalette::User;
                self.show_layers();
                self.toast("Layer colours", "User. Double click a layer's swatch to change its colour.", false);
            }
            None => self.toast("Layer colours", "The colour theme could not be written.", false),
        }
    }
}
