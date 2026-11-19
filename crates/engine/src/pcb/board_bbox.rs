// Port of KiCad 10.0.8 pcbnew/board.cpp (ComputeBoundingBox) with the GetBoundingBox of common/eda_shape.cpp
// (getBoundingBox, computeArcBBox), pcbnew/pcb_text.cpp, pcbnew/pcb_track.cpp and pcbnew/zone.cpp.

use crate::font::{Metrics, TextItem};
use crate::geom::box2::Box2I;
use crate::geom::shape_arc::ShapeArc;
use crate::geom::vector2d::V2L;
use crate::geom::V2;

use super::board::Board;
use super::item::Drawing;
use super::item_polygons::{bezier_points, geom_angle, rect_corners, shape_radius, shape_width};
use super::layer::*;
use super::shape::{EdaShape, ShapeType};
use super::text::Text;
use super::text_polygons::attributes;
use super::text_vars::shown_text;
use super::track::{BoardTrack, Via};
use super::trigo::{EdaAngle, ANGLE_0, ANGLE_180, ANGLE_90};
use super::zone::Zone;

/// `EDA_SHAPE::computeArcBBox`.
fn arc_bbox(shape: &EdaShape, bbox: &mut Box2I) {
    bbox.set_origin(shape.start);
    bbox.merge_point(shape.end);
    if shape.is_any_fill() {
        bbox.merge_point(shape.arc_center);
    }
    let radius = shape_radius(shape);
    let center = shape.arc_center;
    let (start, end) = shape.calc_arc_angles();
    let (t1, t2) = (start.normalized(), end.normalized());
    let points = [
        (ANGLE_0, V2::new(center.x.wrapping_add(radius), center.y)),
        (ANGLE_90, V2::new(center.x, center.y.wrapping_add(radius))),
        (ANGLE_180, V2::new(center.x.wrapping_sub(radius), center.y)),
        (EdaAngle(270.0), V2::new(center.x, center.y.wrapping_sub(radius))),
    ];
    for (angle, point) in points {
        let crosses = if t2 > t1 { t1 < angle && t2 > angle } else { t1 < angle || t2 > angle };
        if crosses {
            bbox.merge_point(point);
        }
    }
}

/// `EDA_SHAPE::getBoundingBox`.
pub fn shape_bbox(shape: &EdaShape, max_error: i32) -> Box2I {
    let mut bbox = Box2I::default();
    match shape.shape {
        ShapeType::Rectangle => {
            for corner in rect_corners(shape) {
                bbox.merge_point(corner);
            }
        }
        ShapeType::Segment => {
            bbox.set_origin(shape.start);
            bbox.set_end(shape.end);
        }
        ShapeType::Circle => {
            bbox.set_origin(shape.start);
            bbox.inflate_by(shape_radius(shape));
        }
        ShapeType::Arc => arc_bbox(shape, &mut bbox),
        ShapeType::Poly => {
            for polygon in &shape.poly {
                if let Some(outline) = polygon.first() {
                    for &p in &outline.points {
                        bbox.merge_point(p);
                    }
                }
            }
        }
        ShapeType::Bezier => {
            for p in bezier_points(shape, max_error) {
                bbox.merge_point(p);
            }
        }
    }
    bbox.inflate_by(shape_width(shape) / 2);
    bbox.normalize();
    bbox
}

/// `PCB_TEXT::GetBoundingBox`.
fn text_bbox(board: &Board, text: &Text) -> Box2I {
    let base = &text.base;
    let item = TextItem { shown_text: shown_text(board, None, text, 0), draw_pos: base.pos, attributes: attributes(base, base.angle) };
    let font_box = item.text_box(-1, &Metrics::DEFAULT);
    let rect = Box2I::new(font_box.pos, V2L::new(font_box.width, font_box.height));
    if base.angle.degrees() == 0.0 {
        return rect;
    }
    rect.bounding_box_rotated(base.pos, geom_angle(base.angle))
}

fn track_box(xmin: i32, ymin: i32, xmax: i32, ymax: i32, radius: i32) -> Box2I {
    let (xmin, ymin, xmax, ymax) = (xmin - radius, ymin - radius, xmax + radius, ymax + radius);
    Box2I::new(V2::new(xmin, ymin), V2L::new(xmax as i64 - xmin as i64 + 1, ymax as i64 - ymin as i64 + 1))
}

fn via_bbox(via: &Via) -> Box2I {
    let width = via.padstack.unique_layers().into_iter().map(|layer| via.padstack.copper_layer(layer).shape.size.x).fold(0, i32::max);
    let radius = (width + 1) / 2;
    track_box(via.pos.x, via.pos.y, via.pos.x, via.pos.y, radius)
}

/// `PCB_TRACK::GetBoundingBox` and `PCB_VIA::GetBoundingBox`.
fn board_track_bbox(track: &BoardTrack) -> Box2I {
    let track = match track {
        BoardTrack::Via(via) => return via_bbox(via),
        BoardTrack::Track(track) => track,
    };
    let radius = (track.width + 1) / 2;
    match track.mid {
        Some(mid) => {
            let bbox = ShapeArc::new(track.start, mid, track.end, track.width).bbox(0);
            track_box(bbox.left(), bbox.top(), bbox.right(), bbox.bottom(), radius)
        }
        None => track_box(
            track.start.x.min(track.end.x),
            track.start.y.min(track.end.y),
            track.start.x.max(track.end.x),
            track.start.y.max(track.end.y),
            radius,
        ),
    }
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
        bbox.merge(&shape_bbox(shape, max_error));
    }
    bbox
}

/// `BOARD::ComputeBoundingBox( false, true )` with every layer visible. `footprint_bbox` gives
/// `FOOTPRINT::GetBoundingBox( true )` by footprint index; without it the result is `None` when the board has a
/// footprint.
pub fn board_physical_bbox(board: &Board, footprint_bbox: Option<&dyn Fn(usize) -> Box2I>) -> Option<Box2I> {
    let physical = Lset::all_cu().or(Lset::of(&[F_SILKS, B_SILKS, F_MASK, B_MASK, F_PASTE, B_PASTE, F_ADHES, B_ADHES]));
    let mut bbox = Box2I::default();
    for drawing in &board.drawings {
        match drawing {
            Drawing::Shape(shape) if shape.layer_set().and(physical).any() => {
                bbox.merge(&shape_bbox(&shape.base, board.design.max_error));
            }
            Drawing::Text(text) if physical.contains(text.layer) => {
                bbox.merge(&text_bbox(board, text));
            }
            Drawing::Shape(_) | Drawing::Text(_) => {}
            _ => return None,
        }
    }
    if !board.footprints.is_empty() {
        let footprint_bbox = footprint_bbox?;
        for index in 0..board.footprints.len() {
            bbox.merge(&footprint_bbox(index));
        }
    }
    for track in &board.tracks {
        bbox.merge(&board_track_bbox(track));
    }
    for zone in &board.zones {
        if zone.layers.and(physical).any() {
            bbox.merge(&zone_bbox(zone));
        }
    }
    if !board.points.is_empty() {
        return None;
    }
    Some(bbox)
}
