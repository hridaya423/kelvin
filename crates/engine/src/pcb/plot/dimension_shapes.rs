// Port of KiCad 10.0.8 pcbnew/pcb_dimension.cpp (the m_shapes that updateGeometry builds, with segPolyIntersection,
// segCircleIntersection, CollectKnockedOutSegments and drawAnArrow).

use crate::font::{Metrics, TextItem};
use crate::geom::box2::Box2I;
use crate::geom::circle::Circle;
use crate::geom::eda_angle::{EdaAngle, ANGLE_180, ANGLE_90};
use crate::geom::seg::Seg;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::trigo;
use crate::geom::{V2, V2L};
use crate::pcb::board::Board;
use crate::pcb::dimension::{ArrowDirection, Dimension, DimensionKind};
use crate::pcb::footprint::Footprint;
use crate::pcb::item_polygons::geom_angle;
use crate::pcb::text_polygons::{attributes, shown_text};

const INWARD_ARROW_LENGTH_TO_HEAD_RATIO: i32 = 2;
const DIM_TEXT_BORDER_RECTANGLE: i32 = 1;
const DIM_TEXT_BORDER_CIRCLE: i32 = 2;

pub enum DimShape {
    Segment(V2, V2),
    Circle(V2, i32),
}

fn sign(v: i32) -> i32 {
    v.signum()
}

fn seg_poly_intersection(poly: &ShapePolySet, seg: &Seg, from_start: bool) -> Option<V2> {
    let start = if from_start { seg.a } else { seg.b };
    let mut endpoint = if from_start { seg.b } else { seg.a };
    if poly.contains(start, -1, 0, false) {
        return None;
    }
    for outline in 0..poly.outline_count() {
        let chain = poly.coutline(outline);
        for ii in 0..chain.segment_count() {
            if let Some(intersection) = chain.csegment(ii).intersect(seg, false, false) {
                if (intersection - start).squared_euclidean_norm() < (endpoint - start).squared_euclidean_norm() {
                    endpoint = intersection;
                }
            }
        }
    }
    if start == endpoint { None } else { Some(endpoint) }
}

fn seg_circle_intersection(circle: &Circle, seg: &Seg) -> Option<V2> {
    let start = seg.a;
    let mut endpoint = seg.b;
    if circle.contains(start) {
        return None;
    }
    for intersection in circle.intersect_seg(seg) {
        if (intersection - start).squared_euclidean_norm() < (endpoint - start).squared_euclidean_norm() {
            endpoint = intersection;
        }
    }
    if start == endpoint { None } else { Some(endpoint) }
}

fn collect_knocked_out_segments(poly: &ShapePolySet, seg: &Seg, shapes: &mut Vec<DimShape>) {
    let contains_a = poly.contains(seg.a, -1, 0, false);
    let contains_b = poly.contains(seg.b, -1, 0, false);
    let endpoint_a = seg_poly_intersection(poly, seg, true);
    let endpoint_b = seg_poly_intersection(poly, seg, false);
    if let Some(a) = endpoint_a {
        shapes.push(DimShape::Segment(seg.a, a));
    }
    if let Some(b) = endpoint_b {
        let can_add = match endpoint_a {
            Some(a) => !((b == seg.a && a == seg.b) || (a == b && seg.a == seg.b)),
            None => true,
        };
        if can_add {
            shapes.push(DimShape::Segment(b, seg.b));
        }
    }
    if !contains_a && !contains_b && endpoint_a.is_none() && endpoint_b.is_none() {
        shapes.push(DimShape::Segment(seg.a, seg.b));
    }
}

fn draw_an_arrow(shapes: &mut Vec<DimShape>, arrow_length: i32, start_point: V2, an_angle: EdaAngle, length: i32) {
    let arrow_angle = EdaAngle::degrees(27.5);
    if length != 0 {
        let tail_end = rotated(V2::new(length, 0), -an_angle);
        shapes.push(DimShape::Segment(start_point, start_point + tail_end));
    }
    let arrow_end_pos = rotated(V2::new(arrow_length, 0), -an_angle + arrow_angle);
    let arrow_end_neg = rotated(V2::new(arrow_length, 0), -an_angle - arrow_angle);
    shapes.push(DimShape::Segment(start_point, start_point + arrow_end_pos));
    shapes.push(DimShape::Segment(start_point, start_point + arrow_end_neg));
}

/// `GetTextBox( nullptr )`, unrotated.
fn text_box(board: &Board, footprint: Option<&Footprint>, dim: &Dimension) -> Box2I {
    let base = &dim.text.base;
    let item = TextItem { shown_text: shown_text(board, footprint, &dim.text, 0), draw_pos: base.pos, attributes: attributes(base, base.angle) };
    let font_box = item.text_box(-1, &Metrics::DEFAULT);
    Box2I::new(font_box.pos, V2L::new(font_box.width as i64, font_box.height as i64))
}

/// The text box polygon that the crossbar and the leader lines collide with.
fn poly_box(dim: &Dimension, text_box: &Box2I) -> ShapePolySet {
    let (origin, end) = (text_box.origin(), text_box.end());
    let corners = [origin, V2::new(origin.x, end.y), end, V2::new(end.x, origin.y)];
    let mut poly = ShapePolySet::new();
    poly.add_outline(&ShapeLineChain::from_points(&corners, true));
    poly.rotate(geom_angle(dim.text.base.angle), text_box.centre());
    poly
}

fn inflated_text_box(board: &Board, footprint: Option<&Footprint>, dim: &Dimension, dy: i32) -> Box2I {
    let mut b = text_box(board, footprint, dim);
    b.inflate(dim.text.base.size.x / 2, dy);
    b
}

fn angle_of(v: V2) -> EdaAngle {
    EdaAngle::from_vector(v)
}

/// `PCB_DIMENSION_BASE::GetShapes` after `Update`.
pub fn dimension_shapes(board: &Board, footprint: Option<&Footprint>, dim: &Dimension) -> Vec<DimShape> {
    let mut shapes = Vec::new();
    let pen_width = dim.text.base.effective_pen_width();
    let arrow_length = dim.arrow_length;
    let (start, end) = (dim.start, dim.end);
    let inward = dim.arrow_direction == ArrowDirection::Inward;
    match dim.kind {
        DimensionKind::Aligned { height, extension_height } => {
            let dimension = end - start;
            let extension = if height > 0 { V2::new(-dimension.y, dimension.x) } else { V2::new(dimension.y, -dimension.x) };
            let ext_len = height.abs() - dim.extension_offset + extension_height;
            for p in [start, end] {
                let ext_start = p + extension.resize(dim.extension_offset);
                shapes.push(DimShape::Segment(ext_start, ext_start + extension.resize(ext_len)));
            }
            let distance = extension.resize(height) * sign(height);
            let (cross_start, cross_end) = (start + distance, end + distance);
            let text_box = inflated_text_box(board, footprint, dim, -pen_width);
            collect_knocked_out_segments(&poly_box(dim, &text_box), &Seg::new(cross_start, cross_end), &mut shapes);
            let angle = angle_of(dimension);
            if inward {
                let length = arrow_length * INWARD_ARROW_LENGTH_TO_HEAD_RATIO;
                draw_an_arrow(&mut shapes, arrow_length, cross_start, angle + ANGLE_180, length);
                draw_an_arrow(&mut shapes, arrow_length, cross_end, angle, length);
            } else {
                draw_an_arrow(&mut shapes, arrow_length, cross_start, angle, 0);
                draw_an_arrow(&mut shapes, arrow_length, cross_end, angle + ANGLE_180, 0);
            }
        }
        DimensionKind::Orthogonal { height, extension_height, vertical } => {
            let mut extension = if vertical { V2::new(height, 0) } else { V2::new(0, height) };
            let ext_len = height.abs() - dim.extension_offset + extension_height;
            let ext_start = start + extension.resize(dim.extension_offset);
            shapes.push(DimShape::Segment(ext_start, ext_start + extension.resize(ext_len)));
            let cross_start = start + extension.resize(height) * sign(height);
            let cross_end = if vertical { V2::new(cross_start.x, end.y) } else { V2::new(end.x, cross_start.y) };
            extension = if vertical { V2::new(end.x - cross_end.x, 0) } else { V2::new(0, end.y - cross_end.y) };
            let ext_len = extension.euclidean_norm() - dim.extension_offset + extension_height;
            let ext_start = cross_end - extension.resize(extension_height);
            shapes.push(DimShape::Segment(ext_start, ext_start + extension.resize(ext_len)));
            let text_box = inflated_text_box(board, footprint, dim, pen_width);
            collect_knocked_out_segments(&poly_box(dim, &text_box), &Seg::new(cross_start, cross_end), &mut shapes);
            let angle = angle_of(cross_end - cross_start);
            if inward {
                let length = arrow_length * INWARD_ARROW_LENGTH_TO_HEAD_RATIO;
                draw_an_arrow(&mut shapes, arrow_length, cross_start, angle + ANGLE_180, length);
                draw_an_arrow(&mut shapes, arrow_length, cross_end, angle, length);
            } else {
                draw_an_arrow(&mut shapes, arrow_length, cross_start, angle, 0);
                draw_an_arrow(&mut shapes, arrow_length, cross_end, angle + ANGLE_180, 0);
            }
        }
        DimensionKind::Leader { text_border } => {
            let text_box = inflated_text_box(board, footprint, dim, pen_width * 2);
            let poly = poly_box(dim, &text_box);
            let first_line = end - start;
            let line_start = start + first_line.resize(dim.extension_offset);
            let arrow_seg = Seg::new(start, end);
            let text_seg = Seg::new(end, dim.text.base.pos);
            let radius = (text_box.width() as f64 / 2.0 - pen_width as f64 / 2.0) as i32;
            let (arrow_seg_end, text_seg_end) = if text_border == DIM_TEXT_BORDER_CIRCLE {
                let circle = Circle::new(text_box.centre(), radius);
                (seg_circle_intersection(&circle, &arrow_seg), seg_circle_intersection(&circle, &text_seg))
            } else {
                (seg_poly_intersection(&poly, &arrow_seg, true), seg_poly_intersection(&poly, &text_seg, true))
            };
            let arrow_seg_end = arrow_seg_end.unwrap_or(end);
            shapes.push(DimShape::Segment(line_start, arrow_seg_end));
            draw_an_arrow(&mut shapes, arrow_length, line_start, angle_of(first_line), 0);
            if !dim.text.base.text.is_empty() {
                if text_border == DIM_TEXT_BORDER_RECTANGLE {
                    let chain = poly.coutline(0);
                    for ii in 0..chain.segment_count() {
                        let seg = chain.csegment(ii);
                        shapes.push(DimShape::Segment(seg.a, seg.b));
                    }
                } else if text_border == DIM_TEXT_BORDER_CIRCLE {
                    shapes.push(DimShape::Circle(text_box.centre(), radius));
                }
            }
            if let Some(text_end) = text_seg_end {
                if arrow_seg_end == end {
                    shapes.push(DimShape::Segment(end, text_end));
                }
            }
        }
        DimensionKind::Radial { leader_length } => {
            let mut center_arm = V2::new(0, arrow_length);
            shapes.push(DimShape::Segment(start - center_arm, start + center_arm));
            center_arm = rotated(center_arm, -ANGLE_90);
            shapes.push(DimShape::Segment(start - center_arm, start + center_arm));
            let text_box = inflated_text_box(board, footprint, dim, pen_width);
            let poly = poly_box(dim, &text_box);
            let radial = (end - start).resize(leader_length);
            let arrow_seg = Seg::new(end, end + radial);
            let text_seg = Seg::new(arrow_seg.b, dim.text.base.pos);
            collect_knocked_out_segments(&poly, &arrow_seg, &mut shapes);
            collect_knocked_out_segments(&poly, &text_seg, &mut shapes);
            draw_an_arrow(&mut shapes, arrow_length, end, angle_of(radial), 0);
        }
        DimensionKind::Center => {
            let mut arm = end - start;
            shapes.push(DimShape::Segment(start - arm, start + arm));
            arm = rotated(arm, -ANGLE_90);
            shapes.push(DimShape::Segment(start - arm, start + arm));
        }
    }
    shapes
}

fn rotated(v: V2, angle: EdaAngle) -> V2 {
    let mut p = v;
    trigo::rotate_point(&mut p, angle);
    p
}
