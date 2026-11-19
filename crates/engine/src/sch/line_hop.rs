// Port of KiCad 10.0.8 eeschema/sch_line.cpp (ShouldHopOver, BuildWireWithHopShape) and of the loop over the wire
// shape in eeschema/sch_screen.cpp (SCH_SCREEN::Plot) and eeschema/sch_painter.cpp (SCH_PAINTER::draw( SCH_LINE )).

use std::f64::consts::PI;

use crate::geom::seg::Seg;
use crate::geom::stl_sort::sort_by;
use crate::geom::util::ki_round;
use crate::geom::V2;

use super::items::{Line, LineLayer};

/// A `VECTOR3I` of `BuildWireWithHopShape`: `z` is the arc flag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WireShapePoint {
    pub pos: V2,
    pub arc: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WirePiece {
    Segment(V2, V2),
    Arc(V2, V2, V2),
}

fn is_wire_or_bus(line: &Line) -> bool {
    matches!(line.layer, LineLayer::Wire | LineLayer::Bus)
}

fn is_end_point(line: &Line, point: V2) -> bool {
    point == line.start || point == line.end
}

/// `SCH_LINE::ShouldHopOver`.
pub fn should_hop_over(line: &Line, candidate: &Line) -> bool {
    let is_me_vertical = line.end.x == line.start.x;
    let is_candidate_vertical = candidate.end.x == candidate.start.x;
    if is_me_vertical && !is_candidate_vertical {
        return false;
    }
    if is_candidate_vertical && !is_me_vertical {
        return true;
    }
    let slope_me = (line.end.y - line.start.y) as f64 / (line.end.x - line.start.x) as f64;
    let slope_candidate = (candidate.end.y - candidate.start.y) as f64 / (candidate.end.x - candidate.start.x) as f64;
    if slope_me.abs() == slope_candidate.abs() {
        return slope_me < slope_candidate;
    }
    slope_me.abs() < slope_candidate.abs()
}

/// `SCH_LINE::BuildWireWithHopShape`. `overlapping` yields the lines of `Items().Overlapping( SCH_LINE_T,
/// GetBoundingBox() )` in the order of the screen's R-tree.
pub fn build_wire_with_hop_shape<'a>(line: &Line, overlapping: impl IntoIterator<Item = &'a Line>, arc_radius: f64) -> Vec<WireShapePoint> {
    let point = |pos: V2, arc: bool| WireShapePoint { pos, arc };
    if !is_wire_or_bus(line) {
        return vec![point(line.start, false), point(line.end, false)];
    }
    let current_segment = Seg::new(line.start, line.end);
    let mut intersections: Vec<V2> = Vec::new();
    for existing in overlapping.into_iter().filter(|existing| is_wire_or_bus(existing)) {
        if existing.start == line.start && existing.end == line.end {
            continue;
        }
        if !should_hop_over(line, existing) {
            continue;
        }
        if let Some(intersect) = current_segment.intersect(&Seg::new(existing.start, existing.end), true, false) {
            if is_end_point(line, intersect) || is_end_point(existing, intersect) {
                continue;
            }
            if intersections.last() != Some(&intersect) {
                intersections.push(intersect);
            }
        }
    }
    if intersections.is_empty() {
        return vec![point(line.start, false), point(line.end, false)];
    }
    let distance = |a: V2, b: V2| (((a.x - b.x) as f64).powi(2) + ((a.y - b.y) as f64).powi(2)).sqrt();
    sort_by(&mut intersections, |&a, &b| distance(line.start, a) < distance(line.start, b));
    let mut wire_shape = Vec::with_capacity(intersections.len() * 5 + 2);
    let mut current_start = line.start;
    let r = arc_radius;
    for hop_mid in intersections {
        let line_angle = ((line.end.y - line.start.y) as f64).atan2((line.end.x - line.start.x) as f64);
        let mut arc_angle = line_angle;
        if arc_angle < 0.0 {
            arc_angle += PI;
        } else if arc_angle >= PI {
            arc_angle -= PI;
        }
        let arc_mid_point = V2::new(hop_mid.x + (r * arc_angle.sin()) as i32, hop_mid.y - (r * arc_angle.cos()) as i32);
        let hop_offset = V2::new(ki_round(r * line_angle.cos()), ki_round(r * line_angle.sin()));
        let before_hop = hop_mid - hop_offset;
        let after_hop = hop_mid + hop_offset;
        wire_shape.push(point(current_start, false));
        wire_shape.push(point(before_hop, false));
        wire_shape.push(point(before_hop, true));
        wire_shape.push(point(arc_mid_point, true));
        wire_shape.push(point(after_hop, true));
        current_start = after_hop;
    }
    wire_shape.push(point(current_start, false));
    wire_shape.push(point(line.end, false));
    wire_shape
}

/// The pieces that `SCH_SCREEN::Plot` and `SCH_PAINTER::draw( SCH_LINE )` draw from a wire shape, in order.
pub fn wire_pieces(wire_shape: &[WireShapePoint]) -> Vec<WirePiece> {
    let mut pieces = Vec::new();
    let mut ii = 1;
    while ii < wire_shape.len() {
        let start = wire_shape[ii - 1].pos;
        if !wire_shape[ii - 1].arc {
            pieces.push(WirePiece::Segment(start, wire_shape[ii].pos));
        } else {
            let arc_middle = wire_shape[ii].pos;
            ii += 1;
            let arc_end = wire_shape[ii].pos;
            ii += 1;
            pieces.push(WirePiece::Arc(start, arc_middle, arc_end));
        }
        ii += 1;
    }
    pieces
}
