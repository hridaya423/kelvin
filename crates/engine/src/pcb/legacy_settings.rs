// Port of KiCad 10.0.8 pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp (the design rules and net classes that
// parseSetup and parseNETCLASS read from a board file of KiCad 5 and older: m_LegacyDesignSettingsLoaded and
// m_LegacyNetclassesLoaded).

use std::collections::HashMap;

use super::track::{DEFAULT_UVIA_DRILL, DEFAULT_VIA_DRILL};

/// The rule values of a legacy `(setup ...)`. KiCad writes them into the board's design settings and its default net
/// class; `design_settings_loaded` is `m_LegacyDesignSettingsLoaded`.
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
    /// `(defaults (edge_clearance ...))`: `m_LegacyCopperEdgeClearanceLoaded`.
    pub copper_edge_clearance: Option<i32>,
    pub default_net_class: LegacyNetClassValues,
    /// The `(net_class ...)` sections in file order; a non-empty list is `m_LegacyNetclassesLoaded`.
    pub net_classes: Vec<LegacyNetClass>,
    /// The via and micro via drill of the effective net class of each net of the board and of no net (key `""`), from
    /// the project's net settings (`set_project`): what `PCB_VIA::GetDrillValue` reads through `GetEffectiveNetClass`.
    pub project_via_drills: HashMap<String, (i32, i32)>,
}

impl LegacySettings {
    /// The drill that `PCB_VIA::GetDrillValue` takes from the net class of a net when the via has none of its own: the
    /// class that lists the net, then the default class, then KiCad's built-in default. A project's net settings (`project_via_drills`) come first;
    /// without them, a board without legacy net classes gets the built-in default.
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
    /// The `add_net` names, which become pattern assignments.
    pub nets: Vec<String>,
}
