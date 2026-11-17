// Port of KiCad 10.0.8 pcbnew/board.cpp (ComputeBoundingBox) with pcbnew/footprint.cpp, pcbnew/pcb_text.cpp and
// pcbnew/zone.cpp (GetBoundingBox). Shapes, pads, tracks and vias use their boxes in shape_geom.rs, pad_geom.rs and
// track_geom.rs.

use crate::font::{Metrics, TextItem};
use crate::geom::box2::Box2I;
use crate::geom::vector2d::V2L;

use super::board::Board;
use super::dimension_geom::dimension_bbox;
use super::footprint::Footprint;
use super::item::Drawing;
use super::layer::*;
use super::shape::EdaShape;
use super::shape_geom::geom_angle;
use super::text::{FieldId, Text};
use super::text_polygons::{attributes, draw_rotation, knockout_text_margin, shown_text};
use super::track::BoardTrack;
use super::units::mm_to_iu;
use super::zone::Zone;

/// `PCB_TEXT::GetBoundingBox`.
pub(crate) fn text_bbox(board: &Board, footprint: Option<&Footprint>, text: &Text) -> Box2I {
    let base = &text.base;
    let angle = draw_rotation(base, footprint.is_some());
    let item = TextItem { shown_text: shown_text(board, footprint, text, 0), draw_pos: base.pos, attributes: attributes(base, base.angle) };
    let font_box = item.text_box(-1, &Metrics::DEFAULT);
    let mut rect = Box2I::new(font_box.pos, V2L::new(font_box.width, font_box.height));
    if text.knockout {
        rect.inflate_by(knockout_text_margin(base.size, base.effective_pen_width()));
    }
    if angle.degrees() == 0.0 {
        return rect;
    }
    rect.bounding_box_rotated(base.pos, geom_angle(angle))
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

/// `FOOTPRINT::GetBoundingBox( true )` on a board that shows every layer and element. `None` for a footprint with an
/// item whose box is not ported: targets, text boxes, tables and barcodes.
pub(crate) fn footprint_bbox(board: &Board, footprint: &Footprint) -> Option<Box2I> {
    let max_error = board.design.max_error;
    let mut bbox = Box2I::new(footprint.pos, V2L::new(0, 0));
    bbox.inflate_by(mm_to_iu(0.25));
    let mut texts = Vec::new();
    for drawing in &footprint.drawings {
        match drawing {
            _ if footprint.private_layers.contains(drawing.layer()) => {}
            Drawing::ReferenceImage(_) => {}
            Drawing::Text(text) => texts.push((text, false)),
            Drawing::Shape(shape) => {
                bbox.merge(&shape.base.bounding_box(max_error));
            }
            Drawing::Dimension(dim) => {
                bbox.merge(&dimension_bbox(board, Some(footprint), dim));
            }
            _ => return None,
        }
    }
    for field in &footprint.fields {
        if field.id != FieldId::Reference && field.id != FieldId::Value {
            texts.push((&field.text, true));
        }
    }
    for pad in &footprint.pads {
        bbox.merge(&pad.build_effective_shapes(max_error).bbox);
    }
    for zone in &footprint.zones {
        bbox.merge(&zone_bbox(zone));
    }
    for point in &footprint.points {
        bbox.merge(&Box2I::by_center(point.pos, V2L::new(point.size as i64, point.size as i64)));
    }
    let no_draw_items = footprint.drawings.is_empty() && footprint.pads.is_empty() && footprint.zones.is_empty();
    for (text, is_field) in texts {
        if footprint.private_layers.contains(text.layer) || (is_field && !text.base.visible) {
            continue;
        }
        bbox.merge(&text_bbox(board, Some(footprint), text));
    }
    for id in [FieldId::Value, FieldId::Reference] {
        if let Some(field) = footprint.fields.iter().find(|f| f.id == id) {
            if (field.text.base.visible && board.enabled_layers.contains(field.text.layer)) || no_draw_items {
                bbox.merge(&text_bbox(board, Some(footprint), &field.text));
            }
        }
    }
    Some(bbox)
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

/// `BOARD::ComputeBoundingBox( false, true )` with every layer visible. `None` when the board has an item whose box
/// is not ported: board dimensions, targets, text boxes, tables, barcodes, images and points.
pub fn board_physical_bbox(board: &Board) -> Option<Box2I> {
    if !board.points.is_empty() {
        return None;
    }
    let physical = Lset::all_cu().or(Lset::of(&[F_SILKS, B_SILKS, F_MASK, B_MASK, F_PASTE, B_PASTE, F_ADHES, B_ADHES]));
    let mut bbox = Box2I::default();
    for drawing in &board.drawings {
        let item_bbox = match drawing {
            Drawing::Shape(shape) if shape.layer_set().and(physical).any() => shape.base.bounding_box(board.design.max_error),
            Drawing::Text(text) if physical.contains(text.layer) => text_bbox(board, None, text),
            Drawing::Shape(_) | Drawing::Text(_) => continue,
            _ => return None,
        };
        bbox.merge(&item_bbox);
    }
    for footprint in &board.footprints {
        if physical.contains(footprint.layer) {
            bbox.merge(&footprint_bbox(board, footprint)?);
        }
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
