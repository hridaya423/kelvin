// Port of KiCad 10.0.8 qa/tests/libs/kimath/math/test_matrix3x3.cpp.

use crate::geom::matrix3x3::Matrix3x3;
use crate::geom::vector3::Vector3I;

fn rows(a: i32, b: i32, c: i32) -> Matrix3x3<i32> {
    Matrix3x3::from_rows(Vector3I::new(a, a, a), Vector3I::new(b, b, b), Vector3I::new(c, c, c))
}

#[test]
fn test_matrix_multiply_vector() {
    assert_eq!(rows(1, 2, 3) * Vector3I::new(5, 5, 5), Vector3I::new(15, 30, 45));
}

#[test]
fn test_matrix_multiply_scalar() {
    assert_eq!(rows(1, 2, 3) * 5, rows(5, 10, 15));
}
