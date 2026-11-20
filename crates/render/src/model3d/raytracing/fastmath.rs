// Port of KiCad 10.0.8 3d-viewer/3d_fastmath.h (NextFloatUp and NextFloatDown) and 3d-viewer/3d_fastmath.cpp (Fast_RandFloat
// and Fast_rand; the seeds are fields of the generator, not process globals).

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

#[derive(Debug, Clone)]
pub struct FastRand {
    float_seed: i32,
    next_rand_seed: u32,
}

impl FastRand {
    pub fn new(seed: u32) -> FastRand {
        FastRand { float_seed: (seed as i32) | 1, next_rand_seed: seed }
    }

    pub fn rand_float(&mut self) -> f32 {
        self.float_seed = self.float_seed.wrapping_mul(16807);
        self.float_seed as f32 * 4.656_612_9e-10
    }

    pub fn rand(&mut self) -> i32 {
        self.next_rand_seed = self.next_rand_seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        ((self.next_rand_seed >> 16) & 0x7FFF) as i32
    }

    pub fn uniform_random_hemisphere_direction(&mut self) -> [f32; 3] {
        [self.rand_float() * 0.5, self.rand_float() * 0.5, self.rand_float() * 0.5]
    }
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

    #[test]
    fn the_random_floats_stay_in_the_unit_range_and_the_integer_generator_follows_the_lcg() {
        let mut generator = FastRand::new(1);
        for _ in 0..1000 {
            assert!(generator.rand_float().abs() <= 1.0);
        }
        let mut integers = FastRand::new(1);
        assert_eq!(integers.rand(), (((1u32.wrapping_mul(1_103_515_245).wrapping_add(12345)) >> 16) & 0x7FFF) as i32);
    }
}
