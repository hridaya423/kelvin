// Port of KiCad 10.0.8 FormatDouble2Str in common/string_utils.cpp.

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

fn general_format(value: f64, precision: usize) -> String {
    crate::plot::fmt::general(value, precision)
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
