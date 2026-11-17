// Port of KiCad 10.0.8 pcbnew/board.cpp (ComputeBoundingBox) with pcbnew/pcb_text.cpp and pcbnew/zone.cpp
// (GetBoundingBox). Shapes, tracks and vias use their boxes in shape_geom.rs and track_geom.rs.

use crate::font::{Metrics, TextItem};
use crate::geom::box2::Box2I;
use crate::geom::vector2d::V2L;

use super::board::Board;
use super::item::Drawing;
use super::layer::*;
use super::shape::EdaShape;
use super::shape_geom::geom_angle;
use super::text::Text;
use super::text_polygons::{attributes, shown_text};
use super::track::BoardTrack;
use super::zone::Zone;

/// `PCB_TEXT::GetBoundingBox`.
fn text_bbox(board: &Board, text: &Text) -> Box2I {
    let base = &text.base;
    let item = TextItem { shown_text: shown_text(board, None, text, 0), draw_pos: base.pos, attributes: attributes(base, base.angle) };
    let font_box = item.text_box(-1, &Metrics::DEFAULT);
    let rect = Box2I::new(font_box.pos, V2L::new(font_box.width, font_box.height));
    if base.angle.degrees() == 0.0 {
        return rect;
    }
    rect.bounding_box_rotated(base.pos, geom_angle(base.angle))
}

/// `ZONE::GetBoundingBox`: the box of the outlines.
fn zone_bbox(zone: &Zone) -> Box2I {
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

/// `BOARD::ComputeBoundingBox( false, true )` with every layer visible. Footprints are not ported: they need the
/// pad, field and text boxes of `FOOTPRINT::GetBoundingBox`; the result is `None` when the board has one.
pub fn board_physical_bbox(board: &Board) -> Option<Box2I> {
    if !board.footprints.is_empty() || !board.points.is_empty() {
        return None;
    }
    let physical = Lset::all_cu().or(Lset::of(&[F_SILKS, B_SILKS, F_MASK, B_MASK, F_PASTE, B_PASTE, F_ADHES, B_ADHES]));
    let mut bbox = Box2I::default();
    for drawing in &board.drawings {
        match drawing {
            Drawing::Shape(shape) if shape.layer_set().and(physical).any() => {
                bbox.merge(&shape.base.bounding_box(board.design.max_error));
            }
            Drawing::Text(text) if physical.contains(text.layer) => bbox.merge(&text_bbox(board, text)),
            Drawing::Shape(_) | Drawing::Text(_) => &mut bbox,
            _ => return None,
        };
    }
    for track in &board.tracks {
        match track {
            BoardTrack::Track(track) => bbox.merge(&track.bounding_box(board)),
            BoardTrack::Via(via) => bbox.merge(&via.bounding_box()),
        };
    }
    for zone in &board.zones {
        if zone.layers.and(physical).any() {
            bbox.merge(&zone_bbox(zone));
        }
    }
    Some(bbox)
}
