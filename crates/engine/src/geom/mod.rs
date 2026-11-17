pub mod arc_chord_params;
pub mod box2;
pub mod box2_minmax;
pub mod circle;
pub mod convert_basic_shapes_to_polygon;
pub mod eda_angle;
pub mod geometry_utils;
pub mod mmh3_hash;
pub mod seg;
pub mod shape;
pub mod shape_arc;
pub mod shape_circle;
pub mod shape_line_chain;
pub mod shape_line_chain_base;
pub mod shape_poly_set;
pub mod stl_sort;
pub mod trigo;
pub mod util;
pub mod vector2d;

pub use vector2d::{V2, V2D, V2L};

#[cfg(test)]
mod tests;
