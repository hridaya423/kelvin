// Port of KiCad 10.0.8 pcbnew/footprint.cpp (FOOTPRINT::GetBoundingBox) with the GetBoundingBox of pcbnew/pcb_text.cpp,
// pcbnew/pcb_dimension.cpp, pcbnew/pcb_point.cpp, pcbnew/pcb_table.cpp and pcbnew/pcb_target.cpp, BOARD::ComputeBoundingBox, and
// BOARD::IsLayerVisible and BOARD::IsElementVisible.

use crate::font::{Metrics, TextItem};
use crate::geom::box2::Box2I;
use crate::geom::util::ki_round;
use crate::geom::vector2d::V2L;
use crate::geom::V2;
use crate::project::local_settings::LocalSettings;
use crate::sch::bounding_box::png_size;
use crate::sch::items::{base64_decode, png_ppi};
use crate::settings::layer_ids::{LAYER_FP_REFERENCES, LAYER_FP_TEXT, LAYER_FP_VALUES};
use crate::settings::layer_settings_utils::render_layer_from_visibility_string;

use super::board::Board;
use super::board_bbox::zone_bbox;
use super::dimension::Dimension;
use super::footprint::Footprint;
use super::image::ReferenceImage;
use super::item::Drawing;
use super::item_polygons::geom_angle;
use super::layer::*;
use super::plot::dimension_shapes::{dimension_shapes, DimShape};
use super::text::{FieldId, Text};
use super::table::Table;
use super::target::Target;
use super::text_polygons::{attributes, draw_rotation, shown_text};
use super::track::BoardTrack;
use super::units::mm_to_iu;

/// The layer and item visibility of the project's local settings, which `BOARD::IsLayerVisible` and
/// `BOARD::IsElementVisible` read.
#[derive(Debug, Clone)]
pub struct BoardVisibility {
    pub visible_layers: Lset,
    pub fp_values: bool,
    pub fp_references: bool,
    pub fp_text: bool,
}

impl Default for BoardVisibility {
    fn default() -> BoardVisibility {
        BoardVisibility { visible_layers: Lset(u128::MAX >> (128 - PCB_LAYER_ID_COUNT)), fp_values: true, fp_references: true, fp_text: true }
    }
}

impl BoardVisibility {
    /// `board.visible_layers` and `board.visible_items` of a `.kicad_prl`, read as `PROJECT_LOCAL_SETTINGS` does.
    pub fn from_local_settings(settings: &LocalSettings) -> BoardVisibility {
        let mut visibility = BoardVisibility::default();
        if let Some(bits) = settings.get("board.visible_layers").and_then(|v| v.as_str()).and_then(|hex| parse_hex_bits(hex, PCB_LAYER_ID_COUNT as u32)) {
            visibility.visible_layers = Lset(bits);
        }
        let Some(entries) = settings.get("board.visible_items").and_then(|v| v.as_array()).filter(|a| !a.is_empty()) else {
            return visibility;
        };
        let mut visible = Vec::new();
        let mut none = false;
        for entry in entries.iter().filter_map(|e| e.as_str()) {
            if let Some(layer) = render_layer_from_visibility_string(entry) {
                visible.push(layer);
            } else if entry == "none" {
                none = true;
            }
        }
        if !visible.is_empty() || none {
            visibility.fp_values = visible.contains(&LAYER_FP_VALUES);
            visibility.fp_references = visible.contains(&LAYER_FP_REFERENCES);
            visibility.fp_text = visible.contains(&LAYER_FP_TEXT);
        }
        visibility
    }

    fn is_layer_visible(&self, board: &Board, layer: PcbLayerId) -> bool {
        board.enabled_layers.contains(layer) && self.visible_layers.contains(layer)
    }
}

/// `PCB_TEXT::GetBoundingBox`.
pub fn pcb_text_bbox(board: &Board, footprint: Option<&Footprint>, text: &Text) -> Box2I {
    let base = &text.base;
    let angle = draw_rotation(base, footprint.is_some());
    let item = TextItem { shown_text: shown_text(board, footprint, text, 0), draw_pos: base.pos, attributes: attributes(base, base.angle) };
    let font_box = item.text_box(-1, &Metrics::DEFAULT);
    let mut rect = Box2I::new(font_box.pos, V2L::new(font_box.width, font_box.height));
    if text.knockout {
        let pen_width = base.effective_pen_width();
        rect.inflate_by((pen_width as f64 / 2.0).round().max((base.size.y as f64 / 9.0).round()) as i32);
    }
    if angle.degrees() != 0.0 {
        rect = rect.bounding_box_rotated(base.pos, geom_angle(angle));
    }
    rect
}

/// `PCB_DIMENSION_BASE::GetBoundingBox`.
fn dimension_bbox(board: &Board, footprint: Option<&Footprint>, dim: &Dimension) -> Box2I {
    let base = &dim.text.base;
    let item = TextItem { shown_text: shown_text(board, footprint, &dim.text, 0), draw_pos: base.pos, attributes: attributes(base, base.angle) };
    let font_box = item.text_box(-1, &Metrics::DEFAULT);
    let text_box = Box2I::new(font_box.pos, V2L::new(font_box.width, font_box.height));
    let (mut xmin, mut xmax, mut ymin, mut ymax) = (text_box.x(), text_box.right(), text_box.y(), text_box.bottom());
    for shape in dimension_shapes(board, footprint, dim) {
        let mut shape_box = match shape {
            DimShape::Segment(a, b) => Box2I::by_corners(a, b),
            DimShape::Circle(center, radius) => Box2I::by_corners(center - V2::new(radius, radius), center + V2::new(radius, radius)),
        };
        shape_box.inflate_by(dim.line_thickness / 2);
        xmin = xmin.min(shape_box.origin().x);
        xmax = xmax.max(shape_box.end().x);
        ymin = ymin.min(shape_box.origin().y);
        ymax = ymax.max(shape_box.end().y);
    }
    let mut bbox = text_box;
    bbox.set_x(xmin);
    bbox.set_y(ymin);
    bbox.set_width(xmax as i64 - xmin as i64 + 1);
    bbox.set_height(ymax as i64 - ymin as i64 + 1);
    bbox
}

/// `FOOTPRINT::GetBoundingBox( aIncludeText )` on a board that is not a footprint holder.
pub fn footprint_bbox(board: &Board, visibility: &BoardVisibility, footprint: &Footprint, include_text: bool) -> Box2I {
    let max_error = board.design.max_error;
    let mut texts: Vec<&Text> = Vec::new();
    let mut bbox = Box2I::new(footprint.pos, V2L::new(0, 0));
    bbox.inflate_by(mm_to_iu(0.25));
    let footprint_side = footprint.side();
    for item in &footprint.drawings {
        if footprint.private_layers.contains(item.layer()) {
            continue;
        }
        if let Drawing::ReferenceImage(_) = item {
            continue;
        }
        if let Drawing::Text(text) = item {
            texts.push(text);
            continue;
        }
        if !include_text && footprint_side != UNDEFINED_LAYER {
            if let Drawing::Dimension(_) = item {
                continue;
            }
            if [CMTS_USER, DWGS_USER, ECO1_USER, ECO2_USER].contains(&item.layer()) {
                continue;
            }
        }
        let item_box = match item {
            Drawing::Shape(shape) => shape.base.bounding_box(max_error),
            Drawing::Dimension(dim) => dimension_bbox(board, Some(footprint), dim),
            Drawing::TextBox(textbox) => textbox.shape.bounding_box(max_error),
            Drawing::Table(table) => table_bbox(table, max_error),
            Drawing::Barcode(barcode) => barcode.bounding_box(board, Some(footprint)),
            Drawing::Target(target) => target_bbox(target),
            Drawing::Text(_) | Drawing::ReferenceImage(_) => unreachable!("footprint texts and images are skipped above"),
        };
        bbox.merge(&item_box);
    }
    let fields: Vec<&Text> = footprint.fields.iter().filter(|f| f.id != FieldId::Reference && f.id != FieldId::Value).map(|f| &f.text).collect();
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
    if include_text || no_draw_items {
        for text in texts.iter() {
            if !footprint.private_layers.contains(text.layer) {
                bbox.merge(&pcb_text_bbox(board, Some(footprint), text));
            }
        }
        for text in fields {
            if !footprint.private_layers.contains(text.layer) && text.base.visible {
                bbox.merge(&pcb_text_bbox(board, Some(footprint), text));
            }
        }
        let field = |id| footprint.fields.iter().find(|f| f.id == id).map(|f| &f.text);
        if let Some(value) = field(FieldId::Value) {
            let layer_visible = visibility.is_layer_visible(board, value.layer) && visibility.fp_values && visibility.fp_text;
            if (value.base.visible && layer_visible) || no_draw_items {
                bbox.merge(&pcb_text_bbox(board, Some(footprint), value));
            }
        }
        if let Some(reference) = field(FieldId::Reference) {
            let layer_visible = visibility.is_layer_visible(board, reference.layer) && visibility.fp_references && visibility.fp_text;
            if (reference.base.visible && layer_visible) || no_draw_items {
                bbox.merge(&pcb_text_bbox(board, Some(footprint), reference));
            }
        }
    }
    bbox
}

/// `PCB_TABLE::GetBoundingBox`: the boxes of its cells.
fn table_bbox(table: &Table, max_error: i32) -> Box2I {
    let mut bbox = Box2I::default();
    for cell in &table.cells {
        bbox.merge(&cell.textbox.shape.bounding_box(max_error));
    }
    bbox
}

/// `PCB_TARGET::GetBoundingBox`.
fn target_bbox(target: &Target) -> Box2I {
    Box2I::new(V2::new(target.pos.x - target.size / 2, target.pos.y - target.size / 2), V2L::new(target.size as i64, target.size as i64))
}

/// `PCB_REFERENCE_IMAGE::GetBoundingBox`: `BITMAP_BASE::GetSize` with the pixel size of `updatePixelSizeInIU`, centred
/// on the position. An image that is not a PNG has no size.
fn reference_image_bbox(image: &ReferenceImage) -> Box2I {
    let data = base64_decode(&image.data).unwrap_or_default();
    let pixels = png_size(&data).unwrap_or(V2::ZERO);
    let scaling = 25_400_000.0 / png_ppi(&data) as f64 * image.scale;
    let size = V2L::new(ki_round(pixels.x as f64 * scaling) as i64, ki_round(pixels.y as f64 * scaling) as i64);
    Box2I::by_center(image.pos, size)
}

/// `BOARD::ComputeBoundingBox` on a board that is not a footprint holder.
pub fn compute_bounding_box(board: &Board, visibility: &BoardVisibility, board_edges_only: bool, physical_layers_only: bool) -> Box2I {
    let max_error = board.design.max_error;
    let mut bbox = Box2I::default();
    let mut visible = visibility.visible_layers;
    if physical_layers_only {
        visible = visible.and(Lset::all_cu().or(Lset::of(&[F_SILKS, B_SILKS, F_MASK, B_MASK, F_PASTE, B_PASTE, F_ADHES, B_ADHES])));
    }
    if board_edges_only {
        visible.set(EDGE_CUTS);
    }
    for item in &board.drawings {
        if board_edges_only && (item.layer() != EDGE_CUTS || !matches!(item, Drawing::Shape(_))) {
            continue;
        }
        if !item.layer_set().and(visible).any() {
            continue;
        }
        let item_box = match item {
            Drawing::Shape(shape) => shape.base.bounding_box(max_error),
            Drawing::Text(text) => pcb_text_bbox(board, None, text),
            Drawing::Dimension(dim) => dimension_bbox(board, None, dim),
            Drawing::Target(target) => target_bbox(target),
            Drawing::TextBox(textbox) => textbox.shape.bounding_box(max_error),
            Drawing::Table(table) => table_bbox(table, max_error),
            Drawing::Barcode(barcode) => barcode.bounding_box(board, None),
            Drawing::ReferenceImage(image) => reference_image_bbox(image),
        };
        bbox.merge(&item_box);
    }
    for footprint in &board.footprints {
        if board_edges_only {
            for item in &footprint.drawings {
                if let Drawing::Shape(shape) = item {
                    if shape.layer == EDGE_CUTS {
                        bbox.merge(&shape.base.bounding_box(max_error));
                    }
                }
            }
        } else if visible.contains(footprint.layer) {
            bbox.merge(&footprint_bbox(board, visibility, footprint, true));
        }
    }
    if !board_edges_only {
        for track in &board.tracks {
            let layers = match track {
                BoardTrack::Via(via) => via.board_layer_set(board),
                BoardTrack::Track(track) => track.layer_set(),
            };
            if layers.and(visible).any() {
                bbox.merge(&match track {
                    BoardTrack::Via(via) => via.bounding_box(),
                    BoardTrack::Track(track) => track.bounding_box(board),
                });
            }
        }
        for zone in &board.zones {
            if zone.layers.and(visible).any() {
                bbox.merge(&zone_bbox(zone));
            }
        }
        for point in &board.points {
            bbox.merge(&Box2I::by_center(point.pos, V2L::new(point.size as i64, point.size as i64)));
        }
    }
    bbox
}
