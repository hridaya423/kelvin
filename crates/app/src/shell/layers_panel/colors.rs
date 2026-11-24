// Port of KiCad 10.0.8 common/dialogs/panel_color_settings.cpp (New Theme), pcbnew/dialogs/panel_pcbnew_color_settings.cpp
// (m_validLayers), eeschema/dialogs/panel_eeschema_color_settings.cpp (g_excludedLayers, m_validLayers), common/widgets/color_swatch.cpp (GetNewSwatchColor) and pcbnew/widgets/appearance_controls.cpp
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
use crate::theme::schematic::sheet_colors;

pub type Theme = Arc<HashMap<i32, Color4d>>;

const USER: &str = "user";
pub const USER_FOOTPRINTS: &str = "user_footprints";

fn manager() -> Option<SettingsManager> {
    user_settings_dir().map(SettingsManager::new)
}

pub fn load_user_theme() -> Option<Theme> {
    load_theme(USER)
}

pub fn load_footprint_theme() -> Option<Theme> {
    load_theme(USER_FOOTPRINTS)
}

fn load_theme(name: &str) -> Option<Theme> {
    let mut manager = manager()?;
    if !manager.color_settings_path().join(format!("{name}.json")).exists() {
        return None;
    }
    Some(Arc::new(manager.get_color_settings(name).values.colors.clone()))
}

fn create_footprint_theme(current: &HashMap<i32, Color4d>) -> Option<Theme> {
    let mut manager = manager()?;
    let directory = manager.color_settings_path();
    let settings = manager.add_new_color_settings(USER_FOOTPRINTS);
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

fn store_footprint_color(layer: i32, color: Color4d) -> Option<Theme> {
    let mut manager = manager()?;
    manager.get_color_settings(USER_FOOTPRINTS).values.set_color(layer, color);
    manager.save_color_settings(USER_FOOTPRINTS, "board").ok()?;
    Some(Arc::new(manager.get_color_settings(USER_FOOTPRINTS).values.colors.clone()))
}

fn user_theme_file_is_read() -> bool {
    !rune::is_headless() && !cfg!(test)
}

pub fn load_override_item_colors() -> bool {
    user_theme_file_is_read() && manager().is_some_and(|mut manager| read_override_item_colors(&mut manager))
}

pub(crate) fn read_override_item_colors(manager: &mut SettingsManager) -> bool {
    manager.color_settings_path().join(format!("{USER}.json")).exists() && manager.get_color_settings(USER).values.override_sch_item_colors
}

fn store_override_item_colors(on: bool) {
    if user_theme_file_is_read()
        && let Some(mut manager) = manager()
    {
        write_override_item_colors(&mut manager, on);
    }
}

pub(crate) fn write_override_item_colors(manager: &mut SettingsManager, on: bool) {
    if manager.color_settings_path().join(format!("{USER}.json")).exists() {
        manager.get_color_settings(USER).values.override_sch_item_colors = on;
        let _ = manager.save_color_settings(USER, "schematic");
    }
}

pub(crate) fn valid_layers() -> impl Iterator<Item = i32> {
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

pub(crate) fn valid_schematic_layers() -> impl Iterator<Item = i32> {
    let excluded = [LAYER_NOTES_BACKGROUND, LAYER_DANGLING, LAYER_NET_COLOR_HIGHLIGHT, LAYER_GROUP];
    (SCH_LAYER_ID_START..SCH_LAYER_ID_END).filter(move |layer| !excluded.contains(layer))
}

pub(crate) fn valid_gerber_layers() -> impl Iterator<Item = i32> {
    (GERBVIEW_LAYER_ID_START..GERBVIEW_LAYER_ID_START + GERBER_DRAWLAYERS_COUNT).chain(LAYER_DCODES..GERBVIEW_LAYER_ID_END)
}

fn namespace_of(layer: i32) -> &'static str {
    if (SCH_LAYER_ID_START..SCH_LAYER_ID_END).contains(&layer) {
        "schematic"
    } else if (GERBVIEW_LAYER_ID_START..GERBVIEW_LAYER_ID_END).contains(&layer) {
        "gerbview"
    } else {
        "board"
    }
}

fn create_user_theme(current: &HashMap<i32, Color4d>) -> Option<Theme> {
    let mut manager = manager()?;
    let directory = manager.color_settings_path();
    let settings = manager.add_new_color_settings(USER);
    settings.values.set_name("User");
    settings.values.read_only = false;
    for layer in valid_layers().chain(valid_schematic_layers()).chain(valid_gerber_layers()) {
        if let Some(color) = current.get(&layer) {
            settings.values.set_color(layer, color.clone());
        }
    }
    std::fs::create_dir_all(&directory).ok()?;
    settings.save_to_file(Some(&directory), false);
    Some(Arc::new(settings.values.colors.clone()))
}

pub fn restore_user_theme(before: Option<&Theme>) {
    let Some(mut manager) = manager() else { return };
    restore_user_theme_in(&mut manager, before);
}

pub(crate) fn restore_user_theme_in(manager: &mut SettingsManager, before: Option<&Theme>) {
    match before {
        Some(theme) => {
            manager.get_color_settings(USER).values.colors = (**theme).clone();
            let _ = manager.save_color_settings(USER, "board");
            let _ = manager.save_color_settings(USER, "schematic");
            let _ = manager.save_color_settings(USER, "gerbview");
        }
        None => {
            let _ = std::fs::remove_file(manager.color_settings_path().join(format!("{USER}.json")));
        }
    }
}

fn store_color(layer: i32, color: Color4d) -> Option<Theme> {
    let mut manager = manager()?;
    manager.get_color_settings(USER).values.set_color(layer, color);
    manager.save_color_settings(USER, namespace_of(layer)).ok()?;
    Some(Arc::new(manager.get_color_settings(USER).values.colors.clone()))
}

fn default_color(layer: i32) -> Color4d {
    manager().map_or(Color4d::UNSPECIFIED, |mut manager| manager.get_color_settings(USER).values.get_default_color(layer))
}

pub fn swatch_key(layer: i32) -> String {
    format!("swatch{layer}")
}

pub fn overlay(s: &State) -> Option<El> {
    let picker = s.ui.layer_picker.as_ref()?;
    if s.preferences.is_some() || !s.ui.panels || !s.ui.layers_open || s.ui.view != View::Board {
        return None;
    }
    let row = match picker.host {
        Host::Layer(layer) => match s.appearance.tab {
            Tab::Layers => format!("layer{layer}"),
            Tab::Objects | Tab::Nets => format!("object{layer}"),
        },
        Host::Net(code) => format!("net-row-{code}"),
        Host::Class(at) => format!("netclass-row-{}", super::nets::class_names(s).get(at)?),
        _ => return None,
    };
    Some(color::view(picker, &s.theme.c).anchored_fit(row, Side::Right, Align::Start, 12.0).modal(true, |s: &mut State| s.ui.layer_picker = None))
}

impl State {
    pub fn board_theme(&self) -> Option<Theme> {
        (self.ui.layer_colors == LayerPalette::User).then(|| self.ui.user_theme.clone()).flatten()
    }

    pub fn layer_palettes(&self) -> Vec<LayerPalette> {
        LayerPalette::ALL.into_iter().chain(self.ui.user_theme.is_some().then_some(LayerPalette::User)).collect()
    }

    pub fn press_swatch(&mut self, layer: i32) {
        let Some(theme) = self.board_theme() else {
            self.toast("Read-only colour theme", "The current colour theme is read-only. Create a new theme in Layer Display Options to enable colour editing.", false);
            return;
        };
        let current = theme.get(&layer).cloned().unwrap_or(Color4d::UNSPECIFIED);
        self.ui.layer_picker = Some(Box::new(Picker::new(current, default_color(layer), Host::Layer(layer))));
    }

    pub fn apply_layer_color(&mut self) {
        let Some(picker) = self.ui.layer_picker.take() else { return };
        let Host::Layer(layer) = picker.host else { return };
        match store_color(layer, picker.color()) {
            Some(theme) => {
                self.ui.user_theme = Some(theme);
                self.show_layers();
                self.rebuild_sheet();
                self.sync_gerber_theme();
                self.refresh_preference_colors();
            }
            None => self.toast("Layer colours", "The colour theme could not be written.", false),
        }
    }

    pub fn override_item_colors(&self) -> bool {
        self.sheets.as_ref().is_some_and(|sheets| sheets.override_item_colors)
    }

    pub fn toggle_override_item_colors(&mut self) {
        let Some(sheets) = self.sheets.as_mut() else { return };
        sheets.override_item_colors = !sheets.override_item_colors;
        let on = sheets.override_item_colors;
        store_override_item_colors(on);
        self.rebuild_sheet();
        if self.preferences.is_some() {
            self.refresh_preference_colors();
        }
        self.toast("Override individual item colors", if on { "On. The colours of the theme replace the colours of single items." } else { "Off. Items keep their own colours." }, false);
    }

    pub fn new_footprint_theme(&mut self) {
        let current = match self.footprint_theme_chosen() {
            Some(theme) => (*theme).clone(),
            None => self.footprint_palette().board().theme(),
        };
        match create_footprint_theme(&current) {
            Some(theme) => {
                self.ui.footprint_theme = Some(theme);
                self.choose_footprint_theme();
            }
            None => self.toast("Layer colours", "The colour theme could not be written.", false),
        }
    }

    pub fn press_footprint_swatch(&mut self, layer: i32) {
        let Some(theme) = self.footprint_theme_chosen() else {
            self.toast("Read-only colour theme", "The colour theme of the footprint editor is read-only. Create a new theme to enable colour editing.", false);
            return;
        };
        let current = theme.get(&layer).cloned().unwrap_or(Color4d::UNSPECIFIED);
        self.ui.layer_picker = Some(Box::new(Picker::new(current, default_color(layer), Host::FootprintLayer(layer))));
    }

    pub fn apply_footprint_color(&mut self) {
        let Some(picker) = self.ui.layer_picker.take() else { return };
        let Host::FootprintLayer(layer) = picker.host else { return };
        match store_footprint_color(layer, picker.color()) {
            Some(theme) => {
                self.ui.footprint_theme = Some(theme);
                self.refresh_preference_colors();
                self.redraw_footprint();
            }
            None => self.toast("Layer colours", "The colour theme could not be written.", false),
        }
    }

    pub fn open_theme_folder(&mut self) {
        let Some(folder) = theme_folder(user_settings_dir()) else {
            self.toast("Open Theme Folder", "The folder of the colour themes is not known.", false);
            return;
        };
        if !rune::is_headless() && !cfg!(test) {
            crate::project_manager::files::open_in_system(folder.as_os_str());
        }
    }

    pub fn new_color_theme(&mut self) {
        let mut current = match self.board_theme() {
            Some(theme) => (*theme).clone(),
            None => self.ui.layer_colors.board().theme(),
        };
        current.extend(sheet_colors(self.ui.layer_colors, &self.theme.c, self.ui.user_theme.as_deref()));
        current.extend(self.gerbview.theme.clone());
        match create_user_theme(&current) {
            Some(theme) => {
                self.ui.user_theme = Some(theme);
                self.ui.layer_colors = LayerPalette::User;
                self.show_layers();
                self.rebuild_sheet();
                self.sync_gerber_theme();
                self.refresh_preference_colors();
                self.toast("Layer colours", "User. Double click a layer's swatch to change its colour.", false);
            }
            None => self.toast("Layer colours", "The colour theme could not be written.", false),
        }
    }
}

pub fn theme_folder(settings: Option<std::path::PathBuf>) -> Option<std::path::PathBuf> {
    settings.map(|dir| dir.join("colors"))
}
