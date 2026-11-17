pub mod arc_chord_params;
pub mod box2;
pub mod box2_minmax;
pub mod circle;
pub mod clipper;
pub mod convert_basic_shapes_to_polygon;
pub mod corner_strategy;
pub mod direction45;
pub mod eda_angle;
pub mod geometry_utils;
pub mod half_line;
pub mod line;
pub mod mmh3_hash;
pub mod point_types;
pub mod roundrect;
pub mod rtree;
pub mod seg;
pub mod shape;
pub mod shape_arc;
pub mod shape_circle;
pub mod shape_collisions;
pub mod shape_compound;
pub mod shape_line_chain;
pub mod shape_line_chain_base;
pub mod shape_nearest_points;
pub mod shape_poly_set;
pub mod shape_rect;
pub mod shape_segment;
pub mod shape_simple;
pub mod shape_utils;
pub mod stl_sort;
pub mod trigo;
pub mod util;
pub mod vector2d;

pub use vector2d::{V2, V2D, V2L};

#[cfg(test)]
mod tests;
