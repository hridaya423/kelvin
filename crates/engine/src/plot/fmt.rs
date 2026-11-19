// Port of the number formatting of KiCad 10.0.8's plotters: `fmt::format` and C `printf` give the correctly rounded decimal of
// the binary value, which is what Rust's formatter gives.

use std::fmt::Write;

pub fn fixed(value: f64, precision: usize) -> String {
    format!("{value:.precision$}")
}

/// `%f`, `{:f}`: six decimals.
pub fn f6(value: f64) -> String {
    format!("{value:.6}")
}

/// `%g` with the given precision, as C `printf` writes it.
pub fn general(value: f64, precision: usize) -> String {
    let precision = precision.max(1);
    if value == 0.0 {
        return if value.is_sign_negative() { "-0".to_string() } else { "0".to_string() };
    }
    if !value.is_finite() {
        return if value.is_nan() { "nan".to_string() } else if value > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    let scientific = format!("{:.*e}", precision - 1, value);
    let (mantissa, exponent) = scientific.split_once('e').expect("exponent form");
    let exponent: i32 = exponent.parse().expect("exponent digits");
    if exponent < -4 || exponent >= precision as i32 {
        let mantissa = trim_zeros(mantissa);
        let mut out = String::new();
        let _ = write!(out, "{}e{}{:02}", mantissa, if exponent < 0 { '-' } else { '+' }, exponent.abs());
        out
    } else {
        let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
        trim_zeros(&format!("{value:.decimals$}")).to_string()
    }
}

/// `fmt::format( "{}" )` of a double: the shortest round-trip digits, in exponent form below 1e-4 and from 1e16.
pub fn shortest(value: f64) -> String {
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific.split_once('e').expect("exponent form");
    let exponent: i32 = exponent.parse().expect("exponent digits");
    if value != 0.0 && value.is_finite() && !(-4..16).contains(&exponent) {
        format!("{}e{}{:02}", mantissa, if exponent < 0 { '-' } else { '+' }, exponent.abs())
    } else {
        format!("{value}")
    }
}

fn trim_zeros(text: &str) -> &str {
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_matches_printf() {
        assert_eq!(general(0.0, 6), "0");
        assert_eq!(general(1.5, 6), "1.5");
        assert_eq!(general(123456789.0, 6), "1.23457e+08");
        assert_eq!(general(0.0001234, 6), "0.0001234");
        assert_eq!(general(0.00001234, 6), "1.234e-05");
        assert_eq!(general(100.0, 6), "100");
        assert_eq!(general(-2.25, 3), "-2.25");
        assert_eq!(fixed(0.25, 1), "0.2");
        assert_eq!(fixed(-0.0, 4), "-0.0000");
        assert_eq!(shortest(0.125), "0.125");
        assert_eq!(shortest(1.0), "1");
        assert_eq!(shortest(-0.0), "-0");
        assert_eq!(shortest(6.123233995736766e-17), "6.123233995736766e-17");
        assert_eq!(shortest(1e16), "1e+16");
    }
}
