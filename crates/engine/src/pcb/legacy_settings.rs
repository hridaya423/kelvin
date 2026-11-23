// Port of KiCad 10.0.8 pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp (the design rules and net classes that
// parseSetup and parseNETCLASS read from a board file of KiCad 5 and older: m_LegacyDesignSettingsLoaded and
// m_LegacyNetclassesLoaded).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::layer::Lset;
use crate::settings::layer_ids::*;
use crate::settings::layer_settings_utils::VISIBILITY_LAYERS;
use super::netclass::NetClass;
use super::track::{DEFAULT_UVIA_DRILL, DEFAULT_VIA_DRILL};

pub const MIN_VISIBILITY_MASK: i32 = (1 << (LAYER_PAD_PLATEDHOLES - GAL_LAYER_ID_START))
    + (1 << (LAYER_VIA_HOLES - GAL_LAYER_ID_START))
    + (1 << (LAYER_SELECT_OVERLAY - GAL_LAYER_ID_START))
    + (1 << (LAYER_GP_OVERLAY - GAL_LAYER_ID_START))
    + (1 << (LAYER_RATSNEST - GAL_LAYER_ID_START));

pub fn legacy_visible_items(visible: i32) -> BTreeSet<i32> {
    let hidden_by_default = [LAYER_DRC_EXCLUSION, LAYER_BOARD_OUTLINE_AREA];
    VISIBILITY_LAYERS
        .iter()
        .map(|&(_, layer)| layer)
        .filter(|&layer| {
            let index = layer - GAL_LAYER_ID_START;
            if (0..32).contains(&index) { visible & (1 << index) != 0 } else { !hidden_by_default.contains(&layer) }
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LegacySettings {
    pub design_settings_loaded: bool,
    pub min_clearance: Option<i32>,
    pub track_min_width: Option<i32>,
    pub vias_min_annular_width: Option<i32>,
    pub vias_min_size: Option<i32>,
    pub min_through_drill: Option<i32>,
    pub hole_to_hole_min: Option<i32>,
    pub micro_vias_min_size: Option<i32>,
    pub micro_vias_min_drill: Option<i32>,
    pub copper_edge_clearance: Option<i32>,
    pub hole_clearance: Option<i32>,
    pub default_net_class: LegacyNetClassValues,
    pub net_classes: Vec<LegacyNetClass>,
    pub project_via_drills: HashMap<String, (i32, i32)>,
    pub loaded_net_settings: Option<LoadedNetSettings>,
    pub visible_layers: Option<Lset>,
    pub visible_items: Option<BTreeSet<i32>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedNetSettings {
    pub default_net_class: NetClass,
    pub net_classes: BTreeMap<String, NetClass>,
    pub pattern_assignments: Vec<(String, String)>,
}

impl LegacySettings {
    pub fn via_drill(&self, net_name: &str, micro: bool) -> i32 {
        if let Some(&(via, uvia)) = self.project_via_drills.get(net_name) {
            return if micro { uvia } else { via };
        }
        let pick = |values: &LegacyNetClassValues| if micro { values.uvia_drill } else { values.via_drill };
        let default_values = self
            .net_classes
            .iter()
            .rev()
            .find(|class| class.name == "Default")
            .map_or(&self.default_net_class, |class| &class.values);
        self.net_classes
            .iter()
            .find(|class| class.name != "Default" && class.nets.iter().any(|net| net == net_name))
            .and_then(|class| pick(&class.values))
            .or_else(|| pick(default_values))
            .unwrap_or(if micro { DEFAULT_UVIA_DRILL } else { DEFAULT_VIA_DRILL })
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LegacyNetClassValues {
    pub clearance: Option<i32>,
    pub track_width: Option<i32>,
    pub via_diameter: Option<i32>,
    pub via_drill: Option<i32>,
    pub uvia_diameter: Option<i32>,
    pub uvia_drill: Option<i32>,
    pub diff_pair_width: Option<i32>,
    pub diff_pair_gap: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LegacyNetClass {
    pub name: String,
    pub values: LegacyNetClassValues,
    pub nets: Vec<String>,
}
