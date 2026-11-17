// Port of KiCad 10.0.8 qa/tests/libs/kimath/geometry/test_shape_rect_corner.cpp.

use crate::geom::V2;
use crate::geom::shape_rect::ShapeRect;

#[test]
fn shape_rect_corner_radius() {
    let mut rect = ShapeRect::from_corners(V2::new(0, 0), V2::new(10, 10));
    rect.set_radius(2);
    assert_eq!(rect.radius(), 2);
}
