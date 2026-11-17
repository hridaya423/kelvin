// Port of KiCad 10.0.8 common/eda_shape.cpp (makeEffectiveShapes and GetRectCorners) and pcbnew/pcb_shape.cpp (GetConnectionPoints), for segments and unfilled square-cornered rectangles.

use crate::geom::shape::Shape;
use crate::geom::shape_segment::ShapeSegment;
use crate::geom::V2;
use crate::pcb::shape::{EdaShape, FillType, ShapeType};

pub fn is_supported(shape: &EdaShape) -> bool {
    match shape.shape {
        ShapeType::Segment => true,
        ShapeType::Rectangle => shape.corner_radius == 0 && shape.fill == FillType::NoFill,
        _ => false,
    }
}

fn get_rect_corners(shape: &EdaShape) -> [V2; 4] {
    let top_left = shape.start;
    let bot_right = shape.end;
    [top_left, V2::new(bot_right.x, top_left.y), bot_right, V2::new(top_left.x, bot_right.y)]
}

pub fn make_effective_shapes(shape: &EdaShape) -> Vec<Shape> {
    let width = shape.stroke.width;

    match shape.shape {
        ShapeType::Segment => vec![Shape::Segment(ShapeSegment::new(shape.start, shape.end, width))],
        ShapeType::Rectangle => {
            let pts = get_rect_corners(shape);
            (0..4).map(|i| Shape::Segment(ShapeSegment::new(pts[i], pts[(i + 1) % 4], width))).collect()
        }
        other => unreachable!("the adapter rejects {other:?} graphics at load"),
    }
}

pub fn get_connection_points(shape: &EdaShape) -> Vec<V2> {
    match shape.shape {
        ShapeType::Segment => vec![shape.start, shape.end],
        ShapeType::Rectangle => get_rect_corners(shape).to_vec(),
        other => unreachable!("the adapter rejects {other:?} graphics at load"),
    }
}
