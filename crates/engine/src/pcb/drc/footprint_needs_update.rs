// Port of KiCad 10.0.8 pcbnew/drc/drc_test_provider_library_parity.cpp (FOOTPRINT::FootprintNeedsUpdate with the
// comparisons that it calls, for COMPARE_FLAGS::DRC and no reporter) and pcbnew/pcb_shape.cpp (NormalizeForCompare).
// Without a reporter each TEST macro returns at the first difference, so the result is whether any difference exists.

use crate::geom::V2;

use super::super::board::Board;
use super::super::footprint::{FP_SMD, FP_THROUGH_HOLE, Footprint, StackupMode, cmp_drawings, cmp_pads};
use super::super::footprint_flip::flip_footprint;
use super::super::footprint_rotate::set_footprint_orientation;
use super::super::item::Drawing;
use super::super::layer::{B_CU, F_CU, IN1_CU, Lset};
use super::super::pad::Pad;
use super::super::padstack::{PadShape, Primitive};
use super::super::shape::{EdaShape, ShapeType, poly_set_total_vertices};
use super::super::shape_geom::geom_chain;
use super::super::sort::ordered_set_by_less;
use super::super::units::mm_to_iu;
use super::super::zone::{Zone, cmp_footprint_zones};
use crate::core::pcb_item::move_footprint;

const EPSILON: i32 = 10;
const EPSILON_D: f64 = 0.000010;

fn differs_pt(a: V2, b: V2) -> bool {
    (a.x as i64 - b.x as i64).abs() > EPSILON as i64 || (a.y as i64 - b.y as i64).abs() > EPSILON as i64
}

fn differs_d(a: f64, b: f64) -> bool {
    (a - b).abs() > EPSILON_D
}

fn board_normalized(layers: Lset, board: &Board) -> Lset {
    layers.and(board.enabled_layers)
}

fn layers_match(item: Lset, lib: Lset, allow_expansion: bool) -> bool {
    if !allow_expansion {
        return item == lib;
    }
    let non_cu = Lset(u128::MAX).without(Lset::all_cu());
    let item_non_cu = item.and(non_cu);
    let lib_non_cu = lib.and(non_cu);
    if item_non_cu != lib_non_cu {
        return false;
    }
    let external = Lset::of(&[F_CU, B_CU]);
    if item.and(external) != lib.and(external) {
        return false;
    }
    let item_inner = item.and(Lset::all_cu()).without(external);
    let lib_inner = lib.and(Lset::all_cu()).without(external);
    lib_inner.without(item_inner).count() == 0
}

fn box_of(shape: &EdaShape) -> (V2, V2) {
    (V2::new(shape.start.x.min(shape.end.x), shape.start.y.min(shape.end.y)), V2::new(shape.start.x.max(shape.end.x), shape.start.y.max(shape.end.y)))
}

fn normalize_for_compare(shape: &mut EdaShape) {
    if shape.shape == ShapeType::Segment {
        let (start, end) = (shape.start, shape.end);
        if start.x > end.x || (start.x == end.x && start.y < end.y) {
            shape.start = end;
            shape.end = start;
        }
    } else {
        shape.normalize();
    }
}

fn polygons_differ(a: &EdaShape, b: &EdaShape) -> bool {
    if poly_set_total_vertices(&a.poly) != poly_set_total_vertices(&b.poly) {
        return true;
    }
    for (index, a_polygon) in a.poly.iter().enumerate() {
        let (Some(a_outline), Some(b_outline)) = (a_polygon.first(), b.poly.get(index).and_then(|polygon| polygon.first())) else { return true };
        if !geom_chain(a_outline).compare_geometry(&geom_chain(b_outline), true, EPSILON) {
            return true;
        }
    }
    false
}

fn geometry_differs(a: &EdaShape, b: &EdaShape) -> bool {
    if a.shape != b.shape {
        return true;
    }
    match a.shape {
        ShapeType::Rectangle => {
            let ((a_origin, a_end), (b_origin, b_end)) = (box_of(a), box_of(b));
            differs_pt(a_origin, b_origin) || differs_pt(a_end, b_end)
        }
        ShapeType::Segment | ShapeType::Circle => differs_pt(a.start, b.start) || differs_pt(a.end, b.end),
        ShapeType::Arc => {
            if differs_pt(a.start, b.start) || differs_pt(a.end, b.end) {
                return true;
            }
            let (a_mid, b_mid) = (a.arc_mid(), b.arc_mid());
            let (dx, dy) = ((a_mid.x - b_mid.x) as f64, (a_mid.y - b_mid.y) as f64);
            dx.hypot(dy) > mm_to_iu(0.0005) as f64
        }
        ShapeType::Bezier => differs_pt(a.start, b.start) || differs_pt(a.end, b.end) || differs_pt(a.bezier_c1, b.bezier_c1) || differs_pt(a.bezier_c2, b.bezier_c2),
        ShapeType::Poly => polygons_differ(a, b),
    }
}

fn primitive_needs_update(a: &Primitive, b: &Primitive) -> bool {
    let (a, b) = (&a.shape.base, &b.shape.base);
    geometry_differs(a, b) || a.stroke != b.stroke || a.fill != b.fill
}

fn shape_needs_update(a: &super::super::shape::Shape, b: &super::super::shape::Shape) -> bool {
    if geometry_differs(&a.base, &b.base) {
        return true;
    }
    if a.layer.is_copper() && a.base.stroke != b.base.stroke {
        return true;
    }
    a.base.fill != b.base.fill || a.layer != b.layer
}

fn pad_needs_update(a: &Pad, b: &Pad, fp: &Footprint, lib: &Footprint, board: &Board) -> bool {
    if a.pad_to_die_length != b.pad_to_die_length {
        return true;
    }
    if differs_pt(a.fp_relative_position(Some(&fp.frame())), b.fp_relative_position(Some(&lib.frame()))) || a.number != b.number {
        return true;
    }
    let mut layer_settings_differ = a.padstack.remove_unconnected() != b.padstack.remove_unconnected();
    if a.padstack.remove_unconnected() {
        layer_settings_differ |= a.padstack.keep_start_end() != b.padstack.keep_start_end();
    }
    let allow_expansion = fp.stackup_mode == StackupMode::ExpandInnerLayers;
    if layer_settings_differ
        || !layers_match(board_normalized(a.padstack.layer_set, board), board_normalized(b.padstack.layer_set, board), allow_expansion)
    {
        return true;
    }
    if a.attribute != b.attribute || a.property != b.property {
        return true;
    }
    let relative = |pad: &Pad, parent: &Footprint| (pad.padstack.orientation - parent.orient).normalize().degrees();
    if differs_d(relative(a, fp), relative(b, lib)) {
        return true;
    }
    for layer in a.padstack.unique_layers() {
        let (sa, sb) = (&a.padstack.copper_layer(layer).shape, &b.padstack.copper_layer(layer).shape);
        if sa.shape != sb.shape || sa.size != sb.size || sa.trapezoid_delta_size != sb.trapezoid_delta_size {
            return true;
        }
        if matches!(sa.shape, PadShape::RoundRect | PadShape::ChamferedRect) && differs_d(sa.round_rect_radius_ratio, sb.round_rect_radius_ratio) {
            return true;
        }
        if sa.shape == PadShape::ChamferedRect && (differs_d(sa.chamfered_rect_ratio, sb.chamfered_rect_ratio) || sa.chamfered_rect_positions != sb.chamfered_rect_positions) {
            return true;
        }
        if differs_pt(sa.offset, sb.offset) {
            return true;
        }
    }
    if a.padstack.drill.shape != b.padstack.drill.shape || a.padstack.drill.size != b.padstack.drill.size {
        return true;
    }
    for layer in a.padstack.unique_layers() {
        let (pa, pb) = (&a.padstack.copper_layer(layer).custom_shapes, &b.padstack.copper_layer(layer).custom_shapes);
        if pa.len() != pb.len() || pa.iter().zip(pb).any(|(x, y)| primitive_needs_update(x, y)) {
            return true;
        }
    }
    false
}

fn zone_needs_update(a: &Zone, b: &Zone, board: &Board) -> bool {
    if a.corner_smoothing != b.corner_smoothing
        || a.corner_radius != b.corner_radius
        || a.name != b.name
        || a.priority != b.priority
        || a.is_rule_area != b.is_rule_area
        || a.do_not_allow_zone_fills != b.do_not_allow_zone_fills
        || a.do_not_allow_footprints != b.do_not_allow_footprints
        || a.do_not_allow_pads != b.do_not_allow_pads
        || a.do_not_allow_tracks != b.do_not_allow_tracks
        || a.do_not_allow_vias != b.do_not_allow_vias
    {
        return true;
    }
    let inner_layer_expansion_allowed = b.layers.contains(IN1_CU);
    if !layers_match(a.layers, board_normalized(b.layers, board), inner_layer_expansion_allowed) {
        return true;
    }
    if a.pad_connection != b.pad_connection
        || a.clearance != b.clearance
        || a.thermal_gap != b.thermal_gap
        || a.thermal_spoke_width != b.thermal_spoke_width
        || a.min_thickness != b.min_thickness
        || a.island_removal_mode != b.island_removal_mode
        || a.min_island_area != b.min_island_area
        || a.fill_mode != b.fill_mode
        || a.hatch_thickness != b.hatch_thickness
        || a.hatch_gap != b.hatch_gap
        || differs_d(a.hatch_orientation, b.hatch_orientation)
        || a.hatch_smoothing_level != b.hatch_smoothing_level
        || a.hatch_smoothing_value != b.hatch_smoothing_value
        || a.hatch_hole_min_area != b.hatch_hole_min_area
        || a.total_vertices() != b.total_vertices()
    {
        return true;
    }
    a.outline.len() != b.outline.len() || a.outline.iter().zip(&b.outline).any(|(x, y)| !geom_chain(x).compare_geometry(&geom_chain(y), true, EPSILON))
}

pub fn footprint_needs_update(board: &Board, footprint: &Footprint, library: &Footprint, max_error: i32) -> Option<bool> {
    let mut temp = library.clone();
    if footprint.is_flipped() != temp.is_flipped() {
        flip_footprint(board, &mut temp);
    }
    if footprint.pos != temp.pos {
        let delta = footprint.pos - temp.pos;
        move_footprint(&mut temp, delta);
    }
    if footprint.orient != temp.orient && !set_footprint_orientation(&mut temp, footprint.orient, max_error) {
        return None;
    }
    for drawing in &mut temp.drawings {
        if let Drawing::Shape(shape) = drawing {
            normalize_for_compare(&mut shape.base);
        }
    }
    let mut dummy = footprint.clone();
    for drawing in &mut dummy.drawings {
        if let Drawing::Shape(shape) = drawing {
            normalize_for_compare(&mut shape.base);
        }
    }

    if footprint.attributes & (FP_THROUGH_HOLE | FP_SMD) != temp.attributes & (FP_THROUGH_HOLE | FP_SMD)
        || footprint.allow_solder_mask_bridges != temp.allow_solder_mask_bridges
        || footprint.stackup_mode != temp.stackup_mode
        || footprint.layer != temp.layer
        || footprint.net_tie_pad_groups != temp.net_tie_pad_groups
    {
        return Some(true);
    }

    let a_shapes = ordered_set_by_less(dummy.drawings.iter().filter(|d| matches!(d, Drawing::Shape(_))).collect::<Vec<_>>(), |a, b| cmp_drawings(a, b));
    let b_shapes = ordered_set_by_less(temp.drawings.iter().filter(|d| matches!(d, Drawing::Shape(_))).collect::<Vec<_>>(), |a, b| cmp_drawings(a, b));
    if a_shapes.len() != b_shapes.len() {
        return Some(true);
    }
    for (a, b) in a_shapes.iter().zip(&b_shapes) {
        if let (Drawing::Shape(a), Drawing::Shape(b)) = (a, b) {
            if shape_needs_update(a, b) {
                return Some(true);
            }
        }
    }

    let a_barcodes = ordered_set_by_less(dummy.drawings.iter().filter(|d| matches!(d, Drawing::Barcode(_))).collect::<Vec<_>>(), |a, b| cmp_drawings(a, b));
    let b_barcodes = ordered_set_by_less(temp.drawings.iter().filter(|d| matches!(d, Drawing::Barcode(_))).collect::<Vec<_>>(), |a, b| cmp_drawings(a, b));
    if a_barcodes.len() != b_barcodes.len() {
        return Some(true);
    }
    for (a, b) in a_barcodes.iter().zip(&b_barcodes) {
        if let (Drawing::Barcode(a), Drawing::Barcode(b)) = (a, b) {
            if a.text != b.text
                || differs_pt(a.pos, b.pos)
                || a.width != b.width
                || a.height != b.height
                || a.text_size != b.text_size
                || a.kind != b.kind
                || a.error_correction != b.error_correction
            {
                return Some(true);
            }
        }
    }

    let a_frame = footprint.frame();
    let b_frame = temp.frame();
    let a_pads = ordered_set_by_less(footprint.pads.iter().collect::<Vec<_>>(), |a, b| cmp_pads(a, b, &a_frame));
    let b_pads = ordered_set_by_less(temp.pads.iter().collect::<Vec<_>>(), |a, b| cmp_pads(a, b, &b_frame));
    if a_pads.len() != b_pads.len() || a_pads.iter().zip(&b_pads).any(|(a, b)| pad_needs_update(a, b, footprint, &temp, board)) {
        return Some(true);
    }

    let a_zones = ordered_set_by_less(footprint.zones.iter().collect::<Vec<_>>(), |a, b| cmp_footprint_zones(a, b));
    let b_zones = ordered_set_by_less(temp.zones.iter().collect::<Vec<_>>(), |a, b| cmp_footprint_zones(a, b));
    Some(a_zones.len() != b_zones.len() || a_zones.iter().zip(&b_zones).any(|(a, b)| zone_needs_update(a, b, board)))
}
