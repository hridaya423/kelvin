// Port of KiCad 10.0.8 libs/kimath/include/math/matrix3x3.h.

use std::ops::{Add, Mul};

use super::vector3::Vector3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix3x3<T> {
    pub data: [[T; 3]; 3],
}

pub type Matrix3x3D = Matrix3x3<f64>;

impl<T: Copy> Matrix3x3<T> {
    pub fn from_rows(a1: Vector3<T>, a2: Vector3<T>, a3: Vector3<T>) -> Matrix3x3<T> {
        Matrix3x3 { data: [[a1.x, a1.y, a1.z], [a2.x, a2.y, a2.z], [a3.x, a3.y, a3.z]] }
    }
}

impl<T: Copy + Mul<Output = T> + Add<Output = T>> Mul<Vector3<T>> for Matrix3x3<T> {
    type Output = Vector3<T>;

    fn mul(self, v: Vector3<T>) -> Vector3<T> {
        let m = &self.data;
        Vector3::new(
            m[0][0] * v.x + m[0][1] * v.y + m[0][2] * v.z,
            m[1][0] * v.x + m[1][1] * v.y + m[1][2] * v.z,
            m[2][0] * v.x + m[2][1] * v.y + m[2][2] * v.z,
        )
    }
}

impl<T: Copy + Mul<Output = T>> Mul<T> for Matrix3x3<T> {
    type Output = Matrix3x3<T>;

    fn mul(self, scalar: T) -> Matrix3x3<T> {
        Matrix3x3 { data: self.data.map(|row| row.map(|value| value * scalar)) }
    }
}
