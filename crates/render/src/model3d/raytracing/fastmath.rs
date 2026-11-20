// Port of KiCad 10.0.8 3d-viewer/3d_fastmath.h (NextFloatUp and NextFloatDown).

pub fn next_float_up(v: f32) -> f32 {
    if v.is_infinite() && v > 0.0 {
        return v;
    }
    let v = if v == 0.0 { 0.0 } else { v };
    let bits = v.to_bits();
    f32::from_bits(if v >= 0.0 { bits.wrapping_add(1) } else { bits.wrapping_sub(1) })
}

pub fn next_float_down(v: f32) -> f32 {
    if v.is_infinite() && v < 0.0 {
        return v;
    }
    let v = if v == 0.0 { -0.0 } else { v };
    let bits = v.to_bits();
    f32::from_bits(if v > 0.0 { bits.wrapping_sub(1) } else { bits.wrapping_add(1) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_float_steps_one_unit_in_the_last_place_across_zero() {
        assert_eq!(next_float_up(1.0), 1.0 + f32::EPSILON);
        assert_eq!(next_float_down(1.0), 1.0 - f32::EPSILON / 2.0);
        assert_eq!(next_float_up(-0.0), f32::from_bits(1));
        assert_eq!(next_float_down(0.0), -f32::from_bits(1));
        assert_eq!(next_float_up(f32::INFINITY), f32::INFINITY);
        assert_eq!(next_float_up(-1.0), -1.0 + f32::EPSILON / 2.0);
    }
}
