// Port of KiCad 10.0.8 eeschema/tools/sch_point_editor.cpp: the points and the update of a schematic shape (RECTANGLE_POINT_EDIT_BEHAVIOR; the arc, circle, polygon and Bezier behaviours of common/tool/point_editor_behavior.cpp run with the schematic unit scale).

use crate::geom::V2;
use crate::pcb::point_editor::{ArcEditMode, EditPoints, Edited, build_for_poly_outline, make_shape_points, pin_edited_corner, update_shape};
use crate::pcb::polyline::{LineChain, SHAPE_IS_PT};
use crate::pcb::shape::{ArcMidData, EdaShape, ShapeType};

use super::shape::{ArcMidCache, Shape, ShapeKind};
use super::text::TextBox;

pub const MIL: i32 = 254;
const MAX_ERROR: i32 = 200;

const RECT_TOP_LEFT: usize = 0;
const RECT_TOP_RIGHT: usize = 1;
const RECT_BOT_LEFT: usize = 2;
const RECT_BOT_RIGHT: usize = 3;
const RECT_CENTER: usize = 4;
const RECT_RADIUS: usize = 5;
const RECT_TOP: usize = 0;
const RECT_RIGHT: usize = 1;
const RECT_BOT: usize = 2;
const RECT_LEFT: usize = 3;

pub fn edit_points(shape: &Shape) -> EditPoints {
    match shape.kind {
        ShapeKind::Rectangle => rectangle_points(&normalized(shape)),
        ShapeKind::Poly => polygon_points(&shape.points),
        _ => make_shape_points(&to_eda(shape), MAX_ERROR),
    }
}

pub fn polygon_points(points: &[V2]) -> EditPoints {
    build_for_poly_outline(std::iter::once(&chain(points)))
}

pub fn move_point(shape: &mut Shape, edited: Edited, to: V2, mode: ArcEditMode) -> bool {
    let mut points = edit_points(shape);
    if !points.has(edited) {
        return false;
    }
    points.set_position(edited, to);
    match shape.kind {
        ShapeKind::Rectangle => {
            *shape = normalized(shape);
            update_rectangle(shape, edited, &mut points);
        }
        ShapeKind::Poly => shape.points.clone_from(&points.points),
        _ => {
            let mut eda = to_eda(shape);
            update_shape(&mut eda, edited, &mut points, to, mode, MAX_ERROR, MIL);
            from_eda(shape, &eda);
        }
    }
    true
}

fn chain(points: &[V2]) -> LineChain {
    LineChain { points: points.to_vec(), shapes: vec![(SHAPE_IS_PT, SHAPE_IS_PT); points.len()], arcs: Vec::new(), closed: true }
}

fn normalized_corners(start: V2, end: V2) -> (V2, V2) {
    (V2::new(start.x.min(end.x), start.y.min(end.y)), V2::new(start.x.max(end.x), start.y.max(end.y)))
}

fn normalized(shape: &Shape) -> Shape {
    let mut out = shape.clone();
    (out.start, out.end) = normalized_corners(shape.start, shape.end);
    out
}

fn rectangle_points(rect: &Shape) -> EditPoints {
    rectangle_corners(rect.start, rect.end, rect.corner_radius)
}

fn rectangle_corners(top_left: V2, bot_right: V2, corner_radius: i32) -> EditPoints {
    let mut points = EditPoints::default();
    points.add_point(top_left);
    points.add_point(V2::new(bot_right.x, top_left.y));
    points.add_point(V2::new(top_left.x, bot_right.y));
    points.add_point(bot_right);
    points.add_point(V2::new(top_left.x.wrapping_add(bot_right.x) / 2, top_left.y.wrapping_add(bot_right.y) / 2));
    points.add_point(V2::new(bot_right.x - corner_radius, top_left.y));
    points.add_line(RECT_TOP_LEFT, RECT_TOP_RIGHT);
    points.add_line(RECT_TOP_RIGHT, RECT_BOT_RIGHT);
    points.add_line(RECT_BOT_RIGHT, RECT_BOT_LEFT);
    points.add_line(RECT_BOT_LEFT, RECT_TOP_LEFT);
    points
}

fn update_rectangle(rect: &mut Shape, edited: Edited, points: &mut EditPoints) {
    match edited {
        Edited::Point(RECT_CENTER) => {
            let old_center = V2::new(rect.start.x + (rect.end.x - rect.start.x) / 2, rect.start.y + (rect.end.y - rect.start.y) / 2);
            let move_vector = points.points[RECT_CENTER] - old_center;
            rect.start = rect.start + move_vector;
            rect.end = rect.end + move_vector;
        }
        Edited::Point(RECT_RADIUS) => {
            let (top_left, bot_right) = (points.points[RECT_TOP_LEFT], points.points[RECT_BOT_RIGHT]);
            let width = (bot_right.x - top_left.x).abs();
            let height = (bot_right.y - top_left.y).abs();
            let max_radius = width.min(height) / 2;
            let x = points.points[RECT_RADIUS].x.clamp(bot_right.x - max_radius, bot_right.x);
            points.points[RECT_RADIUS] = V2::new(x, top_left.y);
            rect.set_corner_radius(bot_right.x - x);
        }
        _ => update_edges(&mut rect.start, &mut rect.end, edited, points, V2::ZERO),
    }
}

fn update_edges(start: &mut V2, end: &mut V2, edited: Edited, points: &EditPoints, min_size: V2) {
    let mut top_left = points.points[RECT_TOP_LEFT];
    let mut top_right = points.points[RECT_TOP_RIGHT];
    let mut bot_left = points.points[RECT_BOT_LEFT];
    let mut bot_right = points.points[RECT_BOT_RIGHT];
    let pinned = match edited {
        Edited::Point(RECT_BOT_LEFT) => Edited::Point(3),
        Edited::Point(RECT_BOT_RIGHT) => Edited::Point(2),
        other => other,
    };
    pin_edited_corner(pinned, &mut top_left, &mut top_right, &mut bot_left, &mut bot_right, MIL.max(min_size.x), MIL.max(min_size.y));
    match edited {
        Edited::Point(RECT_TOP_LEFT | RECT_TOP_RIGHT | RECT_BOT_RIGHT | RECT_BOT_LEFT) => {
            *start = top_left;
            *end = bot_right;
        }
        Edited::Line(RECT_TOP) => start.y = top_left.y,
        Edited::Line(RECT_LEFT) => start.x = top_left.x,
        Edited::Line(RECT_BOT) => end.y = bot_right.y,
        Edited::Line(RECT_RIGHT) => end.x = bot_right.x,
        _ => {}
    }
}

pub fn text_box_points(text_box: &TextBox) -> EditPoints {
    let (start, end) = normalized_corners(text_box.start, text_box.end);
    rectangle_corners(start, end, 0)
}

pub fn move_text_box_point(text_box: &mut TextBox, edited: Edited, to: V2, min_size: V2) -> bool {
    let mut points = text_box_points(text_box);
    if !points.has(edited) {
        return false;
    }
    points.set_position(edited, to);
    (text_box.start, text_box.end) = normalized_corners(text_box.start, text_box.end);
    update_edges(&mut text_box.start, &mut text_box.end, edited, &points, min_size);
    true
}

fn to_eda(shape: &Shape) -> EdaShape {
    let kind = match shape.kind {
        ShapeKind::Rectangle => ShapeType::Rectangle,
        ShapeKind::Arc => ShapeType::Arc,
        ShapeKind::Circle => ShapeType::Circle,
        ShapeKind::Poly => ShapeType::Poly,
        ShapeKind::Bezier => ShapeType::Bezier,
    };
    let mut eda = EdaShape::new(kind);
    eda.start = shape.start;
    eda.end = shape.end;
    eda.arc_center = shape.arc_center;
    eda.bezier_c1 = shape.bezier_c1;
    eda.bezier_c2 = shape.bezier_c2;
    eda.corner_radius = shape.corner_radius;
    if let Some(cache) = shape.arc_mid {
        eda.arc_mid_data = ArcMidData { start: cache.start, end: cache.end, center: cache.center, mid: cache.mid };
    }
    eda
}

fn from_eda(shape: &mut Shape, eda: &EdaShape) {
    shape.start = eda.start;
    shape.end = eda.end;
    shape.arc_center = eda.arc_center;
    shape.bezier_c1 = eda.bezier_c1;
    shape.bezier_c2 = eda.bezier_c2;
    let data = eda.arc_mid_data;
    shape.arc_mid = (data != ArcMidData::default()).then_some(ArcMidCache { start: data.start, end: data.end, center: data.center, mid: data.mid });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kiid::Kiid;

    fn v(x: i32, y: i32) -> V2 {
        V2::new(x, y)
    }

    fn rect(start: V2, end: V2) -> Shape {
        let mut shape = Shape::new(ShapeKind::Rectangle, Kiid::random());
        shape.start = start;
        shape.end = end;
        shape
    }

    #[test]
    fn a_rectangle_follows_its_corners_pins_them_at_a_mil_and_a_side_moves_one_edge() {
        let mut shape = rect(v(0, 0), v(1000, 500));
        let before = edit_points(&shape);
        assert_eq!(before.points[..4], [v(0, 0), v(1000, 0), v(0, 500), v(1000, 500)]);
        assert_eq!(before.points[4], v(500, 250));

        assert!(move_point(&mut shape, Edited::Point(RECT_BOT_RIGHT), v(1200, 800), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!((shape.start, shape.end), (v(0, 0), v(1200, 800)));

        assert!(move_point(&mut shape, Edited::Point(RECT_TOP_LEFT), v(5000, 5000), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!((shape.start, shape.end), (v(1200 - MIL, 800 - MIL), v(1200, 800)), "the corner stops one mil from the opposite corner");

        let mut shape = rect(v(0, 0), v(1000, 500));
        assert!(move_point(&mut shape, Edited::Line(RECT_RIGHT), v(1400, 123), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!((shape.start, shape.end), (v(0, 0), v(1400, 500)), "the right side moves the right edge only");
        assert!(move_point(&mut shape, Edited::Point(RECT_CENTER), v(800, 400), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!((shape.start, shape.end), (v(100, 150), v(1500, 650)), "the centre moves the whole rectangle");
        assert!(move_point(&mut shape, Edited::Point(RECT_RADIUS), v(1500 - 90, 150), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!(shape.corner_radius, 90);
        assert!(!move_point(&mut shape, Edited::Point(9), v(0, 0), ArcEditMode::KeepCenterAdjustAngleRadius));
    }

    #[test]
    fn a_reversed_rectangle_is_normalized_before_its_points_are_listed() {
        let shape = rect(v(1000, 500), v(0, 0));
        assert_eq!(edit_points(&shape).points[RECT_TOP_LEFT], v(0, 0));
        let mut shape = shape;
        assert!(move_point(&mut shape, Edited::Point(RECT_BOT_RIGHT), v(1100, 600), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!((shape.start, shape.end), (v(0, 0), v(1100, 600)));
    }

    #[test]
    fn a_circle_an_arc_a_bezier_curve_and_a_polyline_move_the_point_that_is_dragged() {
        let mut circle = Shape::new(ShapeKind::Circle, Kiid::random());
        circle.start = v(0, 0);
        circle.end = v(500, 0);
        assert!(move_point(&mut circle, Edited::Point(1), v(0, 700), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!((circle.start, circle.end), (v(0, 0), v(0, 700)));

        let mut arc = Shape::new(ShapeKind::Arc, Kiid::random());
        arc.set_arc_geometry(v(1000, 0), v(0, 1000), v(-1000, 0));
        assert_eq!(arc.arc_center, v(0, 0));
        let points = edit_points(&arc).points;
        assert_eq!(points, [v(1000, 0), v(0, 1000), v(-1000, 0), v(0, 0)], "start, midpoint, end and centre");
        assert!(move_point(&mut arc, Edited::Point(1), v(0, 2000), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!(arc.arc_center, v(0, 0));
        assert_eq!((arc.start, arc.end), (v(2000, 0), v(-2000, 0)), "the mode that keeps the centre grows the radius to the cursor");
        assert!(move_point(&mut arc, Edited::Point(3), v(10, 20), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!((arc.start, arc.end), (v(2010, 20), v(-1990, 20)));

        let mut bezier = Shape::new(ShapeKind::Bezier, Kiid::random());
        (bezier.start, bezier.bezier_c1, bezier.bezier_c2, bezier.end) = (v(0, 0), v(100, 300), v(400, 300), v(500, 0));
        assert!(move_point(&mut bezier, Edited::Point(2), v(450, 350), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!(bezier.bezier_c2, v(450, 350));

        let mut poly = Shape::new(ShapeKind::Poly, Kiid::random());
        poly.points = vec![v(0, 0), v(1000, 0), v(1000, 1000), v(0, 1000)];
        assert_eq!(edit_points(&poly).lines.len(), 4, "a side joins the last corner to the first");
        assert!(move_point(&mut poly, Edited::Point(2), v(1200, 1100), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!(poly.points[2], v(1200, 1100));
        assert!(move_point(&mut poly, Edited::Line(0), v(500, 100), ArcEditMode::KeepCenterAdjustAngleRadius));
        assert_eq!(poly.points[..2], [v(0, 100), v(1000, 100)], "a side moves both its corners");
    }

    #[test]
    fn a_text_box_keeps_the_height_of_its_text_and_has_no_centre_or_radius_effect() {
        use super::super::text::TextBoxLayer;
        let mut text_box = TextBox::new(TextBoxLayer::Notes, Kiid::random());
        text_box.start = v(1000, 500);
        text_box.end = v(0, 0);
        let min = v(0, 800);
        assert_eq!(text_box_points(&text_box).points[RECT_TOP_LEFT], v(0, 0), "the corners are normalized");
        assert!(move_text_box_point(&mut text_box, Edited::Point(RECT_BOT_RIGHT), v(1200, 300), min));
        assert_eq!((text_box.start, text_box.end), (v(0, 0), v(1200, 800)), "the box stays as high as its text");
        assert!(move_text_box_point(&mut text_box, Edited::Point(RECT_CENTER), v(300, 300), min));
        assert!(move_text_box_point(&mut text_box, Edited::Point(RECT_RADIUS), v(300, 300), min));
        assert_eq!((text_box.start, text_box.end), (v(0, 0), v(1200, 800)), "the centre and the radius move nothing");
        assert!(move_text_box_point(&mut text_box, Edited::Line(RECT_LEFT), v(300, 100), min));
        assert_eq!(text_box.start, v(300, 0));
    }
}
