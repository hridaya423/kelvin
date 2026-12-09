// Port of KiCad 10.0.8 qa/tests/libs/kimath/math/test_vector3.cpp.

use crate::geom::vector3::Vector3I;

#[test]
fn test_cross_product() {
    assert_eq!(Vector3I::new(0, 1, 2).cross(Vector3I::new(2, 1, 0)), Vector3I::new(-2, 4, -2));
}

#[test]
fn test_dot_product() {
    assert_eq!(Vector3I::new(0, 1, 2).dot(Vector3I::new(2, 1, 0)), 1);
}
