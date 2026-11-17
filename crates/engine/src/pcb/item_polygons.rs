// Port of KiCad 10.0.8 common/eda_shape.cpp (TransformShapeToPolygon, GetRadius, GetRectCorners,
// buildBezierToSegmentsPointsList) and pcbnew/pad.cpp (TransformShapeToPolygon, MergePrimitivesAsPolygon,
// ShapePos, GetEffectivePolygon).

use crate::font::bezier::flatten;
use crate::font::geometry::V2D;
use crate::geom::convert_basic_shapes_to_polygon::{
    transform_arc_to_polygon, transform_circle_to_polygon, transform_circle_to_polygon_min_segs, transform_oval_to_polygon,
    transform_ring_to_polygon, transform_round_chamfered_rect_to_polygon, transform_trapezoid_to_polygon,
};
use crate::geom::corner_strategy::CornerStrategy;
use crate::geom::eda_angle::EdaAngle as GeomAngle;
use crate::geom::roundrect::RoundRect;
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::shape_rect::ShapeRect;
use crate::geom::V2;

use super::layer::PcbLayerId;
use super::pad::Pad;
use super::padstack::PadShape;
use super::shape::{EdaShape, FillType, ShapeType};
use super::trigo::{rotate_point, EdaAngle};
use super::units::ki_round;

pub fn geom_angle(angle: EdaAngle) -> GeomAngle {
    GeomAngle::degrees(angle.degrees())
}

/// `PCB_SHAPE::GetWidth`.
pub fn shape_width(shape: &EdaShape) -> i32 {
    shape.stroke.width.max(0)
}

fn is_solid_fill(shape: &EdaShape) -> bool {
    matches!(shape.fill, FillType::FilledShape | FillType::FilledWithColor | FillType::FilledWithBgBodyColor)
}

fn is_hatched_fill(shape: &EdaShape) -> bool {
    matches!(shape.fill, FillType::Hatch | FillType::ReverseHatch | FillType::CrossHatch)
}

fn distance(a: V2, b: V2) -> f64 {
    ((a.x as f64 - b.x as f64).powi(2) + (a.y as f64 - b.y as f64).powi(2)).sqrt()
}

/// `EDA_SHAPE::GetRadius`.
pub fn shape_radius(shape: &EdaShape) -> i32 {
    let radius = match shape.shape {
        ShapeType::Arc => distance(shape.arc_center, shape.start),
        _ => distance(shape.start, shape.end),
    };
    ki_round(radius.min(i32::MAX as f64 / 2.0)).max(1)
}

/// `EDA_SHAPE::getCenter` for circles and arcs.
pub fn shape_center(shape: &EdaShape) -> V2 {
    if shape.shape == ShapeType::Arc { shape.arc_center } else { shape.start }
}

/// `EDA_SHAPE::GetRectCorners`.
pub fn rect_corners(shape: &EdaShape) -> [V2; 4] {
    let (top_left, bot_right) = (shape.start, shape.end);
    [top_left, V2::new(bot_right.x, top_left.y), bot_right, V2::new(top_left.x, bot_right.y)]
}

/// `EDA_SHAPE::buildBezierToSegmentsPointsList`.
pub fn bezier_points(shape: &EdaShape, max_error: i32) -> Vec<V2> {
    let control = [shape.start, shape.bezier_c1, shape.bezier_c2, shape.end]
        .iter()
        .map(|p| V2D::new(p.x as f64, p.y as f64))
        .collect();
    flatten(control, max_error as f64).into_iter().map(|p| V2::new(ki_round(p.x), ki_round(p.y))).collect()
}

/// The outlines of `GetPolyShape()`, without holes.
pub fn poly_outlines(shape: &EdaShape) -> Vec<ShapeLineChain> {
    shape
        .poly
        .iter()
        .filter_map(|polygon| polygon.first())
        .map(|chain| {
            let mut out = ShapeLineChain::new();
            for &p in &chain.points {
                out.append(p, false);
            }
            out.set_closed(true);
            out
        })
        .collect()
}

/// `EDA_SHAPE::TransformShapeToPolygon` with `ignoreLineWidth` and `includeFill` false.
pub fn shape_to_polygon(shape: &EdaShape, buffer: &mut ShapePolySet, clearance: i32, error: i32, error_loc: ErrorLoc, proxy: bool) {
    let solid_fill = is_solid_fill(shape) || is_hatched_fill(shape) || proxy;
    let width = shape_width(shape) + 2 * clearance;
    match shape.shape {
        ShapeType::Circle => {
            let r = shape_radius(shape);
            if solid_fill {
                transform_circle_to_polygon(buffer, shape_center(shape), r + width / 2, error, error_loc);
            } else {
                transform_ring_to_polygon(buffer, shape_center(shape), r, width, error, error_loc);
            }
        }
        ShapeType::Rectangle if shape.corner_radius > 0 => {
            let (w, h) = (shape.end.x - shape.start.x, shape.end.y - shape.start.y);
            if solid_fill {
                let (x0, x1) = (shape.start.x.min(shape.end.x), shape.start.x.max(shape.end.x));
                let (y0, y1) = (shape.start.y.min(shape.end.y), shape.start.y.max(shape.end.y));
                let position = V2::new(x0 + (x1 - x0) / 2, y0 + (y1 - y0) / 2);
                transform_round_chamfered_rect_to_polygon(
                    buffer,
                    position,
                    V2::new(w.abs(), h.abs()),
                    GeomAngle::degrees(0.0),
                    shape.corner_radius,
                    0.0,
                    0,
                    width / 2,
                    error,
                    error_loc,
                );
            } else {
                let rr = RoundRect::new(ShapeRect::new(shape.start.x, shape.start.y, w, h), shape.corner_radius, false);
                let mut poly = ShapePolySet::new();
                rr.transform_to_polygon(&mut poly, error);
                let mut outline = poly.coutline(0).clone();
                outline.set_closed(true);
                let mut arcs_handled = Vec::new();
                for ii in 0..outline.segment_count() {
                    let arc_index = outline.arc_index(ii as usize);
                    if arc_index >= 0 {
                        if arcs_handled.contains(&arc_index) {
                            continue;
                        }
                        arcs_handled.push(arc_index);
                        let arc = outline.arc(arc_index as usize);
                        transform_arc_to_polygon(buffer, arc.p0(), arc.arc_mid(), arc.p1(), width, error, error_loc);
                    } else {
                        let seg = outline.segment(ii);
                        transform_oval_to_polygon(buffer, seg.a, seg.b, width, error, error_loc, 0);
                    }
                }
            }
        }
        ShapeType::Rectangle => {
            let pts = rect_corners(shape);
            if solid_fill {
                let outline = buffer.new_outline();
                for pt in pts {
                    buffer.append(pt, outline, -1);
                }
            }
            if width > 0 || !solid_fill {
                for ii in 0..4 {
                    transform_oval_to_polygon(buffer, pts[ii], pts[(ii + 1) % 4], width, error, error_loc, 0);
                }
            }
        }
        ShapeType::Arc => transform_arc_to_polygon(buffer, shape.start, shape.arc_mid(), shape.end, width, error, error_loc),
        ShapeType::Segment => transform_oval_to_polygon(buffer, shape.start, shape.end, width, error, error_loc, 0),
        ShapeType::Poly => {
            if !shape.is_poly_shape_valid() {
                return;
            }
            for poly in poly_outlines(shape) {
                if solid_fill {
                    let mut tmp = ShapePolySet::new();
                    let outline = tmp.new_outline();
                    for &p in poly.cpoints() {
                        tmp.append(p, outline, -1);
                    }
                    if width > 0 {
                        let mut inflate = width / 2;
                        if error_loc == ErrorLoc::Outside {
                            inflate += error;
                        }
                        tmp.inflate(inflate, CornerStrategy::RoundAllCorners, error, false);
                    }
                    buffer.append_set(&tmp);
                } else {
                    for jj in 0..poly.segment_count() {
                        let seg = poly.segment(jj);
                        transform_oval_to_polygon(buffer, seg.a, seg.b, width, error, error_loc, 0);
                    }
                }
            }
        }
        ShapeType::Bezier => {
            let poly = bezier_points(shape, error);
            for ii in 1..poly.len() {
                transform_oval_to_polygon(buffer, poly[ii - 1], poly[ii], width, error, error_loc, 0);
            }
        }
    }
}

/// `PAD::ShapePos`.
pub fn pad_shape_pos(pad: &Pad, layer: PcbLayerId) -> V2 {
    let offset = pad.padstack.copper_layer(layer).shape.offset;
    if offset.x == 0 && offset.y == 0 {
        return pad.pos;
    }
    pad.pos + rotate_point(offset, pad.padstack.orientation)
}

/// `PAD::GetRoundRectCornerRadius`.
pub fn pad_round_rect_corner_radius(pad: &Pad, layer: PcbLayerId) -> i32 {
    let shape = &pad.padstack.copper_layer(layer).shape;
    ki_round(shape.size.x.min(shape.size.y) as f64 * shape.round_rect_radius_ratio)
}

/// `PAD::MergePrimitivesAsPolygon`.
pub fn merge_primitives_as_polygon(pad: &Pad, layer: PcbLayerId, max_error: i32, error_loc: ErrorLoc) -> ShapePolySet {
    let props = pad.padstack.copper_layer(layer);
    let size = props.shape.size;
    let mut merged = ShapePolySet::new();
    match props.shape.anchor_shape {
        PadShape::Rectangle => {
            merged.add_outline(&ShapeRect::new(-size.x / 2, -size.y / 2, size.x, size.y).outline());
        }
        _ => transform_circle_to_polygon(&mut merged, V2::default(), size.x / 2, max_error, error_loc),
    }
    let mut polyset = ShapePolySet::new();
    for primitive in &props.custom_shapes {
        if !primitive.proxy {
            shape_to_polygon(&primitive.shape.base, &mut polyset, 0, max_error, error_loc, false);
        }
    }
    polyset.simplify();
    if polyset.outline_count() > 0 {
        merged.boolean_add(&polyset);
        merged.fracture(true);
    }
    merged
}

/// `PAD::TransformShapeToPolygon`. `board_max_error` is `GetMaxError()`, which custom pad primitives use.
pub fn pad_to_polygon(
    pad: &Pad,
    buffer: &mut ShapePolySet,
    layer: PcbLayerId,
    clearance: i32,
    max_error: i32,
    error_loc: ErrorLoc,
    board_max_error: i32,
) {
    const PAD_MIN_SEG_PER_CIRCLE_COUNT: i32 = 16;
    let props = &pad.padstack.copper_layer(layer).shape;
    let (dx, dy) = (props.size.x / 2, props.size.y / 2);
    let pos = pad_shape_pos(pad, layer);
    let orientation = pad.padstack.orientation;
    match props.shape {
        PadShape::Circle | PadShape::Oval if dx == dy || props.shape == PadShape::Circle => {
            transform_circle_to_polygon_min_segs(buffer, pos, dx + clearance, max_error, error_loc, PAD_MIN_SEG_PER_CIRCLE_COUNT);
        }
        PadShape::Circle | PadShape::Oval => {
            let half_width = dx.min(dy);
            let delta = rotate_point(V2::new(dx - half_width, dy - half_width), orientation);
            let width = (half_width + clearance) * 2;
            transform_oval_to_polygon(buffer, pos - delta, pos + delta, width, max_error, error_loc, PAD_MIN_SEG_PER_CIRCLE_COUNT);
        }
        PadShape::Trapezoid | PadShape::Rectangle => {
            let trapezoid = props.trapezoid_delta_size;
            let delta = if props.shape == PadShape::Trapezoid { V2::new(trapezoid.x / 2, trapezoid.y / 2) } else { V2::default() };
            let mut outline = ShapePolySet::new();
            transform_trapezoid_to_polygon(
                &mut outline, pos, props.size, geom_angle(orientation), delta.x, delta.y, clearance, max_error, error_loc,
            );
            buffer.append_set(&outline);
        }
        PadShape::ChamferedRect | PadShape::RoundRect => {
            let chamfer = props.shape == PadShape::ChamferedRect;
            let mut outline = ShapePolySet::new();
            transform_round_chamfered_rect_to_polygon(
                &mut outline,
                pos,
                props.size,
                geom_angle(orientation),
                pad_round_rect_corner_radius(pad, layer),
                if chamfer { props.chamfered_rect_ratio } else { 0.0 },
                if chamfer { props.chamfered_rect_positions } else { 0 },
                clearance,
                max_error,
                error_loc,
            );
            buffer.append_set(&outline);
        }
        PadShape::Custom => {
            let mut outline = merge_primitives_as_polygon(pad, layer, board_max_error, error_loc);
            outline.rotate(geom_angle(orientation), V2::default());
            outline.move_by(pos);
            let mut clearance = clearance;
            if clearance > 0 || error_loc == ErrorLoc::Outside {
                if error_loc == ErrorLoc::Outside {
                    clearance += max_error;
                }
                outline.inflate(clearance, CornerStrategy::RoundAllCorners, max_error, false);
                outline.fracture(true);
            } else if clearance < 0 {
                outline.inflate(clearance, CornerStrategy::AllowAcuteCorners, max_error, false);
                outline.fracture(true);
            }
            buffer.append_set(&outline);
        }
    }
}

/// `PAD::GetEffectivePolygon`.
pub fn pad_effective_polygon(pad: &Pad, layer: PcbLayerId, max_error: i32, error_loc: ErrorLoc) -> ShapePolySet {
    let mut polygon = ShapePolySet::new();
    pad_to_polygon(pad, &mut polygon, layer, 0, max_error, error_loc, max_error);
    polygon
}
