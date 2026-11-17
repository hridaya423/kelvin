// Port of KiCad 10.0.8 pcbnew/pad.cpp (ShapePos, buildEffectiveShape, BuildEffectiveShapes for the hole, TransformShapeToPolygon with no clearance, and FlashLayer, for the pads that the router adapter accepts).

use crate::geom::convert_basic_shapes_to_polygon::{
    transform_circle_to_polygon_min_segs, transform_oval_to_polygon, transform_round_chamfered_rect_to_polygon,
    transform_trapezoid_to_polygon,
};
use crate::geom::eda_angle::EdaAngle;
use crate::geom::shape::{ErrorLoc, Shape};
use crate::geom::shape_circle::ShapeCircle;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::shape_rect::ShapeRect;
use crate::geom::shape_segment::ShapeSegment;
use crate::geom::shape_simple::ShapeSimple;
use crate::geom::trigo::rotate_point;
use crate::geom::util::ki_round;
use crate::geom::V2;
use crate::pcb::layer::{PcbLayerId, UNDEFINED_LAYER};
use crate::pcb::pad::Pad;
use crate::pcb::padstack::{DrillShape, PadShape};
use crate::settings::layer_ids::PCB_LAYER_ID_COUNT;

pub fn orientation(pad: &Pad) -> EdaAngle {
    EdaAngle::degrees(pad.padstack.orientation.degrees())
}

pub fn offset(pad: &Pad, layer: PcbLayerId) -> V2 {
    pad.padstack.copper_layer(layer).shape.offset
}

pub fn shape_pos(pad: &Pad, layer: PcbLayerId) -> V2 {
    let mut loc_offset = offset(pad, layer);

    if loc_offset == V2::ZERO {
        return pad.pos;
    }

    rotate_point(&mut loc_offset, orientation(pad));
    pad.pos + loc_offset
}

pub fn round_rect_corner_radius(pad: &Pad, layer: PcbLayerId) -> i32 {
    let props = &pad.padstack.copper_layer(layer).shape;
    ki_round(props.size.x.min(props.size.y) as f64 * props.round_rect_radius_ratio)
}

pub fn effective_shapes(pad: &Pad, layer: PcbLayerId) -> Vec<Shape> {
    let mut shapes = Vec::new();
    let shape_pos = shape_pos(pad, layer);
    let props = &pad.padstack.copper_layer(layer).shape;
    let size = props.size;
    let orientation = orientation(pad);

    match props.shape {
        PadShape::Circle => shapes.push(Shape::Circle(ShapeCircle::new(shape_pos, size.x / 2))),
        PadShape::Oval => {
            if size.x == size.y {
                shapes.push(Shape::Circle(ShapeCircle::new(shape_pos, size.x / 2)));
            } else {
                let half_size = size / 2.0;
                let half_width = half_size.x.min(half_size.y);
                let mut half_len = V2::new(half_size.x - half_width, half_size.y - half_width);
                rotate_point(&mut half_len, orientation);
                shapes.push(Shape::Segment(ShapeSegment::new(shape_pos - half_len, shape_pos + half_len, half_width * 2)));
            }
        }
        PadShape::Rectangle | PadShape::Trapezoid | PadShape::RoundRect => {
            let r = if props.shape == PadShape::RoundRect { round_rect_corner_radius(pad, layer) } else { 0 };
            let mut half_size = V2::new(size.x / 2, size.y / 2);
            let mut trap_delta = V2::ZERO;

            if r != 0 {
                half_size = half_size - V2::new(r, r);
                let min_len = 100;

                if half_size.x < min_len && half_size.y < min_len {
                    shapes.push(Shape::Circle(ShapeCircle::new(shape_pos, r)));
                    return shapes;
                }
            } else if props.shape == PadShape::Trapezoid {
                trap_delta = props.trapezoid_delta_size / 2.0;
            }

            let mut corners = ShapeLineChain::new();
            corners.append(V2::new(-half_size.x - trap_delta.y, half_size.y + trap_delta.x), false);
            corners.append(V2::new(half_size.x + trap_delta.y, half_size.y - trap_delta.x), false);
            corners.append(V2::new(half_size.x - trap_delta.y, -half_size.y + trap_delta.x), false);
            corners.append(V2::new(-half_size.x + trap_delta.y, -half_size.y - trap_delta.x), false);
            corners.rotate(orientation, V2::ZERO);
            corners.move_by(shape_pos);

            let c = |i: i32| corners.cpoint(i);
            let is_rect = corners.point_count() == 4
                && ((c(0).y == c(1).y && c(1).x == c(2).x && c(2).y == c(3).y && c(3).x == c(0).x)
                    || (c(0).x == c(1).x && c(1).y == c(2).y && c(2).x == c(3).x && c(3).y == c(0).y));

            if is_rect {
                let width = (c(2).x - c(0).x).abs();
                let height = (c(2).y - c(0).y).abs();
                let pos = V2::new(c(2).x.min(c(0).x), c(2).y.min(c(0).y));
                shapes.push(Shape::Rect(ShapeRect::from_pos_size(pos, width, height)));
            } else {
                shapes.push(Shape::Simple(ShapeSimple::from_line_chain(&corners)));
            }

            if r != 0 {
                shapes.push(Shape::Segment(ShapeSegment::new(c(0), c(1), r * 2)));
                shapes.push(Shape::Segment(ShapeSegment::new(c(1), c(2), r * 2)));
                shapes.push(Shape::Segment(ShapeSegment::new(c(2), c(3), r * 2)));
                shapes.push(Shape::Segment(ShapeSegment::new(c(3), c(0), r * 2)));
            }
        }
        PadShape::ChamferedRect | PadShape::Custom => unreachable!("the adapter rejects {:?} pads at load", props.shape),
    }

    shapes
}

pub fn effective_polygon(pad: &Pad, layer: PcbLayerId, max_error: i32, error_loc: ErrorLoc) -> ShapePolySet {
    const PAD_MIN_SEG_PER_CIRCLE_COUNT: i32 = 16;

    let mut outline = ShapePolySet::new();
    let props = &pad.padstack.copper_layer(layer).shape;
    let dx = props.size.x / 2;
    let dy = props.size.y / 2;
    let pad_shape_pos = shape_pos(pad, layer);

    match props.shape {
        PadShape::Circle | PadShape::Oval => {
            if dx == dy || props.shape == PadShape::Circle {
                transform_circle_to_polygon_min_segs(&mut outline, pad_shape_pos, dx, max_error, error_loc, PAD_MIN_SEG_PER_CIRCLE_COUNT);
            } else {
                let half_width = dx.min(dy);
                let mut delta = V2::new(dx - half_width, dy - half_width);
                rotate_point(&mut delta, orientation(pad));
                transform_oval_to_polygon(
                    &mut outline,
                    pad_shape_pos - delta,
                    pad_shape_pos + delta,
                    half_width * 2,
                    max_error,
                    error_loc,
                    PAD_MIN_SEG_PER_CIRCLE_COUNT,
                );
            }
        }
        PadShape::Trapezoid | PadShape::Rectangle => {
            let trapezoid = props.shape == PadShape::Trapezoid;
            let ddx = if trapezoid { props.trapezoid_delta_size.x / 2 } else { 0 };
            let ddy = if trapezoid { props.trapezoid_delta_size.y / 2 } else { 0 };
            let mut trapezoid_outline = ShapePolySet::new();
            transform_trapezoid_to_polygon(
                &mut trapezoid_outline,
                pad_shape_pos,
                props.size,
                orientation(pad),
                ddx,
                ddy,
                0,
                max_error,
                error_loc,
            );
            outline.append_poly_set(&trapezoid_outline);
        }
        PadShape::RoundRect => {
            let mut rect_outline = ShapePolySet::new();
            transform_round_chamfered_rect_to_polygon(
                &mut rect_outline,
                pad_shape_pos,
                props.size,
                orientation(pad),
                round_rect_corner_radius(pad, layer),
                0.0,
                0,
                0,
                max_error,
                error_loc,
            );
            outline.append_poly_set(&rect_outline);
        }
        PadShape::ChamferedRect | PadShape::Custom => unreachable!("the adapter rejects {:?} pads at load", props.shape),
    }

    outline
}

pub fn effective_hole_shape(pad: &Pad) -> ShapeSegment {
    let drill = &pad.padstack.drill;
    let half_size = drill.size / 2.0;
    let half_width;
    let mut half_len = V2::ZERO;

    if drill.shape == DrillShape::Circle {
        half_width = half_size.x;
    } else {
        half_width = half_size.x.min(half_size.y);
        half_len = V2::new(half_size.x - half_width, half_size.y - half_width);
    }

    rotate_point(&mut half_len, orientation(pad));
    ShapeSegment::new(pad.pos - half_len, pad.pos + half_len, half_width * 2)
}

pub fn flash_layer(pad: &Pad, layer: PcbLayerId) -> bool {
    if layer == UNDEFINED_LAYER || layer.0 > PCB_LAYER_ID_COUNT {
        return true;
    }

    pad.padstack.layer_set.contains(layer)
}
