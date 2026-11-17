pub mod clipper;

use std::ops::{Add, Neg, Sub};

/// A point or a vector in KiCad internal units: 1 nm on a board, 100 nm in a schematic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct V2 {
    pub x: i32,
    pub y: i32,
}

impl V2 {
    pub const ZERO: V2 = V2 { x: 0, y: 0 };

    pub const fn new(x: i32, y: i32) -> V2 {
        V2 { x, y }
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, other: V2) -> V2 {
        V2::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for V2 {
    type Output = V2;
    fn sub(self, other: V2) -> V2 {
        V2::new(self.x - other.x, self.y - other.y)
    }
}

impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        V2::new(-self.x, -self.y)
    }
}
