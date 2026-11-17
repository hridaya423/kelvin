// Port of KiCad 10.0.8 FormatDouble2Str in common/string_utils.cpp.

use std::fmt::Write;

/// Formats a number as `fmt::format("{:.10g}")` does, and as `{:.16f}` with trailing zeros removed for tiny values.
pub fn format_double(value: f64) -> String {
    if value != 0.0 && value.abs() <= 0.0001 {
        let mut text = format!("{value:.16}");
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
        return text;
    }
    general_format(value, 10)
}

/// The C `%.{precision}g` conversion.
fn general_format(value: f64, precision: usize) -> String {
    if value == 0.0 {
        return if value.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    if !value.is_finite() {
        return if value.is_nan() { "nan".into() } else if value < 0.0 { "-inf".into() } else { "inf".into() };
    }
    let scientific = format!("{:.*e}", precision - 1, value);
    let (mantissa, exponent) = scientific.split_once('e').expect("{:e} writes an exponent");
    let exponent: i32 = exponent.parse().expect("an integer exponent");
    if exponent < -4 || exponent >= precision as i32 {
        let mantissa = strip_zeros(mantissa);
        let mut text = mantissa.to_string();
        write!(text, "e{}{:02}", if exponent < 0 { '-' } else { '+' }, exponent.abs()).expect("writing to a String");
        text
    } else {
        let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
        strip_zeros(&format!("{value:.decimals$}")).to_string()
    }
}

fn strip_zeros(text: &str) -> &str {
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_fmt_general_and_fixed_output() {
        let cases = [
            (0.0, "0"),
            (1.5, "1.5"),
            (110.0, "110"),
            (0.15, "0.15"),
            (-2.54, "-2.54"),
            (0.00254, "0.00254"),
            (0.0001, "0.0001"),
            (0.00001234, "0.00001234"),
            (1234567890123.0, "1.23456789e+12"),
            (20.574, "20.574"),
            (0.1 + 0.2, "0.3"),
        ];
        for (value, expected) in cases {
            assert_eq!(format_double(value), expected, "{value}");
        }
    }
}
