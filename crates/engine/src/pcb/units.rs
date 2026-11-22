// Port of KiCad 10.0.8 common/eda_units.cpp (FormatInternalUnits, FormatAngle) and common/string_utils.cpp (FormatDouble2Str).

pub const IU_PER_MM: f64 = 1e6;
pub const IU_PER_MILS: f64 = IU_PER_MM * 0.0254;

pub fn ki_round(value: f64) -> i32 {
    if value.is_nan() {
        return 0;
    }
    let rounded = value.round();
    rounded.clamp(i32::MIN as f64, i32::MAX as f64) as i32
}

pub fn mm_to_iu(mm: f64) -> i32 {
    ki_round(mm * IU_PER_MM)
}

pub fn mils_to_iu(mils: f64) -> i32 {
    ki_round(mils * IU_PER_MILS)
}

pub fn format_g(value: f64, precision: usize) -> String {
    if value.is_nan() {
        return "nan".into();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf".into() } else { "inf".into() };
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let p = precision.max(1);
    let scientific = format!("{:.*e}", p - 1, value);
    let (mantissa, exponent) = scientific.split_once('e').expect("an exponent");
    let exponent: i32 = exponent.parse().expect("an integer exponent");
    if exponent < -4 || exponent >= p as i32 {
        let mantissa = strip_fraction_zeros(mantissa);
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{mantissa}e{sign}{:02}", exponent.abs())
    } else {
        strip_fraction_zeros(&format!("{:.*}", (p as i32 - 1 - exponent) as usize, value)).to_string()
    }
}

fn strip_fraction_zeros(text: &str) -> &str {
    if !text.contains('.') {
        return text;
    }
    text.trim_end_matches('0').trim_end_matches('.')
}

fn format_fixed_trimmed(value: f64, digits: usize) -> String {
    let mut buf = format!("{value:.digits$}");
    while buf.ends_with('0') {
        buf.pop();
    }
    if buf.ends_with('.') {
        buf.pop();
    }
    buf
}

pub fn format_internal_units(value: i32) -> String {
    let magnitude = value.unsigned_abs();
    let (whole, fraction) = (magnitude / 1_000_000, magnitude % 1_000_000);
    let sign = if value < 0 { "-" } else { "" };
    if fraction == 0 {
        return format!("{sign}{whole}");
    }
    let digits = format!("{fraction:06}");
    format!("{sign}{whole}.{}", digits.trim_end_matches('0'))
}

pub fn format_internal_units_xy(x: i32, y: i32) -> String {
    format!("{} {}", format_internal_units(x), format_internal_units(y))
}

pub fn format_angle(degrees: f64) -> String {
    format_g(degrees, 10)
}

pub fn format_double2str(value: f64) -> String {
    if value != 0.0 && value.abs() <= 0.0001 {
        format_fixed_trimmed(value, 16)
    } else {
        format_g(value, 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_prints_as_two_numbers_in_millimetres() {
        for ((x, y), text) in [
            ((123_456, 52_525_252), "0.123456 52.525252"),
            ((0, 0), "0 0"),
            ((-123_456, -52_525_252), "-0.123456 -52.525252"),
            ((-350_000, 0), "-0.35 0"),
            ((i32::MIN, i32::MAX), "-2147.483648 2147.483647"),
        ] {
            assert_eq!(format_internal_units_xy(x, y), text);
        }
    }

    #[test]
    fn formats_like_kicad() {
        assert_eq!(format_internal_units(1_500_000), "1.5");
        assert_eq!(format_internal_units(-254_000), "-0.254");
        assert_eq!(format_internal_units(0), "0");
        assert_eq!(format_internal_units(50), "0.00005");
        assert_eq!(format_internal_units(123_456_789), "123.456789");
        assert_eq!(format_angle(90.0), "90");
        assert_eq!(format_angle(-0.0), "-0");
        assert_eq!(format_g(1e-5, 10), "1e-05");
        assert_eq!(format_g(12345678901.0, 10), "1.23456789e+10");
        assert_eq!(format_double2str(0.00005), "0.00005");
        assert_eq!(format_double2str(0.1), "0.1");
        assert_eq!(ki_round(-2.5), -3);
    }

    #[test]
    fn internal_units_match_the_float_formatting() {
        let float = |value: i32| {
            let eng_units = value as f64 / IU_PER_MM;
            if eng_units != 0.0 && eng_units.abs() <= 0.0001 { format_fixed_trimmed(eng_units, 10) } else { format_g(eng_units, 10) }
        };
        let edges = [i32::MIN, i32::MIN + 1, i32::MAX, -1, 1, 99, 100, 101, 999_999, 1_000_001];
        for value in edges.into_iter().chain((i32::MIN..i32::MAX).step_by(9_973_331)).chain(-200_000..200_000) {
            assert_eq!(format_internal_units(value), float(value), "{value}");
        }
    }
}
