use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::geom::transform::Transform;
use crate::geom::vector2d::V2L;

#[test]
fn inverse_undoes_rotation() {
    let rotation = Transform::new(0, 1, -1, 0);
    let inverse = rotation.inverse_transform();
    assert_eq!(inverse, Transform::new(0, -1, 1, 0));
    let p = V2::new(3, 7);
    assert_eq!(inverse.transform_coordinate(rotation.transform_coordinate(p)), p);
}

#[test]
fn mirror_flips_box_end() {
    let mirror = Transform::new(1, 0, 0, -1);
    let rect = mirror.transform_box(&Box2I::new(V2::new(2, 3), V2L::new(10, 20)));
    assert_eq!(rect.origin(), V2::new(2, -3));
    assert_eq!(rect.end(), V2::new(12, -23));
}
