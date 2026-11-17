// Port of KiCad 10.0.8 libs/kimath/include/geometry/eda_angle.h, libs/kimath/src/trigo.cpp and libs/kimath/include/math/box2.h (the parts the font code uses).
use crate::geom::V2;

pub fn ki_round(value: f64) -> i32 {
    value.round() as i64 as i32
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct V2D {
    pub x: f64,
    pub y: f64,
}

impl V2D {
    pub const fn new(x: f64, y: f64) -> V2D {
        V2D { x, y }
    }
}

impl From<V2> for V2D {
    fn from(v: V2) -> V2D {
        V2D::new(v.x as f64, v.y as f64)
    }
}

impl V2D {
    pub fn truncate(self) -> V2 {
        V2::new(self.x as i32, self.y as i32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Angle {
    pub degrees: f64,
}

impl Angle {
    pub const ZERO: Angle = Angle { degrees: 0.0 };

    pub const fn from_degrees(degrees: f64) -> Angle {
        Angle { degrees }
    }

    pub fn radians(self) -> f64 {
        self.degrees * (std::f64::consts::PI / 180.0)
    }

    pub fn is_zero(self) -> bool {
        self.degrees == 0.0
    }

    pub fn normalized(self) -> Angle {
        let mut value = self.degrees;
        while value < -0.0 {
            value += 360.0;
        }
        while value >= 360.0 {
            value -= 360.0;
        }
        Angle { degrees: value }
    }

    pub fn sin(self) -> f64 {
        let test = self.normalized().degrees;
        if test == 0.0 || test == 180.0 {
            0.0
        } else if test == 45.0 || test == 135.0 {
            std::f64::consts::FRAC_1_SQRT_2
        } else if test == 225.0 || test == 315.0 {
            -std::f64::consts::FRAC_1_SQRT_2
        } else if test == 90.0 {
            1.0
        } else if test == 270.0 {
            -1.0
        } else {
            self.radians().sin()
        }
    }

    pub fn cos(self) -> f64 {
        let test = self.normalized().degrees;
        if test == 0.0 {
            1.0
        } else if test == 180.0 {
            -1.0
        } else if test == 90.0 || test == 270.0 {
            0.0
        } else if test == 45.0 || test == 315.0 {
            std::f64::consts::FRAC_1_SQRT_2
        } else if test == 135.0 || test == 225.0 {
            -std::f64::consts::FRAC_1_SQRT_2
        } else {
            self.radians().cos()
        }
    }
}

impl std::ops::Add for Angle {
    type Output = Angle;
    fn add(self, other: Angle) -> Angle {
        Angle::from_degrees(self.degrees + other.degrees)
    }
}

impl std::ops::Neg for Angle {
    type Output = Angle;
    fn neg(self) -> Angle {
        Angle::from_degrees(-self.degrees)
    }
}

pub fn rotate_point_d(point: V2D, angle: Angle) -> V2D {
    let angle = angle.normalized();
    let (x, y) = (point.x, point.y);
    if angle.degrees == 0.0 {
        V2D::new(x, y)
    } else if angle.degrees == 90.0 {
        V2D::new(y, -x)
    } else if angle.degrees == 180.0 {
        V2D::new(-x, -y)
    } else if angle.degrees == 270.0 {
        V2D::new(-y, x)
    } else {
        let sinus = angle.sin();
        let cosinus = angle.cos();
        V2D::new(y * sinus + x * cosinus, y * cosinus - x * sinus)
    }
}

pub fn rotate_point_d_about(point: V2D, centre: V2D, angle: Angle) -> V2D {
    let rotated = rotate_point_d(V2D::new(point.x - centre.x, point.y - centre.y), angle);
    V2D::new(rotated.x + centre.x, rotated.y + centre.y)
}

pub fn rotate_point_i(point: V2, angle: Angle) -> V2 {
    let angle = angle.normalized();
    let (x, y) = (point.x, point.y);
    if angle.degrees == 0.0 {
        V2::new(x, y)
    } else if angle.degrees == 90.0 {
        V2::new(y, -x)
    } else if angle.degrees == 180.0 {
        V2::new(-x, -y)
    } else if angle.degrees == 270.0 {
        V2::new(-y, x)
    } else {
        let sinus = angle.sin();
        let cosinus = angle.cos();
        V2::new(
            ki_round(y as f64 * sinus + x as f64 * cosinus),
            ki_round(y as f64 * cosinus - x as f64 * sinus),
        )
    }
}

pub fn rotate_point_i_about(point: V2, centre: V2, angle: Angle) -> V2 {
    let rotated = rotate_point_i(point - centre, angle);
    rotated + centre
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Box2D {
    pub pos: V2D,
    pub size: V2D,
}

impl Box2D {
    pub fn width(&self) -> f64 {
        self.size.x
    }

    pub fn end(&self) -> V2D {
        V2D::new(self.pos.x + self.size.x, self.pos.y + self.size.y)
    }

    pub fn set_end(&mut self, end: V2D) {
        self.size = V2D::new(end.x - self.pos.x, end.y - self.pos.y);
    }

    pub fn offset(&mut self, offset: V2) {
        self.pos.x += offset.x as f64;
        self.pos.y += offset.y as f64;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Box2I {
    pub pos: V2,
    pub width: i64,
    pub height: i64,
    pub initialised: bool,
}

fn checked_cast(value: i64) -> i32 {
    value.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

impl Box2I {
    pub fn right(&self) -> i32 {
        checked_cast(self.pos.x as i64 + self.width)
    }

    pub fn bottom(&self) -> i32 {
        checked_cast(self.pos.y as i64 + self.height)
    }

    pub fn end(&self) -> V2 {
        V2::new(self.right(), self.bottom())
    }

    pub fn set_origin(&mut self, pos: V2) {
        self.pos = pos;
        self.initialised = true;
    }

    pub fn set_size(&mut self, width: i64, height: i64) {
        self.width = width;
        self.height = height;
        self.initialised = true;
    }

    pub fn set_end(&mut self, end: V2) {
        self.set_size(end.x as i64 - self.pos.x as i64, end.y as i64 - self.pos.y as i64);
    }

    pub fn set_x(&mut self, x: i32) {
        self.set_origin(V2::new(x, self.pos.y));
    }

    pub fn set_y(&mut self, y: i32) {
        self.set_origin(V2::new(self.pos.x, y));
    }

    pub fn offset(&mut self, dx: i32, dy: i32) {
        self.pos.x += dx;
        self.pos.y += dy;
    }

    pub fn normalize(&mut self) {
        if self.height < 0 {
            self.height = -self.height;
            self.pos.y = checked_cast(self.pos.y as i64 - self.height);
        }
        if self.width < 0 {
            self.width = -self.width;
            self.pos.x = checked_cast(self.pos.x as i64 - self.width);
        }
    }

    pub fn inflate(&mut self, delta: i32) {
        let delta = delta as i64;
        if self.width < -2 * delta {
            self.pos.x = checked_cast(self.pos.x as i64 + self.width / 2);
            self.width = 0;
        } else {
            self.pos.x -= delta as i32;
            self.width += 2 * delta;
        }
        if self.height < -2 * delta {
            self.pos.y = checked_cast(self.pos.y as i64 + self.height / 2);
            self.height = 0;
        } else {
            self.pos.y -= delta as i32;
            self.height += 2 * delta;
        }
    }

    pub fn merge(&mut self, other: &Box2I) {
        if !self.initialised {
            if other.initialised {
                *self = *other;
            }
            return;
        }
        self.normalize();
        let mut rect = *other;
        rect.normalize();
        let mut end = self.end();
        let rect_end = rect.end();
        self.pos.x = self.pos.x.min(rect.pos.x);
        self.pos.y = self.pos.y.min(rect.pos.y);
        end.x = end.x.max(rect_end.x);
        end.y = end.y.max(rect_end.y);
        self.set_end(end);
    }

    pub fn merge_point(&mut self, point: V2) {
        if !self.initialised {
            self.pos = point;
            self.width = 0;
            self.height = 0;
            self.initialised = true;
            return;
        }
        self.normalize();
        let mut end = self.end();
        self.pos.x = self.pos.x.min(point.x);
        self.pos.y = self.pos.y.min(point.y);
        end.x = end.x.max(point.x);
        end.y = end.y.max(point.y);
        self.set_end(end);
    }
}
