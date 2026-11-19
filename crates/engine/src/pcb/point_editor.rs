// Port of KiCad 10.0.8 common/tool/point_editor_behavior.cpp, the contour walk of common/tool/edit_points.cpp, and the
// RECTANGLE_POINT_EDIT_BEHAVIOR of pcbnew/tools/pcb_point_editor.cpp.

use crate::geom::seg::Seg;
use crate::geom::vector2d::{V2D, ECOORD_MAX};
use crate::geom::V2;

use super::polyline::{LineChain, SHAPE_IS_PT};
use super::shape::{EdaShape, ShapeType};
use super::units::{ki_round, mils_to_iu};

const DRAW_ARC_CENTER_MAX_ANGLE: f64 = 50.0;

/// `EDIT_LINE`: a side between two edit points. An indicator line has no centre point and is not dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditLine {
    pub origin: usize,
    pub end: usize,
    pub has_center_point: bool,
}

/// `EDIT_POINTS`: the handles of one item, its sides, and the last point of each contour.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditPoints {
    pub points: Vec<V2>,
    pub lines: Vec<EditLine>,
    contours: Vec<usize>,
    swap_x: bool,
    swap_y: bool,
}

/// The handle that moves: a point, or the centre of a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edited {
    Point(usize),
    Line(usize),
}

/// `ARC_EDIT_MODE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArcEditMode {
    KeepCenterAdjustAngleRadius,
    KeepCenterEndsAdjustAngle,
    KeepEndpointsOrStartDirection,
}

impl EditPoints {
    fn add_point(&mut self, point: V2) {
        self.points.push(point);
    }

    fn add_line(&mut self, origin: usize, end: usize) {
        self.lines.push(EditLine { origin, end, has_center_point: true });
    }

    fn add_indicator_line(&mut self, origin: usize, end: usize) {
        self.lines.push(EditLine { origin, end, has_center_point: false });
    }

    fn add_break(&mut self) {
        self.contours.push(self.points.len() - 1);
    }

    fn contour_start_idx(&self, point: usize) -> usize {
        let mut last = 0;
        for &index in &self.contours {
            if index >= point {
                return last;
            }
            last = index + 1;
        }
        last
    }

    fn is_contour_end(&self, point: usize) -> bool {
        for &index in &self.contours {
            if index == point {
                return true;
            }
            if index > point {
                break;
            }
        }
        point + 1 == self.points.len()
    }

    /// Whether the handle exists and can be dragged.
    pub fn has(&self, edited: Edited) -> bool {
        match edited {
            Edited::Point(index) => index < self.points.len(),
            Edited::Line(index) => self.lines.get(index).is_some_and(|line| line.has_center_point),
        }
    }

    /// `EDIT_POINT::GetPosition`; a side's position is its centre.
    pub fn position(&self, edited: Edited) -> V2 {
        match edited {
            Edited::Point(index) => self.points[index],
            Edited::Line(index) => {
                let line = self.lines[index];
                self.points[line.origin] / 2.0 + self.points[line.end] / 2.0
            }
        }
    }

    /// `EDIT_POINT::SetPosition`; a side moves both its ends by the same offset.
    pub fn set_position(&mut self, edited: Edited, position: V2) {
        match edited {
            Edited::Point(index) => self.points[index] = position,
            Edited::Line(index) => {
                let difference = position - self.position(edited);
                let line = self.lines[index];
                self.points[line.origin] = self.points[line.origin] + difference;
                self.points[line.end] = self.points[line.end] + difference;
            }
        }
    }
}

/// `POLYGON_POINT_EDIT_BEHAVIOR::BuildForPolyOutline`: every vertex of the contours in order, and a side from each
/// vertex to the next one of its contour.
pub fn build_for_poly_outline<'a>(contours: impl Iterator<Item = &'a LineChain>) -> EditPoints {
    let mut points = EditPoints::default();
    for chain in contours {
        for (index, &point) in chain.points.iter().enumerate() {
            points.add_point(point);
            if index + 1 == chain.points.len() {
                points.add_break();
            }
        }
    }
    let count = points.points.len();
    if count == 0 {
        return points;
    }
    for i in 0..count - 1 {
        if points.is_contour_end(i) {
            points.add_line(i, points.contour_start_idx(i));
        } else {
            points.add_line(i, i + 1);
        }
    }
    points.add_line(count - 1, points.contour_start_idx(count - 1));
    points
}

/// `POLYGON_POINT_EDIT_BEHAVIOR::UpdateOutlineFromPoints`: `SHAPE_POLY_SET::SetVertex` of every vertex.
pub fn update_outline_from_points<'a>(contours: impl Iterator<Item = &'a mut LineChain>, points: &EditPoints) {
    let mut global = 0;
    for chain in contours {
        for index in 0..chain.points.len() {
            set_point(chain, index, points.points[global]);
            global += 1;
        }
    }
}

/// `SHAPE_LINE_CHAIN::SetPoint`: an arc that the point belongs to becomes plain points.
fn set_point(chain: &mut LineChain, index: usize, position: V2) {
    chain.points[index] = position;
    let first = chain.shapes[index].0;
    if first != SHAPE_IS_PT {
        convert_arc(chain, first);
    }
    let second = chain.shapes[index].1;
    if second != SHAPE_IS_PT {
        convert_arc(chain, second);
    }
}

/// `SHAPE_LINE_CHAIN::convertArc`.
fn convert_arc(chain: &mut LineChain, arc: isize) {
    if arc as usize >= chain.arcs.len() {
        return;
    }
    for shape in &mut chain.shapes {
        for index in [&mut shape.0, &mut shape.1] {
            if *index == arc {
                *index = SHAPE_IS_PT;
            }
            if *index > arc {
                *index -= 1;
            }
        }
        if shape.1 != SHAPE_IS_PT && shape.0 == SHAPE_IS_PT {
            std::mem::swap(&mut shape.0, &mut shape.1);
        }
    }
    chain.arcs.remove(arc as usize);
}

const SEGMENT_START: usize = 0;
const SEGMENT_END: usize = 1;
const CIRC_CENTER: usize = 0;
const CIRC_END: usize = 1;
const BEZIER_START: usize = 0;
const BEZIER_CTRL_PT1: usize = 1;
const BEZIER_CTRL_PT2: usize = 2;
const BEZIER_END: usize = 3;
const ARC_START: usize = 0;
const ARC_MID: usize = 1;
const ARC_END: usize = 2;
const ARC_CENTER: usize = 3;
const RECT_TOP_LEFT: usize = 0;
const RECT_TOP_RIGHT: usize = 1;
const RECT_BOT_RIGHT: usize = 2;
const RECT_BOT_LEFT: usize = 3;
const RECT_CENTER: usize = 4;
const RECT_RADIUS: usize = 5;
const RECT_TOP: usize = 0;
const RECT_RIGHT: usize = 1;
const RECT_BOT: usize = 2;
const RECT_LEFT: usize = 3;

/// `MakePoints` of the behaviour that `PCB_POINT_EDITOR::makePoints` picks for a graphic shape.
pub fn make_shape_points(shape: &EdaShape, max_error: i32) -> EditPoints {
    let mut points = EditPoints::default();
    match shape.shape {
        ShapeType::Segment => {
            points.add_point(shape.start);
            points.add_point(shape.end);
        }
        ShapeType::Rectangle => return make_rectangle_points(shape, max_error),
        ShapeType::Arc => {
            points.add_point(shape.start);
            points.add_point(shape.arc_mid());
            points.add_point(shape.end);
            points.add_point(shape.arc_center);
            points.add_indicator_line(ARC_CENTER, ARC_START);
            points.add_indicator_line(ARC_CENTER, ARC_END);
        }
        ShapeType::Circle => {
            points.add_point(shape.shape_center(max_error));
            points.add_point(shape.end);
        }
        ShapeType::Poly => return build_for_poly_outline(shape.poly.iter().flatten()),
        ShapeType::Bezier => {
            points.add_point(shape.start);
            points.add_point(shape.bezier_c1);
            points.add_point(shape.bezier_c2);
            points.add_point(shape.end);
            points.add_indicator_line(BEZIER_START, BEZIER_CTRL_PT1);
            points.add_indicator_line(BEZIER_CTRL_PT2, BEZIER_END);
        }
    }
    points
}

/// `RECTANGLE_POINT_EDIT_BEHAVIOR::MakePoints`.
fn make_rectangle_points(shape: &EdaShape, max_error: i32) -> EditPoints {
    let mut points = EditPoints::default();
    let (mut top_left, mut bot_right) = (shape.start, shape.end);
    points.swap_x = top_left.x > bot_right.x;
    points.swap_y = top_left.y > bot_right.y;
    if points.swap_x {
        std::mem::swap(&mut top_left.x, &mut bot_right.x);
    }
    if points.swap_y {
        std::mem::swap(&mut top_left.y, &mut bot_right.y);
    }
    points.add_point(top_left);
    points.add_point(V2::new(bot_right.x, top_left.y));
    points.add_point(bot_right);
    points.add_point(V2::new(top_left.x, bot_right.y));
    points.add_point(shape.shape_center(max_error));
    points.add_point(V2::new(bot_right.x - shape.corner_radius, top_left.y));
    points.add_line(RECT_TOP_LEFT, RECT_TOP_RIGHT);
    points.add_line(RECT_TOP_RIGHT, RECT_BOT_RIGHT);
    points.add_line(RECT_BOT_RIGHT, RECT_BOT_LEFT);
    points.add_line(RECT_BOT_LEFT, RECT_TOP_LEFT);
    points
}

/// `UpdateItem` of the behaviour of a graphic shape, after the edited handle moved. `cursor` is where the cursor is,
/// which the arc behaviour reads.
pub fn update_shape(shape: &mut EdaShape, edited: Edited, points: &mut EditPoints, cursor: V2, arc_mode: ArcEditMode, max_error: i32) {
    let p = |index: usize| points.points[index];
    match shape.shape {
        ShapeType::Segment => {
            if edited == Edited::Point(SEGMENT_START) {
                shape.start = p(SEGMENT_START);
            } else if edited == Edited::Point(SEGMENT_END) {
                shape.end = p(SEGMENT_END);
            }
        }
        ShapeType::Rectangle => update_rectangle(shape, edited, points, max_error),
        ShapeType::Arc => update_arc(shape, edited, [p(ARC_START), p(ARC_MID), p(ARC_END), p(ARC_CENTER)], cursor, arc_mode),
        ShapeType::Circle => {
            if edited == Edited::Point(CIRC_CENTER) {
                shape.start = p(CIRC_CENTER);
            } else {
                shape.end = p(CIRC_END);
            }
        }
        ShapeType::Poly => update_outline_from_points(shape.poly.iter_mut().flatten(), points),
        ShapeType::Bezier => match edited {
            Edited::Point(BEZIER_START) => shape.start = p(BEZIER_START),
            Edited::Point(BEZIER_CTRL_PT1) => shape.bezier_c1 = p(BEZIER_CTRL_PT1),
            Edited::Point(BEZIER_CTRL_PT2) => shape.bezier_c2 = p(BEZIER_CTRL_PT2),
            Edited::Point(BEZIER_END) => shape.end = p(BEZIER_END),
            _ => {}
        },
    }
}

/// `RECTANGLE_POINT_EDIT_BEHAVIOR::UpdateItem` with `PinEditedCorner`, for a shape whose top left is its start.
fn update_rectangle(shape: &mut EdaShape, edited: Edited, points: &mut EditPoints, max_error: i32) {
    let (swap_x, swap_y) = (points.swap_x, points.swap_y);
    let set_left = |shape: &mut EdaShape, left: i32| if swap_x { shape.end.x = left } else { shape.start.x = left };
    let set_right = |shape: &mut EdaShape, right: i32| if swap_x { shape.start.x = right } else { shape.end.x = right };
    let set_top = |shape: &mut EdaShape, top: i32| if swap_y { shape.end.y = top } else { shape.start.y = top };
    let set_bottom = |shape: &mut EdaShape, bottom: i32| if swap_y { shape.start.y = bottom } else { shape.end.y = bottom };

    let mut top_left = points.points[RECT_TOP_LEFT];
    let mut top_right = points.points[RECT_TOP_RIGHT];
    let mut bot_left = points.points[RECT_BOT_LEFT];
    let mut bot_right = points.points[RECT_BOT_RIGHT];
    pin_edited_corner(edited, &mut top_left, &mut top_right, &mut bot_left, &mut bot_right);

    let corner = [RECT_TOP_LEFT, RECT_TOP_RIGHT, RECT_BOT_RIGHT, RECT_BOT_LEFT].map(Edited::Point).contains(&edited);
    if corner {
        set_top(shape, top_left.y);
        set_left(shape, top_left.x);
        set_right(shape, bot_right.x);
        set_bottom(shape, bot_right.y);
    } else if edited == Edited::Point(RECT_CENTER) {
        let move_vector = points.points[RECT_CENTER] - shape.shape_center(max_error);
        shape.move_by(move_vector);
    } else if edited == Edited::Point(RECT_RADIUS) {
        let width = (bot_right.x - top_left.x).abs();
        let height = (bot_right.y - top_left.y).abs();
        let max_radius = width.min(height) / 2;
        let x = points.points[RECT_RADIUS].x.clamp(bot_right.x - max_radius, bot_right.x);
        points.points[RECT_RADIUS] = V2::new(x, top_left.y);
        shape.set_corner_radius(bot_right.x - x);
    } else if edited == Edited::Line(RECT_TOP) {
        set_top(shape, top_left.y);
    } else if edited == Edited::Line(RECT_LEFT) {
        set_left(shape, top_left.x);
    } else if edited == Edited::Line(RECT_BOT) {
        set_bottom(shape, bot_right.y);
    } else if edited == Edited::Line(RECT_RIGHT) {
        set_right(shape, bot_right.x);
    }
}

/// `RECTANGLE_POINT_EDIT_BEHAVIOR::PinEditedCorner` without a hole: the edited corner stays a mil inside the opposite
/// one, and drags the corners beside it.
fn pin_edited_corner(edited: Edited, top_left: &mut V2, top_right: &mut V2, bot_left: &mut V2, bot_right: &mut V2) {
    let min_width = mils_to_iu(1.0);
    let min_height = mils_to_iu(1.0);
    match edited {
        Edited::Point(RECT_TOP_LEFT) => {
            top_left.x = top_left.x.min(bot_right.x - min_width);
            top_left.y = top_left.y.min(bot_right.y - min_height);
            top_right.y = top_left.y;
            bot_left.x = top_left.x;
        }
        Edited::Point(RECT_TOP_RIGHT) => {
            top_right.x = top_right.x.max(bot_left.x + min_width);
            top_right.y = top_right.y.min(bot_left.y - min_height);
            top_left.y = top_right.y;
            bot_right.x = top_right.x;
        }
        Edited::Point(RECT_BOT_LEFT) => {
            bot_left.x = bot_left.x.min(top_right.x - min_width);
            bot_left.y = bot_left.y.max(top_right.y + min_height);
            bot_right.y = bot_left.y;
            top_left.x = bot_left.x;
        }
        Edited::Point(RECT_BOT_RIGHT) => {
            bot_right.x = bot_right.x.max(top_left.x + min_width);
            bot_right.y = bot_right.y.max(top_left.y + min_height);
            bot_left.y = bot_right.y;
            top_right.x = bot_right.x;
        }
        Edited::Line(RECT_TOP) => top_left.y = top_left.y.min(bot_right.y - min_height),
        Edited::Line(RECT_LEFT) => top_left.x = top_left.x.min(bot_right.x - min_width),
        Edited::Line(RECT_BOT) => bot_right.y = bot_right.y.max(top_left.y + min_height),
        Edited::Line(RECT_RIGHT) => bot_right.x = bot_right.x.max(top_left.x + min_width),
        _ => {}
    }
}

/// `EDA_ARC_POINT_EDIT_BEHAVIOR::UpdateItem`.
fn update_arc(arc: &mut EdaShape, edited: Edited, [start, mid, end, center]: [V2; 4], cursor: V2, mode: ArcEditMode) {
    match edited {
        Edited::Point(ARC_CENTER) => match mode {
            ArcEditMode::KeepEndpointsOrStartDirection => edit_arc_center_keep_endpoints(arc, center, start, end),
            ArcEditMode::KeepCenterAdjustAngleRadius | ArcEditMode::KeepCenterEndsAdjustAngle => {
                let move_vector = center - arc.arc_center;
                let (start, mid, end) = (arc.start + move_vector, arc.arc_mid() + move_vector, arc.end + move_vector);
                arc.set_arc_geometry(start, mid, end);
            }
        },
        Edited::Point(ARC_MID) => match mode {
            ArcEditMode::KeepEndpointsOrStartDirection => edit_arc_mid_keep_endpoints(arc, start, end, cursor),
            ArcEditMode::KeepCenterEndsAdjustAngle | ArcEditMode::KeepCenterAdjustAngleRadius => {
                edit_arc_mid_keep_center(arc, center, start, end, cursor)
            }
        },
        Edited::Point(ARC_START) | Edited::Point(ARC_END) => match mode {
            ArcEditMode::KeepCenterAdjustAngleRadius => edit_arc_endpoint_keep_center(arc, center, start, end),
            ArcEditMode::KeepCenterEndsAdjustAngle => edit_arc_endpoint_keep_center_and_radius(arc, center, start, end),
            ArcEditMode::KeepEndpointsOrStartDirection => edit_arc_endpoint_keep_tangent(arc, center, start, mid, end),
        },
        _ => {}
    }
}

fn d(v: V2) -> V2D {
    V2D::new(v.x as f64, v.y as f64)
}

/// `editArcEndpointKeepTangent`: the end that moves keeps the tangent at the other end.
fn edit_arc_endpoint_keep_tangent(arc: &mut EdaShape, center: V2, start: V2, mid: V2, end: V2) {
    let (p1, p2, p3, moving_start) = if start != arc.start {
        (end, start, mid, true)
    } else if end != arc.end {
        (start, end, mid, false)
    } else {
        return;
    };
    let mut v1 = d(p1 - center);
    let mut v2 = d(p2 - center);
    let v3 = d(p3 - center);
    if v1.euclidean_norm() == 0.0 || v2.euclidean_norm() == 0.0 {
        return;
    }
    let u1 = v1 / v1.euclidean_norm();
    let mut u2 = v3 - u1 * (u1.x * v3.x + u1.y * v3.y);
    u2 = u2 / u2.euclidean_norm();
    let det = u1.x * u2.y - u2.x * u1.y;
    if det == 0.0 {
        return;
    }
    v1 = V2D::new(v1.x * u2.y - v1.y * u2.x, -v1.x * u1.y + v1.y * u1.x) / det;
    v2 = V2D::new(v2.x * u2.y - v2.y * u2.x, -v2.x * u1.y + v2.y * u1.x) / det;
    let r = v1.euclidean_norm();
    if v2.x == r {
        return;
    }
    let mut arc_valid = true;
    let transform_circle = v2.x > r;
    if transform_circle {
        v2.x = 2.0 * r - v2.x;
    }
    let delta = (r * r - v2.x * v2.x - v2.y * v2.y) / (2.0 * v2.x - 2.0 * r);
    if (v2.y / (r - v2.x)).abs() > DRAW_ARC_CENTER_MAX_ANGLE {
        arc_valid = false;
    }
    if !delta.is_finite() {
        arc_valid = false;
    }
    let v4 = if transform_circle { V2D::new(2.0 * r + delta, 0.0) } else { V2D::new(-delta, 0.0) };
    let v4 = V2D::new(v4.x * u1.x + v4.y * u2.x, v4.x * u1.y + v4.y * u2.y);
    let new_center = (v4 + d(center)).to_v2();
    if arc_valid {
        arc.arc_center = new_center;
        if moving_start {
            arc.start = start;
        } else {
            arc.end = end;
        }
    }
}

/// `editArcCenterKeepEndpoints`: the centre goes to the point of the chord's perpendicular bisector that is level
/// with it, horizontally or vertically, whichever is nearer.
fn edit_arc_center_keep_endpoints(arc: &mut EdaShape, center: V2, start: V2, end: V2) {
    const SNAP_EPSILON_SQ: i64 = 4;
    let m = start / 2.0 + end / 2.0;
    let perp = (end - start).perpendicular().resize(i32::MAX / 2);
    let legal = Seg::new(m - perp, m + perp);
    let tests = [Seg::new(center, center + V2::new(1, 0)), Seg::new(center, center + V2::new(0, 1))];
    let mut candidates = vec![legal.a, legal.b];
    for test in &tests {
        if let Some(vec) = legal.intersect_lines(test) {
            if legal.squared_distance(vec) <= SNAP_EPSILON_SQ {
                candidates.push(vec);
            }
        }
    }
    let mut nearest = None;
    let mut min_d_sq = ECOORD_MAX;
    for pt in candidates {
        let d_sq = (pt - center).squared_euclidean_norm();
        if d_sq < min_d_sq - SNAP_EPSILON_SQ {
            min_d_sq = d_sq;
            nearest = Some(pt);
        }
    }
    if let Some(nearest) = nearest {
        arc.arc_center = nearest;
    }
}

/// `KI_ARC_EDIT::EditArcEndpointKeepCenter`: both ends go to the radius of the end that moved.
fn edit_arc_endpoint_keep_center(arc: &mut EdaShape, center: V2, start: V2, end: V2) {
    let min_radius = mils_to_iu(1.0);
    let (prev_p1, mut p1, mut p2, moving_start) = if start != arc.start { (arc.start, start, end, true) } else { (arc.end, end, start, false) };
    p1 = p1 - center;
    p2 = p2 - center;
    if p1 == V2::ZERO {
        p1 = prev_p1 - center;
    }
    if p2 == V2::ZERO {
        p2 = V2::new(1, 0);
    }
    let radius = (p1.euclidean_norm() as f64).max(min_radius as f64);
    p1 = center + p1.resize(ki_round(radius));
    p2 = center + p2.resize(ki_round(radius));
    arc.arc_center = center;
    if moving_start {
        arc.start = p1;
        arc.end = p2;
    } else {
        arc.start = p2;
        arc.end = p1;
    }
}

/// `editArcEndpointKeepCenterAndRadius`: the end that moved goes back to the circle.
fn edit_arc_endpoint_keep_center_and_radius(arc: &mut EdaShape, center: V2, start: V2, end: V2) {
    let (p1, moving_start) = if start != arc.start { (start, true) } else { (end, false) };
    let p1 = center + (p1 - center).resize(arc.radius());
    if moving_start {
        arc.start = p1;
    } else {
        arc.end = p1;
    }
}

/// `KI_ARC_EDIT::EditArcMidKeepCenter`: both ends go to the radius of the cursor.
fn edit_arc_mid_keep_center(arc: &mut EdaShape, center: V2, start: V2, end: V2, cursor: V2) {
    let min_radius = mils_to_iu(1.0);
    let radius = ki_round(((cursor - center).euclidean_norm() as f64).max(min_radius as f64));
    arc.start = (start - center).resize(radius) + center;
    arc.end = (end - center).resize(radius) + center;
}

/// `editArcMidKeepEndpoints`: the mid point slides on the line from the chord's centre through the old mid point.
fn edit_arc_mid_keep_endpoints(arc: &mut EdaShape, start: V2, end: V2, cursor: V2) {
    let m = (start + end) / 2.0;
    let just_off = (start - end).euclidean_norm() / 100;
    let v = arc.arc_mid() - m;
    let legal = Seg::new(m + v.resize(just_off), m + v.resize(i32::MAX / 2));
    let mid = legal.nearest_point(cursor);
    arc.set_arc_geometry(start, mid, end);
}
