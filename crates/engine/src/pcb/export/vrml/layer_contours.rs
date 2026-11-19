// Port of KiCad 10.0.8 pcbnew/board.cpp (ConvertBrdLayerToPolygonalContours), pcbnew/footprint.cpp
// (TransformPadsToPolySet, TransformFPShapesToPolySet), pcbnew/pad.cpp (GetSolderMaskExpansion, GetSolderPasteMargin
// without custom rules) and pcbnew/pcb_track.cpp (PCB_TRACK::TransformShapeToPolygon).

use crate::geom::convert_basic_shapes_to_polygon::{transform_arc_to_polygon, transform_circle_to_polygon, transform_oval_to_polygon};
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::board_connected_item::ItemRef;
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::expr::item::ItemId;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::layer::*;
use crate::pcb::pad::Pad;
use crate::pcb::padstack::{is_back_layer, is_front_layer, PadShape};
use crate::pcb::text_polygons::text_to_poly_set;
use crate::pcb::track::BoardTrack;
use crate::pcb::track_geom::is_solder_mask_layer;
use crate::pcb::units::ki_round;

use super::super::ExportError;

fn unported(what: &str, board: &Board, layer: PcbLayerId) -> ExportError {
    ExportError { message: format!("{what} on layer {} is not ported to Kelvin's 3D export", board.layer_name(layer)) }
}

/// `PAD::GetSolderMaskExpansion` without rules from a `.kicad_dru` file.
pub fn pad_solder_mask_expansion(board: &Board, footprint: &Footprint, pad: &Pad, layer: PcbLayerId) -> i32 {
    if !pad.padstack.layer_set.and(Lset::all_cu()).any() {
        return 0;
    }
    let layer = if is_front_layer(layer) {
        F_MASK
    } else if is_back_layer(layer) {
        B_MASK
    } else {
        return 0;
    };
    let mut margin = pad.padstack.solder_mask_margin.or(footprint.solder_mask_margin).unwrap_or(board.design.solder_mask_expansion);
    let cu_layer = if layer == B_MASK { B_CU } else { F_CU };
    if margin < 0 {
        let size = pad.size(cu_layer);
        let minsize = -size.x.min(size.y) / 2;
        if margin < minsize {
            margin = minsize;
        }
    }
    margin
}

/// `PAD::GetSolderPasteMargin` without rules from a `.kicad_dru` file.
pub fn pad_solder_paste_margin(board: &Board, footprint: &Footprint, pad: &Pad, layer: PcbLayerId) -> V2 {
    if !pad.padstack.layer_set.and(Lset::all_cu()).any() {
        return V2::new(0, 0);
    }
    let layer = if is_front_layer(layer) {
        F_PASTE
    } else if is_back_layer(layer) {
        B_PASTE
    } else {
        return V2::new(0, 0);
    };
    let margin = pad.padstack.solder_paste_margin.or(footprint.solder_paste_margin).unwrap_or(board.design.solder_paste_margin);
    let mratio =
        pad.padstack.solder_paste_margin_ratio.or(footprint.solder_paste_margin_ratio).unwrap_or(board.design.solder_paste_margin_ratio);
    let cu_layer = if layer == B_PASTE { B_CU } else { F_CU };
    let pad_size = pad.size(cu_layer);
    let mut pad_margin = V2::new(
        margin + ki_round(f64::from(pad_size.x) * mratio),
        margin + ki_round(f64::from(pad_size.y) * mratio),
    );
    if pad.shape(layer) != PadShape::Custom {
        pad_margin.x = pad_margin.x.max(-pad_size.x / 2);
        pad_margin.y = pad_margin.y.max(-pad_size.y / 2);
    }
    pad_margin
}

/// `FOOTPRINT::TransformPadsToPolySet` for one board layer.
pub(crate) fn transform_pads_to_poly_set(
    board: &Board,
    connectivity: &ConnectivityData,
    fp_index: usize,
    buffer: &mut ShapePolySet,
    layer: PcbLayerId,
    max_error: i32,
    error_loc: ErrorLoc,
) {
    let footprint = &board.footprints[fp_index];
    for (pad_index, pad) in footprint.pads.iter().enumerate() {
        let item = ItemRef::Pad { footprint: fp_index as u32, pad: pad_index as u32 };
        if !connectivity.flash_layer(board, item, layer) {
            continue;
        }
        let mut clearance = V2::new(0, 0);
        match layer {
            F_MASK | B_MASK => {
                let expansion = pad_solder_mask_expansion(board, footprint, pad, layer);
                clearance = clearance + V2::new(expansion, expansion);
            }
            F_PASTE | B_PASTE => clearance = clearance + pad_solder_paste_margin(board, footprint, pad, layer),
            _ => {}
        }
        if (clearance.x < 0 || clearance.x != clearance.y) && pad.shape(layer) != PadShape::Custom {
            let dummy_size = pad.size(layer) + clearance + clearance;
            if dummy_size.x <= 0 || dummy_size.y <= 0 {
                continue;
            }
            let mut dummy = pad.clone();
            dummy.padstack.set_size(dummy_size, layer);
            dummy.transform_shape_to_polygon(buffer, layer, 0, max_error, error_loc, board.design.max_error);
        } else {
            pad.transform_shape_to_polygon(buffer, layer, clearance.x, max_error, error_loc, board.design.max_error);
        }
    }
}

/// `FOOTPRINT::TransformFPShapesToPolySet` with texts and shapes and without private items.
fn transform_fp_shapes_to_poly_set(
    board: &Board,
    footprint: &Footprint,
    buffer: &mut ShapePolySet,
    layer: PcbLayerId,
    error: i32,
    error_loc: ErrorLoc,
) -> Result<(), ExportError> {
    for item in &footprint.drawings {
        if footprint.private_layers.contains(item.layer()) || item.layer() != layer {
            continue;
        }
        match item {
            Drawing::Text(text) => text_to_poly_set(board, Some(footprint), text, text.knockout, buffer, 0, error, error_loc),
            Drawing::Shape(shape) if shape.base.is_hatched_fill() => return Err(unported("A hatched footprint shape", board, layer)),
            Drawing::Shape(shape) => shape.base.transform_shape_to_polygon(buffer, 0, error, error_loc, false),
            Drawing::TextBox(_) => return Err(unported("A footprint text box", board, layer)),
            Drawing::Barcode(barcode) => barcode.transform_shape_to_polygon(board, Some(footprint), buffer, layer, 0, error, error_loc),
            _ => {}
        }
    }
    for field in &footprint.fields {
        if field.text.layer == layer && field.text.base.visible {
            text_to_poly_set(board, Some(footprint), &field.text, field.text.knockout, buffer, 0, error, error_loc);
        }
    }
    Ok(())
}

/// `BOARD::ConvertBrdLayerToPolygonalContours`: the copper or graphic shapes of one layer, not merged.
pub fn convert_brd_layer_to_polygonal_contours(
    board: &Board,
    connectivity: &ConnectivityData,
    layer: PcbLayerId,
    outlines: &mut ShapePolySet,
) -> Result<(), ExportError> {
    let max_error = board.design.max_error;
    let error_loc = ErrorLoc::Inside;
    for track in &board.tracks {
        match track {
            BoardTrack::Via(via) if via.is_on_layer(layer, board) => {
                transform_circle_to_polygon(outlines, via.pos, via.width(layer) / 2, max_error, error_loc);
            }
            BoardTrack::Track(track) if track.is_on_layer(layer) => {
                let mut width = track.width;
                if is_solder_mask_layer(layer) {
                    width += 2 * track.solder_mask_expansion(board);
                }
                match track.mid {
                    Some(mid) => transform_arc_to_polygon(outlines, track.start, mid, track.end, width, max_error, error_loc),
                    None => transform_oval_to_polygon(outlines, track.start, track.end, width, max_error, error_loc, 0),
                }
            }
            _ => {}
        }
    }
    for (fp_index, footprint) in board.footprints.iter().enumerate() {
        transform_pads_to_poly_set(board, connectivity, fp_index, outlines, layer, max_error, error_loc);
        transform_fp_shapes_to_poly_set(board, footprint, outlines, layer, max_error, error_loc)?;
        for zone in &footprint.zones {
            if zone.layers.contains(layer) {
                outlines.append_set(&zone.fill_poly_set(layer));
            }
        }
    }
    for zone in &board.zones {
        if zone.layers.contains(layer) {
            outlines.append_set(&zone.fill_poly_set(layer));
        }
    }
    for (index, item) in board.drawings.iter().enumerate() {
        if !ItemId::Drawing(index as u32).is_on_layer(board, layer) {
            continue;
        }
        match item {
            Drawing::Shape(shape) => shape.base.transform_shape_to_polygon(outlines, 0, max_error, error_loc, false),
            Drawing::Text(text) => text_to_poly_set(board, None, text, text.knockout, outlines, 0, max_error, error_loc),
            Drawing::TextBox(_) => return Err(unported("A text box", board, layer)),
            Drawing::Table(_) => return Err(unported("A table", board, layer)),
            Drawing::Dimension(_) => return Err(unported("A dimension", board, layer)),
            Drawing::Barcode(barcode) => barcode.transform_shape_to_polygon(board, None, outlines, layer, 0, max_error, error_loc),
            Drawing::Target(_) | Drawing::ReferenceImage(_) => {}
        }
    }
    Ok(())
}
