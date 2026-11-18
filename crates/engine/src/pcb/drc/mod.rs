// Port of KiCad 10.0.8 pcbnew/drc/.

pub mod annular_width;
pub mod cache;
pub mod code;
pub mod connectivity;
pub mod copper_clearance;
pub mod courtyard_clearance;
pub mod describe;
pub mod disallow;
pub mod dp_suffix;
pub mod edge_clearance;
pub mod engine;
pub mod eval;
pub mod footprint_checks;
pub mod geometry;
pub mod hole_size;
pub mod hole_to_hole;
pub mod item_props;
pub mod job;
pub mod physical_clearance;
pub mod provider;
pub mod registry;
pub mod report;
pub mod rtree;
pub mod rule_editor;
pub mod run;
pub mod silk_clearance;
pub mod solder_mask;
pub mod text_dims;
pub mod text_mirroring;
pub mod track_angle;
pub mod track_segment_length;
pub mod track_width;
pub mod via_diameter;
pub mod zone_connections;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_clearance;
