// Port of KiCad 10.0.8 pcbnew/drc/rule_editor/drc_re_numeric_constraint_types.h (GetOverlayBitmap and GetFieldPositions of the numeric constraints) and resources/bitmaps_png/png/constraint_*.png.

use kelvin_engine::pcb::drc::rule_editor::enums::ConstraintName;

use super::draft::Fields;

pub struct Slot {
    pub x_start: i32,
    pub x_end: i32,
    pub y_center: i32,
    pub prefix: &'static str,
}

pub struct Panel {
    pub image: &'static [u8],
    pub size: [u32; 2],
    pub text: &'static [Slot],
    pub checks: &'static [Slot],
    pub combo: Option<Slot>,
}

macro_rules! slot {
    ($x_start:expr, $x_end:expr, $y_center:expr, $prefix:expr) => {
        Slot { x_start: $x_start, x_end: $x_end, y_center: $y_center, prefix: $prefix }
    };
}

macro_rules! panel {
    ($name:literal, $size:expr, $text:expr, $checks:expr, $combo:expr) => {
        Some(Panel { image: include_bytes!(concat!("../../../assets/rule_editor/", $name, "_dark.png")), size: $size, text: $text, checks: $checks, combo: $combo })
    };
}

pub fn panel(fields: &Fields) -> Option<Panel> {
    match fields {
        Fields::AbsoluteLength { .. } => panel!("constraint_absolute_length_2", [418, 155], &[slot!(80, 135, 127, ""), slot!(185, 240, 127, "\u{b1}")], &[slot!(80, 300, 170, "")], None),
        Fields::MatchedLength { .. } => panel!(
            "constraint_matched_length_diff_pair_v2",
            [418, 168],
            &[slot!(80, 135, 142, ""), slot!(185, 240, 142, "\u{b1}"), slot!(17, 72, 15, "")],
            &[slot!(113, 313, 15, "")],
            None
        ),
        Fields::TextHeight { .. } => panel!("constraint_minimum_text_height_and_thickness", [240, 240], &[slot!(208, 263, 94, ""), slot!(109, 164, 209, "")], &[], None),
        Fields::RoutingWidth { .. } => panel!("constraint_routing_width", [220, 130], &[slot!(30, 85, 27, ""), slot!(135, 190, 27, "\u{b1}")], &[], None),
        Fields::DiffPair { .. } => panel!(
            "constraint_routing_diff_pair",
            [423, 274],
            &[slot!(0, 55, 147, ""), slot!(105, 160, 147, "\u{b1}"), slot!(185, 240, 123, ""), slot!(290, 345, 123, "\u{b1}"), slot!(85, 140, 20, "")],
            &[],
            None
        ),
        Fields::ViaStyle { .. } => panel!(
            "constraint_via_style",
            [380, 240],
            &[slot!(155, 210, 22, ""), slot!(265, 320, 22, "\u{2013}"), slot!(195, 250, 202, ""), slot!(305, 360, 202, "\u{2013}")],
            &[],
            Some(slot!(420, 525, 122, "Via type:"))
        ),
        Fields::ViasUnderSmd { .. } => panel!("constraint_vias_under_smd", [377, 232], &[], &[slot!(400, 615, 52, ""), slot!(400, 615, 92, ""), slot!(400, 615, 132, ""), slot!(400, 615, 172, "")], None),
        Fields::Orientation { .. } => panel!(
            "constraint_allowed_orientation",
            [392, 252],
            &[],
            &[slot!(400, 615, 52, ""), slot!(400, 615, 92, ""), slot!(400, 615, 132, ""), slot!(400, 615, 172, ""), slot!(400, 615, 212, "")],
            None
        ),
        Fields::PermittedLayers { .. } => panel!("constraint_permitted_layers", [377, 256], &[], &[slot!(150, 365, 52, ""), slot!(150, 365, 212, "")], None),
        Fields::Bool { .. } => panel!("constraint_vias_under_smd", [377, 232], &[], &[slot!(90, 205, 162, "")], None),
        Fields::Numeric { .. } | Fields::Custom { .. } => None,
    }
}

pub struct Overlay {
    pub image: &'static [u8],
    pub size: [u32; 2],
    pub x_start: i32,
    pub x_end: i32,
    pub y_center: i32,
}

macro_rules! overlay {
    ($name:literal, $size:expr, $x_start:expr, $x_end:expr, $y_center:expr) => {
        Some(Overlay {
            image: include_bytes!(concat!("../../../assets/rule_editor/", $name, "_dark.png")),
            size: $size,
            x_start: $x_start,
            x_end: $x_end,
            y_center: $y_center,
        })
    };
}

pub fn overlay(name: ConstraintName) -> Option<Overlay> {
    match name {
        ConstraintName::CopperToEdgeClearance => overlay!("constraint_copper_to_edge_clearance", [240, 240], 208, 263, 177),
        ConstraintName::CopperToHoleClearance => overlay!("constraint_copper_to_hole_clearance", [240, 240], 200, 255, 119),
        ConstraintName::CourtyardClearance => overlay!("constraint_courtyard_clearance", [280, 280], 260, 315, 129),
        ConstraintName::PhysicalClearance => overlay!("constraint_clearance", [381, 256], 160, 215, 214),
        ConstraintName::CreepageDistance => overlay!("constraint_creepage_distance", [261, 256], 120, 175, 131),
        ConstraintName::HoleSize => overlay!("constraint_hole_size", [256, 256], 72, 127, 34),
        ConstraintName::HoleToHoleDistance => overlay!("constraint_hole_to_hole_distance", [256, 256], 102, 157, 47),
        ConstraintName::MaximumViaCount => overlay!("constraint_maximum_via_count", [377, 256], 165, 220, 69),
        ConstraintName::MinimumAnnularWidth => overlay!("constraint_minimum_annular_width", [240, 240], 209, 264, 79),
        ConstraintName::MinimumClearance => overlay!("constraint_minimum_clearance", [240, 240], 205, 260, 119),
        ConstraintName::MinimumConnectionWidth => overlay!("constraint_minimum_connection_width", [240, 240], 230, 285, 116),
        ConstraintName::MinimumSoldermaskSliver => overlay!("constraint_minimum_soldermask_sliver", [330, 360], 195, 250, 302),
        ConstraintName::MinimumThermalReliefSpokeCount => overlay!("constraint_minimum_thermal_relief_spoke_count", [240, 240], 150, 205, 44),
        ConstraintName::MinimumDrillSize => overlay!("constraint_minimum_drill_size", [240, 240], 209, 264, 119),
        ConstraintName::MinimumViaDiameter => overlay!("constraint_minimum_via_diameter", [240, 240], 186, 241, 117),
        ConstraintName::SilkToSilkClearance => overlay!("constraint_silk_to_silk_clearance", [400, 300], 165, 220, 37),
        ConstraintName::SilkToSoldermaskClearance => overlay!("constraint_silk_to_soldermask_clearance", [245, 163], 235, 290, 72),
        ConstraintName::SoldermaskExpansion => overlay!("constraint_soldermask_expansion", [377, 232], 348, 403, 59),
        ConstraintName::SolderpasteExpansion => overlay!("constraint_solderpaste_expansion", [377, 232], 245, 300, 79),
        _ => None,
    }
}
