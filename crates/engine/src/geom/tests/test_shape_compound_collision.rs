// Port of KiCad 10.0.8 qa/tests/libs/kimath/geometry/test_shape_compound_collision.cpp.

use crate::geom::V2;
use crate::geom::shape::{Shape, ShapeRef};
use crate::geom::shape_circle::ShapeCircle;
use crate::geom::shape_compound::ShapeCompound;

fn circles(centers: [(i32, i32); 2]) -> [ShapeCircle; 2] {
    centers.map(|(x, y)| ShapeCircle::new(V2::new(x, y), 100))
}

fn compound(shapes: &[ShapeCircle; 2]) -> ShapeCompound {
    ShapeCompound::from_shapes(shapes.iter().map(|&c| Shape::Circle(c)).collect())
}

#[test]
fn shape_compound_collide() {
    let shapes_a = circles([(0, 0), (80, 0)]);
    let shapes_b = circles([(0, 80), (80, 80)]);
    let shapes_c = circles([(0, 280), (80, 280)]);
    let (ca, cb, cc) = (compound(&shapes_a), compound(&shapes_b), compound(&shapes_c));
    let compound_a = ShapeRef::Compound(&ca);
    let compound_b = ShapeRef::Compound(&cb);
    let compound_c = ShapeRef::Compound(&cc);
    let a = shapes_a.each_ref().map(ShapeRef::Circle);
    let b = shapes_b.each_ref().map(ShapeRef::Circle);
    let c = shapes_c.each_ref().map(ShapeRef::Circle);

    let mut actual = 0;
    assert!(compound_a.collide(&compound_b, 0, Some(&mut actual), None));
    assert_eq!(actual, 0);
    assert!(!compound_a.collide(&compound_c, 0, Some(&mut actual), None));
    assert_eq!(actual, 0);
    assert!(compound_a.collide(&compound_c, 100, Some(&mut actual), None));
    assert_eq!(actual, 80);

    for i in 0..2 {
        assert!(a[i].collide(&compound_b, 0, None, None));
        assert!(compound_b.collide(&a[i], 0, None, None));
        assert!(b[i].collide(&compound_a, 0, None, None));
        assert!(compound_a.collide(&b[i], 0, None, None));
        assert!(!c[i].collide(&compound_a, 0, None, None));
        assert!(!compound_a.collide(&c[i], 0, None, None));
        assert!(!a[i].collide(&compound_c, 0, None, None));
        assert!(!compound_c.collide(&a[i], 0, None, None));
    }
    for i in 0..2 {
        assert!(c[i].collide(&compound_a, 100, Some(&mut actual), None));
        assert_eq!(actual, 80);
    }
    for i in 0..2 {
        assert!(compound_a.collide(&c[i], 100, Some(&mut actual), None));
        assert_eq!(actual, 80);
    }
}
