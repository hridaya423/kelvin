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

#[test]
fn test_equality_ops() {
    let v1 = Vector3I::new(1, 1, 1);
    let v2 = Vector3I::new(2, 2, 2);
    let v3 = Vector3I::new(1, 1, 1);
    assert!(v1 == v3);
    assert!(v1 != v2);
}

#[test]
fn test_scalar_multiply() {
    let mut v1 = Vector3I::new(1, 1, 1);
    v1 *= 5;
    assert_eq!(v1, Vector3I::new(5, 5, 5));
}

#[test]
fn test_scalar_divide() {
    let mut v1 = Vector3I::new(5, 5, 5);
    v1 /= 5;
    assert_eq!(v1, Vector3I::new(1, 1, 1));
}
