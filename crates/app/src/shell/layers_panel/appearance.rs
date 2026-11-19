// Port of KiCad 10.0.8 pcbnew/widgets/appearance_controls.cpp (onObjectVisibilityChanged, onObjectOpacitySlider, the
// layer display options) and of the board keys that common/project/project_local_settings.cpp keeps for it.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use kelvin_engine::core::Engine;
use kelvin_engine::pcb::layer::{Lset, parse_hex_bits};
use kelvin_engine::project::local_settings::{LocalSettings, Opacity, visible_items_names, visible_user_layers};
use kelvin_engine::settings::layer_ids::*;
use kelvin_engine::settings::layer_settings_utils::VISIBILITY_LAYERS;
use kelvin_render::pcb::{HighContrastMode, Opacities};

use super::super::model::LayerRow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Layers,
    Objects,
}

/// The board's appearance as the panel sets it and the `.kicad_prl` keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub tab: Tab,
    pub options_open: bool,
    /// The user visibility layers that are hidden.
    pub hidden: HashSet<i32>,
    pub opacity: Opacity,
    pub high_contrast: HighContrastMode,
    pub flipped: bool,
}

impl Default for Appearance {
    fn default() -> Appearance {
        Appearance {
            tab: Tab::Layers,
            options_open: false,
            hidden: HashSet::from([LAYER_DRC_EXCLUSION]),
            opacity: Opacity::default(),
            high_contrast: HighContrastMode::Normal,
            flipped: false,
        }
    }
}

pub fn mode_from_index(index: i64) -> HighContrastMode {
    match index {
        1 => HighContrastMode::Dimmed,
        2 => HighContrastMode::Hidden,
        _ => HighContrastMode::Normal,
    }
}

pub fn mode_index(mode: HighContrastMode) -> i64 {
    match mode {
        HighContrastMode::Normal => 0,
        HighContrastMode::Dimmed => 1,
        HighContrastMode::Hidden => 2,
    }
}

/// The value of a 0 to 100 opacity slider as `onObjectOpacitySlider` stores it: a float.
pub fn slider_opacity(percent: u8) -> f64 {
    f64::from(f32::from(percent) / 100.0)
}

/// What `syncObjectSettings` shows on a slider: `opacity * 100`, truncated to an integer.
pub fn slider_percent(opacity: f64) -> u8 {
    (opacity * 100.0) as u8
}

impl Appearance {
    /// The settings of the open project, read through the `layers` query as an agent reads them.
    pub fn from_engine(engine: &Engine) -> Appearance {
        let layers = engine.query("layers", &serde_json::json!({})).expect("the layers query answers");
        let items: Vec<String> = layers["visible_items"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
        let visible = visible_user_layers(&items);
        Appearance {
            hidden: VISIBILITY_LAYERS.iter().map(|&(_, layer)| layer).filter(|layer| !visible.contains(layer)).collect(),
            opacity: serde_json::from_value(layers["opacity"].clone()).unwrap_or_default(),
            high_contrast: mode_from_index(layers["high_contrast_mode"].as_i64().unwrap_or(0)),
            ..Appearance::default()
        }
    }

    pub fn opacities(&self) -> Opacities {
        let o = &self.opacity;
        Opacities { track: o.tracks, via: o.vias, pad: o.pads, zone: o.zones, image: o.images, filled_shape: o.shapes }
    }

    pub fn visible(&self, layer: i32) -> bool {
        !self.hidden.contains(&layer)
    }

    /// `onObjectVisibilityChanged`: Footprint Text drags References and Values along, and showing either of those shows
    /// Footprint Text again.
    pub fn set_visible(&mut self, layer: i32, visible: bool) {
        let mut set = |l: i32| {
            if visible {
                self.hidden.remove(&l);
            } else {
                self.hidden.insert(l);
            }
        };
        set(layer);
        match layer {
            LAYER_FP_TEXT => {
                set(LAYER_FP_REFERENCES);
                set(LAYER_FP_VALUES);
            }
            LAYER_FP_REFERENCES | LAYER_FP_VALUES if visible => set(LAYER_FP_TEXT),
            _ => {}
        }
    }

    pub fn opacity_mut(&mut self, layer: i32) -> Option<&mut f64> {
        opacity_field(&mut self.opacity, layer)
    }

    pub fn opacity(&self, layer: i32) -> Option<f64> {
        opacity_field(&mut self.opacity.clone(), layer).copied()
    }
}

/// The field of `PCB_DISPLAY_OPTIONS` that an object row's slider sets.
fn opacity_field(o: &mut Opacity, layer: i32) -> Option<&mut f64> {
    match layer {
        LAYER_TRACKS => Some(&mut o.tracks),
        LAYER_VIAS => Some(&mut o.vias),
        LAYER_PADS => Some(&mut o.pads),
        LAYER_ZONES => Some(&mut o.zones),
        LAYER_DRAW_BITMAPS => Some(&mut o.images),
        LAYER_FILLED_SHAPES => Some(&mut o.shapes),
        _ => None,
    }
}

/// Writes the board keys of the `.kicad_prl` that the panel sets, as `PCB_EDIT_FRAME::SaveProjectLocalSettings` does
/// on a save: the visible layers and objects, the active layer, the opacities and the inactive-layer mode. Returns the
/// file when its content changed.
pub fn save_local(engine: &mut Engine, appearance: &Appearance, layers: &[LayerRow], active: i32) -> Result<Option<PathBuf>, String> {
    let Some(project) = engine.project.as_mut() else { return Ok(None) };
    let existed = project.local_settings.is_some();
    let file_name = format!("{}.kicad_prl", project.name);
    let local = project.local_settings.get_or_insert_with(|| LocalSettings::new_default(&file_name));
    let board = local.board();
    let mut bits = parse_hex_bits(&board.visible_layers, PCB_LAYER_ID_COUNT as u32).unwrap_or(u128::MAX);
    for row in layers {
        let bit = 1u128 << row.id.0;
        if row.visible { bits |= bit } else { bits &= !bit }
    }
    let visible: BTreeSet<i32> = VISIBILITY_LAYERS.iter().map(|&(_, layer)| layer).filter(|&layer| appearance.visible(layer)).collect();
    let mut saved = board.clone();
    saved.visible_layers = Lset(bits).fmt_hex();
    saved.visible_items = visible_items_names(&visible);
    saved.active_layer = i64::from(active);
    saved.opacity = appearance.opacity;
    saved.high_contrast_mode = mode_index(appearance.high_contrast);
    if existed && saved == board {
        return Ok(None);
    }
    local.set_board(&saved);
    let path = project.path.with_extension("kicad_prl");
    std::fs::write(&path, local.write()).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Some(path))
}
