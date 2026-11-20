// Port of KiCad 10.0.8 3d-viewer/3d_rendering/raytracing/render_3d_raytrace_base.cpp (convertLinearToSRGB and
// ConvertSRGBToLinear, compiled with USE_SRGB_SPACE as render_3d_raytrace_base.h defines it).

use crate::model3d::glm::Vec3;

const SRGB_GAMA: f32 = 2.4;

pub fn convert_linear_to_srgb(rgb_color: Vec3) -> Vec3 {
    let gamma_correction = 1.0 / SRGB_GAMA;
    rgb_color.map(|value| {
        let clamped = value.clamp(0.0, 1.0);
        if clamped < 0.003_130_8 {
            clamped * 12.92
        } else {
            clamped.powf(gamma_correction) * 1.055 - 0.055
        }
    })
}

pub fn convert_srgb_to_linear(srgb_color: Vec3) -> Vec3 {
    srgb_color.map(|value| {
        if value <= 0.04045 {
            value * 0.077_399_38
        } else {
            ((value + 0.055) * 0.947_867_3).powf(SRGB_GAMA)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_conversions_are_inverse_and_fix_black_and_white() {
        let converted = convert_srgb_to_linear([0.0, 1.0, 0.04]);
        assert_eq!(converted[0], 0.0);
        assert!((converted[1] - 1.0).abs() < 1e-6);
        assert_eq!(converted[2], 0.04 * 0.077_399_38);
        let round_trip = convert_linear_to_srgb(convert_srgb_to_linear([0.2, 0.5, 0.9]));
        for (value, expected) in round_trip.iter().zip([0.2, 0.5, 0.9]) {
            assert!((value - expected).abs() < 1e-4);
        }
    }
}
