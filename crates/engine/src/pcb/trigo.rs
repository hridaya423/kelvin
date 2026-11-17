// Port of KiCad 10.0.8 libs/kimath/include/geometry/eda_angle.h and libs/kimath/src/trigo.cpp.

use crate::geom::V2;

use super::units::ki_round;

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct EdaAngle(pub f64);

pub const ANGLE_0: EdaAngle = EdaAngle(0.0);
pub const ANGLE_45: EdaAngle = EdaAngle(45.0);
pub const ANGLE_90: EdaAngle = EdaAngle(90.0);
pub const ANGLE_180: EdaAngle = EdaAngle(180.0);
pub const ANGLE_270: EdaAngle = EdaAngle(270.0);
pub const ANGLE_360: EdaAngle = EdaAngle(360.0);

const DEGREES_TO_RADIANS: f64 = std::f64::consts::PI / 180.0;
const SQRT1_2: f64 = std::f64::consts::FRAC_1_SQRT_2;

impl EdaAngle {
    pub fn from_radians(radians: f64) -> EdaAngle {
        EdaAngle(radians / DEGREES_TO_RADIANS)
    }

    pub fn from_vector(x: f64, y: f64) -> EdaAngle {
        if x == 0.0 && y == 0.0 {
            EdaAngle(0.0)
        } else if y == 0.0 {
            EdaAngle(if x >= 0.0 { 0.0 } else { -180.0 })
        } else if x == 0.0 {
            EdaAngle(if y >= 0.0 { 90.0 } else { -90.0 })
        } else if x == y {
            EdaAngle(if x >= 0.0 { 45.0 } else { -180.0 + 45.0 })
        } else if x == -y {
            EdaAngle(if x >= 0.0 { -45.0 } else { 180.0 - 45.0 })
        } else {
            EdaAngle::from_radians(y.atan2(x))
        }
    }

    pub fn degrees(self) -> f64 {
        self.0
    }

    pub fn as_radians(self) -> f64 {
        self.0 * DEGREES_TO_RADIANS
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0.0
    }

    pub fn is_cardinal(self) -> bool {
        let n = self.normalized().0;
        n == 0.0 || n == 90.0 || n == 180.0 || n == 270.0
    }

    pub fn normalize(&mut self) -> EdaAngle {
        while self.0 < -0.0 {
            self.0 += 360.0;
        }
        while self.0 >= 360.0 {
            self.0 -= 360.0;
        }
        *self
    }

    pub fn normalized(self) -> EdaAngle {
        let mut angle = self;
        angle.normalize()
    }

    pub fn normalize180(&mut self) -> EdaAngle {
        while self.0 <= -180.0 {
            self.0 += 360.0;
        }
        while self.0 > 180.0 {
            self.0 -= 360.0;
        }
        *self
    }

    pub fn normalize720(&mut self) -> EdaAngle {
        while self.0 < -360.0 {
            self.0 += 360.0;
        }
        while self.0 >= 360.0 {
            self.0 -= 360.0;
        }
        *self
    }

    pub fn sin(self) -> f64 {
        let test = self.normalized().0;
        if test == 0.0 || test == 180.0 {
            0.0
        } else if test == 45.0 || test == 135.0 {
            SQRT1_2
        } else if test == 225.0 || test == 315.0 {
            -SQRT1_2
        } else if test == 90.0 {
            1.0
        } else if test == 270.0 {
            -1.0
        } else {
            self.as_radians().sin()
        }
    }

    pub fn cos(self) -> f64 {
        let test = self.normalized().0;
        if test == 0.0 {
            1.0
        } else if test == 180.0 {
            -1.0
        } else if test == 90.0 || test == 270.0 {
            0.0
        } else if test == 45.0 || test == 315.0 {
            SQRT1_2
        } else if test == 135.0 || test == 225.0 {
            -SQRT1_2
        } else {
            self.as_radians().cos()
        }
    }
}

impl std::ops::Add for EdaAngle {
    type Output = EdaAngle;
    fn add(self, other: EdaAngle) -> EdaAngle {
        EdaAngle(self.0 + other.0)
    }
}

impl std::ops::Sub for EdaAngle {
    type Output = EdaAngle;
    fn sub(self, other: EdaAngle) -> EdaAngle {
        EdaAngle(self.0 - other.0)
    }
}

impl std::ops::Neg for EdaAngle {
    type Output = EdaAngle;
    fn neg(self) -> EdaAngle {
        EdaAngle(-self.0)
    }
}

pub fn rotate_point(point: V2, angle: EdaAngle) -> V2 {
    let angle = angle.normalized();
    let (x, y) = (point.x, point.y);
    if angle == ANGLE_0 {
        point
    } else if angle == ANGLE_90 {
        V2 { x: y, y: -x }
    } else if angle == ANGLE_180 {
        V2 { x: -x, y: -y }
    } else if angle == ANGLE_270 {
        V2 { x: -y, y: x }
    } else {
        let sinus = angle.sin();
        let cosinus = angle.cos();
        V2 {
            x: ki_round(y as f64 * sinus + x as f64 * cosinus),
            y: ki_round(y as f64 * cosinus - x as f64 * sinus),
        }
    }
}

pub fn rotate_point_about(point: V2, centre: V2, angle: EdaAngle) -> V2 {
    rotate_point(point - centre, angle) + centre
}

pub fn calc_arc_center_f64(start: (f64, f64), mid: (f64, f64), end: (f64, f64)) -> (f64, f64) {
    const COINCIDENT_RADIUS: f64 = 5.0;
    let min_x = start.0.min(mid.0).min(end.0);
    let max_x = start.0.max(mid.0).max(end.0);
    let min_y = start.1.min(mid.1).min(end.1);
    let max_y = start.1.max(mid.1).max(end.1);
    if max_x - min_x < COINCIDENT_RADIUS && max_y - min_y < COINCIDENT_RADIUS {
        return ((start.0 + mid.0 + end.0) / 3.0, (start.1 + mid.1 + end.1) / 3.0);
    }

    let y_delta_21 = mid.1 - start.1;
    let mut x_delta_21 = mid.0 - start.0;
    let y_delta_32 = end.1 - mid.1;
    let mut x_delta_32 = end.0 - mid.0;

    if (x_delta_21 == 0.0 && y_delta_32 == 0.0) || (y_delta_21 == 0.0 && x_delta_32 == 0.0) {
        return ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
    }

    if x_delta_21 == 0.0 {
        x_delta_21 = f64::EPSILON;
    }
    if x_delta_32 == 0.0 {
        x_delta_32 = -f64::EPSILON;
    }

    let mut a_slope = y_delta_21 / x_delta_21;
    let mut b_slope = y_delta_32 / x_delta_32;
    let da_slope = a_slope * euclidean_norm(0.5 / y_delta_21, 0.5 / x_delta_21);
    let db_slope = b_slope * euclidean_norm(0.5 / y_delta_32, 0.5 / x_delta_32);

    if a_slope == b_slope {
        if start == end {
            return ((start.0 + mid.0) / 2.0, (start.1 + mid.1) / 2.0);
        }
        a_slope += f64::EPSILON;
        b_slope -= f64::EPSILON;
    }

    if a_slope == 0.0 {
        a_slope = 1e-10;
    }
    if b_slope == 0.0 {
        b_slope = 1e-10;
    }

    let sq = |v: f64| v * v;
    let sqrt1_2 = SQRT1_2;

    let ab_slope_start_end_y = a_slope * b_slope * (start.1 - end.1);
    let dab_slope_start_end_y = ab_slope_start_end_y
        * (sq(da_slope / a_slope) + sq(db_slope / b_slope) + sq(sqrt1_2 / (start.1 - end.1))).sqrt();
    let b_slope_start_mid_x = b_slope * (start.0 + mid.0);
    let db_slope_start_mid_x = b_slope_start_mid_x * (sq(db_slope / b_slope) + sq(sqrt1_2 / (start.0 + mid.0))).sqrt();
    let a_slope_mid_end_x = a_slope * (mid.0 + end.0);
    let da_slope_mid_end_x = a_slope_mid_end_x * (sq(da_slope / a_slope) + sq(sqrt1_2 / (mid.0 + end.0))).sqrt();
    let twice_ba_slope_diff = 2.0 * (b_slope - a_slope);
    let dtwice_ba_slope_diff = 2.0 * (db_slope * db_slope + da_slope * da_slope).sqrt();
    let center_numerator_x = ab_slope_start_end_y + b_slope_start_mid_x - a_slope_mid_end_x;
    let d_center_numerator_x =
        (sq(dab_slope_start_end_y) + sq(db_slope_start_mid_x) + sq(da_slope_mid_end_x)).sqrt();
    let center_x = (ab_slope_start_end_y + b_slope_start_mid_x - a_slope_mid_end_x) / twice_ba_slope_diff;
    let d_center_x = center_x
        * (sq(d_center_numerator_x / center_numerator_x) + sq(dtwice_ba_slope_diff / twice_ba_slope_diff)).sqrt();
    let center_numerator_y = (start.0 + mid.0) / 2.0 - center_x;
    let d_center_numerator_y = (1.0 / 8.0 + d_center_x * d_center_x).sqrt();
    let center_first_term = center_numerator_y / a_slope;
    let dcenter_first_term_y =
        center_first_term * (sq(d_center_numerator_y / center_numerator_y) + sq(da_slope / a_slope)).sqrt();
    let center_y = center_first_term + (start.1 + mid.1) / 2.0;
    let d_center_y = (dcenter_first_term_y * dcenter_first_term_y + 1.0 / 8.0).sqrt();

    let rounded100_x = ((center_x + 50.0) / 100.0).floor() * 100.0;
    let rounded100_y = ((center_y + 50.0) / 100.0).floor() * 100.0;
    let rounded10_x = ((center_x + 5.0) / 10.0).floor() * 10.0;
    let rounded10_y = ((center_y + 5.0) / 10.0).floor() * 10.0;

    if (rounded100_x - center_x).abs() < d_center_x && (rounded100_y - center_y).abs() < d_center_y {
        (rounded100_x, rounded100_y)
    } else if (rounded10_x - center_x).abs() < d_center_x && (rounded10_y - center_y).abs() < d_center_y {
        (rounded10_x, rounded10_y)
    } else {
        (center_x, center_y)
    }
}

pub fn calc_arc_center(start: V2, mid: V2, end: V2) -> V2 {
    let f = |p: V2| (p.x as f64, p.y as f64);
    let (x, y) = calc_arc_center_f64(f(start), f(mid), f(end));
    let lo = (i32::MIN + 100) as f64;
    let hi = (i32::MAX - 100) as f64;
    V2 { x: ki_round(x.clamp(lo, hi)), y: ki_round(y.clamp(lo, hi)) }
}

pub fn euclidean_norm(x: f64, y: f64) -> f64 {
    if x.abs() == y.abs() {
        x.abs() * std::f64::consts::SQRT_2
    } else if x == 0.0 {
        y.abs()
    } else if y == 0.0 {
        x.abs()
    } else {
        x.hypot(y)
    }
}
