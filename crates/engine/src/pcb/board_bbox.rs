// Port of KiCad 10.0.8 pcbnew/board.cpp (ComputeBoundingBox( true )) and pcbnew/zone.cpp (GetBoundingBox). The full
// ComputeBoundingBox is in footprint_bbox.rs.

use crate::geom::box2::Box2I;

use super::board::Board;
use super::item::Drawing;
use super::layer::EDGE_CUTS;
use super::shape::EdaShape;
use super::zone::Zone;

/// `ZONE::GetBoundingBox`: the box of the outlines.
pub fn zone_bbox(zone: &Zone) -> Box2I {
    let mut bbox = Box2I::default();
    for chain in &zone.outline {
        for &p in &chain.points {
            bbox.merge_point(p);
        }
    }
    bbox
}

fn edge_shapes(drawings: &[Drawing]) -> impl Iterator<Item = &EdaShape> {
    drawings.iter().filter_map(|drawing| match drawing {
        Drawing::Shape(shape) if shape.layer == EDGE_CUTS => Some(&shape.base),
        _ => None,
    })
}

/// `BOARD::ComputeBoundingBox( true )`: the box of the board edges.
pub fn board_edges_bbox(board: &Board) -> Box2I {
    let max_error = board.design.max_error;
    let mut bbox = Box2I::default();
    for shape in edge_shapes(&board.drawings).chain(board.footprints.iter().flat_map(|fp| edge_shapes(&fp.drawings))) {
        bbox.merge(&shape.bounding_box(max_error));
    }
    bbox
}
