// Port of KiCad 10.0.8 libs/kimath/src/transform.cpp and include/transform.h.

use super::box2::Box2I;
use super::vector2d::V2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transform {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

impl Default for Transform {
    fn default() -> Transform {
        Transform { x1: 1, y1: 0, x2: 0, y2: 1 }
    }
}

impl Transform {
    pub const fn new(x1: i32, y1: i32, x2: i32, y2: i32) -> Transform {
        Transform { x1, y1, x2, y2 }
    }

    pub fn transform_coordinate(&self, point: V2) -> V2 {
        V2::new(
            self.x1.wrapping_mul(point.x).wrapping_add(self.y1.wrapping_mul(point.y)),
            self.x2.wrapping_mul(point.x).wrapping_add(self.y2.wrapping_mul(point.y)),
        )
    }

    pub fn transform_box(&self, rect: &Box2I) -> Box2I {
        let mut transformed = Box2I::default();
        transformed.set_origin(self.transform_coordinate(rect.origin()));
        transformed.set_end(self.transform_coordinate(rect.end()));
        transformed
    }

    pub fn inverse_transform(&self) -> Transform {
        let det = self.x1 * self.y2 - self.x2 * self.y1;
        Transform::new(self.y2 / det, -self.y1 / det, -self.x2 / det, self.x1 / det)
    }

}
