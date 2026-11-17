// Port of KiCad 10.0.8 pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp (the design rules and net classes that
// parseSetup and parseNETCLASS read from a board file of KiCad 5 and older: m_LegacyDesignSettingsLoaded and
// m_LegacyNetclassesLoaded).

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
