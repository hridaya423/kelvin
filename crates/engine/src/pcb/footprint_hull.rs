// Port of KiCad 10.0.8 pcbnew/footprint.cpp (GetBoundingHull).

use crate::geom::convert_basic_shapes_to_polygon::transform_oval_to_polygon;
use crate::geom::convex_hull::build_convex_hull;
use crate::geom::shape::{ErrorLoc, ARC_LOW_DEF};
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;

use super::board::Board;
use super::dimension_geom::dimension_to_polygon;
use super::footprint::Footprint;
use super::item::Drawing;
use super::text_polygons::text_to_polygon;
use super::units::mm_to_iu;

/// `FOOTPRINT::GetBoundingHull`. Text boxes, targets, tables and barcodes add nothing: their polygons are
/// not ported.
pub fn bounding_hull(board: &Board, fp: &Footprint) -> ShapePolySet {
    let mut raw = ShapePolySet::new();
    for drawing in &fp.drawings {
        if fp.private_layers.contains(drawing.layer()) {
            continue;
        }
        match drawing {
            Drawing::Shape(shape) => shape.base.transform_shape_to_polygon(&mut raw, 0, ARC_LOW_DEF, ErrorLoc::Outside, false),
            Drawing::Text(text) => text_to_polygon(board, Some(fp), text, &mut raw, 0, ARC_LOW_DEF, ErrorLoc::Outside),
            Drawing::Dimension(dim) => dimension_to_polygon(board, Some(fp), dim, &mut raw, 0, ARC_LOW_DEF, ErrorLoc::Outside),
            _ => {}
        }
    }
    for pad in &fp.pads {
        for layer in pad.padstack.for_each_unique_layer() {
            pad.transform_shape_to_polygon(&mut raw, layer, 0, ARC_LOW_DEF, ErrorLoc::Outside, board.design.max_error);
        }
        let hole = pad.effective_hole_shape();
        transform_oval_to_polygon(&mut raw, hole.get_seg().a, hole.get_seg().b, hole.width(), ARC_LOW_DEF, ErrorLoc::Outside, 0);
    }
    for zone in &fp.zones {
        for layer in zone.layers.seq() {
            let fill = zone.fill_poly_set(layer);
            for index in 0..fill.outline_count() {
                raw.add_outline(fill.coutline(index));
            }
        }
    }
    if raw.outline_count() == 0 || raw.full_point_count() < 3 {
        let half = mm_to_iu(1.0);
        let index = raw.new_outline();
        let pos = fp.pos;
        for (x, y) in [(-half, -half), (half, -half), (half, half), (-half, half)] {
            raw.append(V2::new(pos.x + x, pos.y + y), index, -1);
        }
    }
    let points: Vec<V2> = (0..raw.outline_count()).flat_map(|i| raw.coutline(i).cpoints().to_vec()).collect();
    let mut hull = Vec::new();
    build_convex_hull(&mut hull, &points);
    let mut result = ShapePolySet::new();
    result.add_outline(&ShapeLineChain::from_points(&hull, true));
    result
}
