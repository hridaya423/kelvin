/// C's `%g`: six significant digits, no trailing zeros, an exponent below 1e-4 and from 1e6 on. wxWidgets writes every
/// double of the calculator panels this way.
pub fn g(value: f64) -> String {
    if value.is_nan() {
        return "nan".into();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.into();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific notation has an exponent");
    let exponent: i32 = exponent.parse().expect("the exponent is an integer");
    if !(-4..6).contains(&exponent) {
        let mantissa = trim_zeros(mantissa);
        return format!("{mantissa}e{}{:02}", if exponent < 0 { '-' } else { '+' }, exponent.abs());
    }
    let decimals = (5 - exponent).max(0) as usize;
    trim_zeros(&format!("{value:.decimals$}")).to_owned()
}

fn trim_zeros(figure: &str) -> &str {
    if figure.contains('.') { figure.trim_end_matches('0').trim_end_matches('.') } else { figure }
}

/// C's `%f`: six decimals.
pub fn f(value: f64) -> String {
    format!("{value:.6}")
}

/// `DoubleFromString` of `params_read_write.cpp`: both separators are accepted and trailing units are ignored.
pub fn double_from_string(text: &str) -> f64 {
    let text = text.trim().replace(',', ".");
    let end = text.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))).unwrap_or(text.len());
    text[..end].parse().unwrap_or(0.0)
}

/// `wxString::ToDouble`: the whole text is a number.
pub fn to_double(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }
    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g_follows_the_c_format() {
        assert_eq!(g(0.4), "0.4");
        assert_eq!(g(1.72e-8), "1.72e-08");
        assert_eq!(g(1000000.0), "1e+06");
        assert_eq!(g(123456.0), "123456");
        assert_eq!(g(1234567.0), "1.23457e+06");
        assert_eq!(g(0.0001), "0.0001");
        assert_eq!(g(0.00001234), "1.234e-05");
        assert_eq!(g(50.0), "50");
        assert_eq!(g(-2.5), "-2.5");
        assert_eq!(g(299792458.0), "2.99792e+08");
        assert_eq!(g(0.035), "0.035");
    }

    #[test]
    fn numbers_take_both_separators_and_drop_units() {
        assert_eq!(double_from_string(" 4,7 k"), 4.7);
        assert_eq!(double_from_string("1e+3 Hz"), 1000.0);
        assert_eq!(double_from_string("abc"), 0.0);
        assert_eq!(to_double("4.7"), Some(4.7));
        assert_eq!(to_double("4.7k"), None);
    }
}
