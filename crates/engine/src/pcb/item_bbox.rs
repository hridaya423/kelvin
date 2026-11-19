// Port of KiCad 10.0.8 the GetBoundingBox methods of pcbnew/footprint.cpp, pcbnew/pad.cpp, pcbnew/pcb_text.cpp,
// pcbnew/pcb_shape.h, pcbnew/pcb_table.cpp, pcbnew/pcb_target.cpp and pcbnew/pcb_point.cpp, with every layer and
// every footprint text element visible and the board not a footprint holder.

use crate::font::{Metrics, TextItem};
use crate::geom::box2::Box2I;
use crate::geom::vector2d::V2L;

use super::board::Board;
use super::connectivity::items::zone_bbox;
use super::footprint::Footprint;
use super::item::Drawing;
use super::item_polygons::geom_angle;
use super::layer::*;
use super::pad::Pad;
use super::point::Point;
use super::table::Table;
use super::target::Target;
use super::text::{FieldId, Text};
use super::text_polygons::{attributes, draw_rotation, knockout_text_margin};
use super::text_vars::shown_text;
use super::track::BoardTrack;
use super::trigo::ANGLE_0;

/// `EDA_TEXT::GetTextBox` of a board text or, with its footprint, a footprint text or field: the box before rotation.
pub fn text_box(board: &Board, footprint: Option<&Footprint>, text: &Text) -> Box2I {
    let base = &text.base;
    let angle = draw_rotation(base, footprint.is_some());
    let item = TextItem { shown_text: shown_text(board, footprint, text, 0), draw_pos: base.pos, attributes: attributes(base, angle) };
    let font_box = item.text_box(-1, &Metrics::DEFAULT);
    Box2I::new(font_box.pos, V2L::new(font_box.width, font_box.height))
}

/// `PCB_TEXT::GetBoundingBox`, for a board text or, with its footprint, a footprint text or field.
pub fn text_bbox(board: &Board, footprint: Option<&Footprint>, text: &Text) -> Box2I {
    let base = &text.base;
    let angle = draw_rotation(base, footprint.is_some());
    let mut rect = text_box(board, footprint, text);
    if text.knockout {
        rect.inflate_by(knockout_text_margin(base.size, base.effective_pen_width()));
    }
    if angle != ANGLE_0 {
        rect = rect.bounding_box_rotated(base.pos, geom_angle(angle));
    }
    rect
}

/// `PAD::GetBoundingBox`: the box of the effective shapes of every layer and of the hole.
pub fn pad_bbox(pad: &Pad, max_error: i32) -> Box2I {
    pad.build_effective_shapes(max_error).bbox
}

/// `PCB_POINT::GetBoundingBox`.
pub fn point_bbox(point: &Point) -> Box2I {
    Box2I::by_center(point.pos, V2L::new(i64::from(point.size), i64::from(point.size)))
}

/// `PCB_TABLE::GetBoundingBox`.
pub fn table_bbox(table: &Table, max_error: i32) -> Box2I {
    let mut bbox = Box2I::default();
    for cell in &table.cells {
        bbox.merge(&cell.textbox.shape.bounding_box(max_error));
    }
    bbox
}

/// `PCB_TARGET::GetBoundingBox`.
pub fn target_bbox(target: &Target) -> Box2I {
    Box2I::new(target.pos - crate::geom::V2::new(target.size / 2, target.size / 2), V2L::new(i64::from(target.size), i64::from(target.size)))
}

/// `GetBoundingBox` of a drawing on the board or in `footprint`. `None` for the kinds whose geometry is not ported:
/// a dimension's lines and arrows, a reference image's pixels.
pub fn drawing_bbox(board: &Board, footprint: Option<&Footprint>, drawing: &Drawing) -> Option<Box2I> {
    let max_error = board.design.max_error;
    Some(match drawing {
        Drawing::Shape(shape) => shape.base.bounding_box(max_error),
        Drawing::Text(text) => text_bbox(board, footprint, text),
        Drawing::TextBox(text_box) => text_box.shape.bounding_box(max_error),
        Drawing::Table(table) => table_bbox(table, max_error),
        Drawing::Target(target) => target_bbox(target),
        Drawing::Barcode(barcode) => barcode.bounding_box(board, footprint),
        Drawing::Dimension(_) | Drawing::ReferenceImage(_) => return None,
    })
}

/// `PCB_TRACK::GetBoundingBox`, `PCB_ARC::GetBoundingBox` and `PCB_VIA::GetBoundingBox`.
pub fn track_bbox(board: &Board, track: &BoardTrack) -> Box2I {
    match track {
        BoardTrack::Track(track) => track.bounding_box(board),
        BoardTrack::Via(via) => via.bounding_box(),
    }
}

/// `FOOTPRINT::GetBoundingBox( aIncludeText )`. `None` when a drawing that counts has no ported box.
pub fn footprint_bbox(board: &Board, footprint: &Footprint, include_text: bool) -> Option<Box2I> {
    let mut bbox = Box2I::by_center(footprint.pos, V2L::new(0, 0));
    bbox.inflate_by(crate::pcb::units::mm_to_iu(0.25));
    let side = footprint.side();
    let mut texts: Vec<(&Text, bool)> = Vec::new();
    for drawing in &footprint.drawings {
        let layer = drawing.layer();
        if layer.0 >= 0 && footprint.private_layers.contains(layer) {
            continue;
        }
        match drawing {
            Drawing::ReferenceImage(_) => continue,
            Drawing::Text(text) => {
                texts.push((text, false));
                continue;
            }
            Drawing::Dimension(_) if !include_text && side != UNDEFINED_LAYER => continue,
            _ if !include_text && side != UNDEFINED_LAYER && [CMTS_USER, DWGS_USER, ECO1_USER, ECO2_USER].contains(&layer) => continue,
            _ => {}
        }
        bbox.merge(&drawing_bbox(board, Some(footprint), drawing)?);
    }
    texts.extend(footprint.fields.iter().filter(|field| !matches!(field.id, FieldId::Reference | FieldId::Value)).map(|field| (&field.text, true)));
    for pad in &footprint.pads {
        bbox.merge(&pad_bbox(pad, board.design.max_error));
    }
    for zone in &footprint.zones {
        bbox.merge(&zone_bbox(zone));
    }
    for point in &footprint.points {
        bbox.merge(&point_bbox(point));
    }
    let no_draw_items = footprint.drawings.is_empty() && footprint.pads.is_empty() && footprint.zones.is_empty();
    if include_text || no_draw_items {
        for (text, is_field) in texts {
            if footprint.private_layers.contains(text.layer) || (is_field && !text.base.visible) {
                continue;
            }
            bbox.merge(&text_bbox(board, Some(footprint), text));
        }
        for id in [FieldId::Value, FieldId::Reference] {
            if let Some(field) = footprint.fields.iter().find(|field| field.id == id)
                && (field.text.base.visible || no_draw_items)
            {
                bbox.merge(&text_bbox(board, Some(footprint), &field.text));
            }
        }
    }
    Some(bbox)
}
