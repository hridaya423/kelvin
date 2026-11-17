// Port of KiCad 10.0.8 pcbnew/drc/.

pub mod annular_width;
pub mod cache;
pub mod code;
pub mod connection_width;
pub mod connectivity;
pub mod creepage;
mod creepage_graph;
mod creepage_shapes;
pub mod describe;
pub mod diff_pair_coupling;
pub mod disallow;
pub mod dp_suffix;
pub mod engine;
pub mod eval;
pub mod footprint_checks;
pub mod geometry;
pub mod hole_size;
pub mod item_props;
pub mod job;
pub mod library_parity;
pub mod matched_length;
pub mod misc;
mod misc_outline;
pub mod provider;
pub mod registry;
pub mod report;
pub mod rtree;
pub mod rule_editor;
pub mod run;
pub mod schematic_parity;
pub mod sliver_checker;
pub mod text_dims;
pub mod text_mirroring;
pub mod track_angle;
pub mod track_segment_length;
pub mod track_width;
pub mod via_diameter;

#[cfg(test)]
mod tests;
