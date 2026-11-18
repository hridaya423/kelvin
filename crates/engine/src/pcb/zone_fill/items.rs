// Port of KiCad 10.0.8 pcbnew/zone_filler.cpp (both addKnockout, addHoleKnockout) with the item geometry they
// call: PAD::CanFlashLayer, PCB_TRACK::TransformShapeToPolygon for vias, PCB_SHAPE::TransformShapeToPolygon with
// aIgnoreLineWidth.

use crate::geom::convert_basic_shapes_to_polygon::transform_circle_to_polygon;
use crate::geom::convex_hull::build_convex_hull_of_poly_set;
use crate::geom::eda_angle::EdaAngle;
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;
use crate::properties::ItemRef;

use super::super::connectivity::{is_back_board_tech, is_front_board_tech};
use super::super::drc::annular_width::transform_hole_to_polygon;
use super::super::expr::item::ItemId;
use super::super::layer::{PcbLayerId, B_CU, B_MASK, F_CU, F_MASK};
use super::super::pad::{Pad, PadAttrib};
use super::super::padstack::{DrillShape, PadShape, UnconnectedLayerMode};
use super::super::text_polygons::{text_to_poly_set, text_to_polygon};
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
    /// `false` for an item kind whose outline the port does not build yet (tables, dimensions, barcodes, targets,
    /// text boxes).
    pub(super) fn add_graphic_knockout(&self, item: ItemId, gap: i32, ignore_line_width: bool, holes: &mut ShapePolySet) -> bool {
        let board = self.board();
        let footprint = item.parent_footprint().map(|f| &board.footprints[f]);
        let text = match item.view(board) {
            ItemRef::PcbText(text) => text,
            ItemRef::PcbField(field) => &field.text,
            ItemRef::PcbShape(shape) => {
                if ignore_line_width && shape.base.stroke.width != 0 {
                    let mut base = shape.base.clone();
                    base.stroke.width = 0;
                    base.transform_shape_to_polygon(holes, gap, self.max_error, ErrorLoc::Outside, false);
                } else {
                    shape.base.transform_shape_to_polygon(holes, gap, self.max_error, ErrorLoc::Outside, false);
                }
                return true;
            }
            ItemRef::PcbTextBox(_) | ItemRef::PcbTable(_) | ItemRef::Target(_) | ItemRef::Barcode(_) | ItemRef::Dimension(_) => return false,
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
