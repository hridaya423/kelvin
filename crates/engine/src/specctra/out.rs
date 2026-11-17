// Port of KiCad 10.0.8 common/richio.cpp (OUTPUTFORMATTER::Print, GetQuoteChar) and the printf conversions the Specctra formatter uses.

pub struct Out {
    buf: String,
    quote_char: char,
}

impl Out {
    pub fn new(quote_char: char) -> Out {
        Out { buf: String::new(), quote_char }
    }

    pub fn finish(self) -> String {
        self.buf
    }

    pub fn print(&mut self, nest_level: usize, text: &str) -> usize {
        let indent = nest_level * 2;
        self.buf.extend(std::iter::repeat_n(' ', indent));
        self.buf.push_str(text);
        indent + text.len()
    }

    pub fn quote(&self, wrapee: &str) -> String {
        if get_quote_char(wrapee) {
            format!("{0}{1}{0}", self.quote_char, wrapee)
        } else {
            wrapee.to_string()
        }
    }
}

fn get_quote_char(wrapee: &str) -> bool {
    if wrapee.is_empty() || wrapee.starts_with('#') {
        return true;
    }
    wrapee.bytes().enumerate().any(|(index, byte)| matches!(byte, b'\t' | b' ' | b'(' | b')' | b'%' | b'{' | b'}') || (index > 0 && byte == b'-'))
}

/// C `%.<precision>g`.
pub fn format_g(value: f64, precision: usize) -> String {
    let precision = precision.max(1);
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value == 0.0 {
        return format!("{sign}0");
    }
    let magnitude = value.abs();
    let scientific = format!("{:.*e}", precision - 1, magnitude);
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific notation has an exponent");
    let exponent: i32 = exponent.parse().expect("exponent is an integer");
    if exponent < -4 || exponent >= precision as i32 {
        let mantissa = strip_zeros(mantissa);
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        return format!("{sign}{mantissa}e{exponent_sign}{:02}", exponent.abs());
    }
    let decimals = (precision as i32 - 1 - exponent) as usize;
    format!("{sign}{}", strip_zeros(&format!("{magnitude:.decimals$}")))
}

fn strip_zeros(number: &str) -> &str {
    if number.contains('.') {
        number.trim_end_matches('0').trim_end_matches('.')
    } else {
        number
    }
}

/// `%.6g`, the coordinate format of every Specctra element.
pub fn g6(value: f64) -> String {
    format_g(value, 6)
}

/// Port of KiCad 10.0.8 common/string_utils.cpp FormatDouble2Str.
pub fn format_double_2_str(value: f64) -> String {
    if value != 0.0 && value.abs() <= 0.0001 {
        let text = format!("{value:.16}");
        let text = text.trim_end_matches('0');
        text.strip_suffix('.').unwrap_or(text).to_string()
    } else {
        format_g(value, 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_g_matches_c() {
        assert_eq!(g6(173355.0), "173355");
        assert_eq!(g6(1234567.0), "1.23457e+06");
        assert_eq!(g6(0.0001), "0.0001");
        assert_eq!(g6(0.00001234), "1.234e-05");
        assert_eq!(g6(-0.5), "-0.5");
        assert_eq!(g6(-0.0), "-0");
        assert_eq!(g6(100000.0), "100000");
        assert_eq!(g6(999999.5), "1e+06");
        assert_eq!(g6(2.5400000000000001), "2.54");
        assert_eq!(format_double_2_str(0.00001), "0.00001");
        assert_eq!(format_double_2_str(12.5), "12.5");
    }

    #[test]
    fn quoting_follows_kicad() {
        let out = Out::new('"');
        assert_eq!(out.quote("abc"), "abc");
        assert_eq!(out.quote("a b"), "\"a b\"");
        assert_eq!(out.quote("a-b"), "\"a-b\"");
        assert_eq!(out.quote("-ab"), "-ab");
        assert_eq!(out.quote(""), "\"\"");
        assert_eq!(out.quote("#x"), "\"#x\"");
        assert_eq!(out.quote("50%"), "\"50%\"");
    }
}
