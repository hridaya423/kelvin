// Port of KiCad 10.0.8 pcbnew/zone_filler.cpp (both addKnockout, addHoleKnockout) with the item geometry they
// call: PAD::CanFlashLayer, PCB_TRACK::TransformShapeToPolygon for vias, PCB_SHAPE::TransformShapeToPolygon with
// aIgnoreLineWidth, and the TransformShapeToPolygon of pcbnew/pcb_textbox.cpp, pcbnew/pcb_table.cpp and
// pcbnew/pcb_target.cpp.

use crate::geom::convert_basic_shapes_to_polygon::{transform_circle_to_polygon, transform_oval_to_polygon};
use crate::geom::convex_hull::build_convex_hull_of_poly_set;
use crate::geom::eda_angle::EdaAngle;
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;
use crate::properties::ItemRef;

use super::super::connectivity::{is_back_board_tech, is_front_board_tech};
use super::super::footprint_hull::transform_hole_to_polygon;
use super::super::expr::item::ItemId;
use super::super::layer::{PcbLayerId, B_CU, B_MASK, F_CU, F_MASK};
use super::super::pad::{Pad, PadAttrib};
use super::super::padstack::{DrillShape, PadShape, UnconnectedLayerMode};
use super::super::shape::{EdaShape, ShapeType};
use super::super::table::Table;
use super::super::target::Target;
use super::super::text_polygons::{text_to_poly_set, text_to_polygon};
use super::super::textbox::TextBox;
use super::super::trigo::ANGLE_45;
use super::super::units::ki_round;
use super::Filler;

/// `PAD::CanFlashLayer`: `FlashLayer( aLayer, true )`, which does not ask the connectivity.
pub(super) fn pad_can_flash_layer(pad: &Pad, layer: PcbLayerId) -> bool {
    if !pad.is_on_layer(layer) {
        return false;
    }
    let ps = &pad.padstack;
    let shape = &ps.copper_layer(layer).shape;
    if pad.attribute == PadAttrib::Npth && layer.is_copper() {
        if shape.shape == PadShape::Circle && ps.drill.shape == DrillShape::Circle {
            if shape.offset == V2::default() && ps.drill.size.x >= shape.size.x {
                return false;
            }
        } else if shape.shape == PadShape::Oval
            && ps.drill.shape == DrillShape::Oblong
            && shape.offset == V2::default()
            && ps.drill.size.x >= shape.size.x
            && ps.drill.size.y >= shape.size.y
        {
            return false;
        }
    }
    if pad.attribute == PadAttrib::Pth && (layer == F_MASK || layer == B_MASK) {
        return true;
    }
    let layer = if is_front_board_tech(layer) {
        F_CU
    } else if is_back_board_tech(layer) {
        B_CU
    } else {
        layer
    };
    if pad.attribute == PadAttrib::Pth && layer.is_copper() && ps.unconnected_layer_mode == UnconnectedLayerMode::StartEndOnly {
        return layer == ps.drill.start || layer == ps.drill.end;
    }
    true
}

impl Filler<'_, '_> {
    /// `ZONE_FILLER::addKnockout( aItem, aLayer, aGap, aHoles )` for a pad or a via: the copper `aGap` larger.
    pub(super) fn add_item_knockout(&self, item: ItemId, layer: PcbLayerId, gap: i32, holes: &mut ShapePolySet) {
        match item.view(self.board()) {
            ItemRef::Pad(pad) => {
                if pad.padstack.copper_layer(layer).shape.shape == PadShape::Custom {
                    let mut poly = ShapePolySet::new();
                    pad.transform_shape_to_polygon(&mut poly, layer, gap, self.max_error, ErrorLoc::Outside, self.max_error);
                    if pad.padstack.custom_shape_in_zone_convexhull {
                        let mut hull = Vec::new();
                        build_convex_hull_of_poly_set(&mut hull, &poly, V2::default(), EdaAngle::degrees(0.0));
                        let outline = holes.new_outline();
                        for p in hull {
                            holes.append(p, outline, -1);
                        }
                    } else {
                        holes.append_set(&poly);
                    }
                } else {
                    pad.transform_shape_to_polygon(holes, layer, gap, self.max_error, ErrorLoc::Outside, self.max_error);
                }
            }
            ItemRef::Via(via) => transform_circle_to_polygon(holes, via.pos, via.width(layer) / 2 + gap, self.max_error, ErrorLoc::Outside),
            _ => unreachable!("a pad or via knockout names a pad or a via"),
        }
    }

    /// `ZONE_FILLER::addHoleKnockout`.
    pub(super) fn add_hole_knockout(&self, pad: &Pad, gap: i32, holes: &mut ShapePolySet) {
        transform_hole_to_polygon(pad, holes, gap, self.max_error, ErrorLoc::Outside);
    }

    /// `ZONE_FILLER::addKnockout( aItem, aLayer, aGap, aIgnoreLineWidth, aHoles )` for a graphic item. Returns
    /// `false` for a dimension, whose lines and arrows the engine does not build.
    pub(super) fn add_graphic_knockout(&self, item: ItemId, layer: PcbLayerId, gap: i32, ignore_line_width: bool, holes: &mut ShapePolySet) -> bool {
        let board = self.board();
        let max_error = self.max_error;
        let footprint = item.parent_footprint().map(|f| &board.footprints[f]);
        let text = match item.view(board) {
            ItemRef::PcbText(text) => text,
            ItemRef::PcbField(field) => &field.text,
            ItemRef::PcbShape(shape) => {
                shape_to_polygon(&shape.base, holes, gap, max_error, ignore_line_width);
                return true;
            }
            ItemRef::PcbTextBox(text_box) => {
                text_box_to_polygon(text_box, holes, gap, max_error);
                return true;
            }
            ItemRef::PcbTable(table) => {
                table_to_polygon(table, holes, gap, max_error);
                return true;
            }
            ItemRef::Target(target) => {
                target_to_polygon(target, holes, gap, max_error, ignore_line_width);
                return true;
            }
            ItemRef::Barcode(barcode) => {
                barcode.bounding_hull(&barcode.assemble(board, footprint), holes, layer, gap);
                return true;
            }
            ItemRef::Dimension(_) => return false,
            _ => return true,
        };
        if text.base.visible {
            if text.knockout {
                text_to_poly_set(board, footprint, text, false, holes, 0, self.max_error, ErrorLoc::Inside);
            } else {
                text_to_polygon(board, footprint, text, holes, gap, self.max_error, ErrorLoc::Outside);
            }
        }
        true
    }
}

/// `PCB_SHAPE::TransformShapeToPolygon` with `ERROR_OUTSIDE`.
fn shape_to_polygon(shape: &EdaShape, buffer: &mut ShapePolySet, clearance: i32, max_error: i32, ignore_line_width: bool) {
    if ignore_line_width && shape.stroke.width != 0 {
        let mut base = shape.clone();
        base.stroke.width = 0;
        base.transform_shape_to_polygon(buffer, clearance, max_error, ErrorLoc::Outside, false);
    } else {
        shape.transform_shape_to_polygon(buffer, clearance, max_error, ErrorLoc::Outside, false);
    }
}

/// `PCB_TEXTBOX::TransformShapeToPolygon` with `ERROR_OUTSIDE`: the box filled, then its border.
fn text_box_to_polygon(text_box: &TextBox, buffer: &mut ShapePolySet, clearance: i32, max_error: i32) {
    let width = text_box.shape.width() + 2 * clearance;
    let points: Vec<V2> = match text_box.shape.shape {
        ShapeType::Rectangle => text_box.shape.rect_corners().to_vec(),
        ShapeType::Poly => match text_box.shape.poly.first().and_then(|polygon| polygon.first()) {
            Some(outline) => outline.points.clone(),
            None => return,
        },
        _ => return,
    };
    let outline = buffer.new_outline();
    for &point in &points {
        buffer.append(point, outline, -1);
    }
    if text_box.border_enabled && width > 0 {
        for (index, &start) in points.iter().enumerate() {
            let end = points[(index + 1) % points.len()];
            transform_oval_to_polygon(buffer, start, end, width, max_error, ErrorLoc::Outside, 0);
        }
    }
}

/// `PCB_TABLE::TransformShapeToPolygon` with `ERROR_OUTSIDE`.
fn table_to_polygon(table: &Table, buffer: &mut ShapePolySet, clearance: i32, max_error: i32) {
    let mut gap = clearance;
    if table.stroke_columns || table.stroke_rows {
        gap = gap.max(clearance + table.separators_stroke.width / 2);
    }
    if table.stroke_external || table.stroke_header_separator {
        gap = gap.max(clearance + table.border_stroke.width / 2);
    }
    for cell in &table.cells {
        text_box_to_polygon(&cell.textbox, buffer, gap, max_error);
    }
}

/// `PCB_TARGET::TransformShapeToPolygon` with `ERROR_OUTSIDE`: its two lines and its circle as graphic shapes.
fn target_to_polygon(target: &Target, buffer: &mut ShapePolySet, clearance: i32, max_error: i32, ignore_line_width: bool) {
    let size = ki_round(if target.is_x { f64::from(target.size) / 1.5 } else { f64::from(target.size) / 2.0 });
    let radius = ki_round(if target.is_x { f64::from(target.size) / 2.0 } else { f64::from(target.size) / 3.0 });
    let mut line1 = EdaShape::new(ShapeType::Segment);
    (line1.start, line1.end) = (V2::new(-size, 0), V2::new(size, 0));
    let mut line2 = EdaShape::new(ShapeType::Segment);
    (line2.start, line2.end) = (V2::new(0, -size), V2::new(0, size));
    let mut circle = EdaShape::new(ShapeType::Circle);
    circle.end.x = radius;
    if target.is_x {
        line1.rotate(V2::default(), ANGLE_45, max_error);
        line2.rotate(V2::default(), ANGLE_45, max_error);
    }
    for mut item in [line1, line2, circle] {
        item.stroke.width = target.width;
        item.move_by(target.pos);
        shape_to_polygon(&item, buffer, clearance, max_error, ignore_line_width);
    }
}
