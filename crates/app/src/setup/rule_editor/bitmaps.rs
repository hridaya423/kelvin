// Port of KiCad 10.0.8 pcbnew/drc/rule_editor/drc_re_numeric_constraint_types.h (GetOverlayBitmap and GetFieldPositions of the numeric constraints) and resources/bitmaps_png/png/constraint_*.png.

use kelvin_engine::pcb::drc::rule_editor::enums::ConstraintName;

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
