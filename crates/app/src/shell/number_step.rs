pub fn step(text: &str, up: bool, tens: bool, base: f64) -> Option<String> {
    let trimmed = text.trim();
    let number: String = trimmed.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+')).collect();
    let suffix = &trimmed[number.len()..];
    if !suffix.trim().chars().all(|c| c.is_alphabetic() || matches!(c, '%' | '\u{b0}')) {
        return None;
    }
    let value: f64 = number.parse().ok()?;
    let delta = base * if tens { 10.0 } else { 1.0 };
    let next = value + if up { delta } else { -delta };
    let decimals = number.split_once('.').map_or(0, |(_, fraction)| fraction.len());
    let places = decimals.max(places_of(delta));
    let next = if next.abs() < 1e-12 { 0.0 } else { next };
    Some(format!("{next:.places$}{suffix}"))
}

fn places_of(delta: f64) -> usize {
    (0..6).find(|&n| (delta * 10f64.powi(n) - (delta * 10f64.powi(n)).round()).abs() < 1e-9).unwrap_or(6) as usize
}

fn base_for(unit: &str, text: &str) -> f64 {
    match unit.trim() {
        "mm" => 0.1,
        "in" => 0.01,
        "" if text.contains('.') => 0.1,
        _ => 1.0,
    }
}

pub fn step_field(text: &str, unit: Option<&str>, up: bool, tens: bool) -> Option<String> {
    let trimmed = text.trim();
    let suffix = trimmed.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'));
    step(trimmed, up, tens, base_for(unit.unwrap_or(suffix), trimmed))
}

#[cfg(test)]
mod tests {
    use super::{step, step_field};

#[test]
    fn stepping_a_number_field() {
        let cases: &[(&str, &str, bool, bool, f64, Option<&str>)] = &[
            ("arrows_step_by_the_base_and_shift_by_ten", "1.27", true, false, 0.1, Some("1.37")),
            ("arrows_step_by_the_base_and_shift_by_ten", "1.27", false, true, 0.1, Some("0.27")),
            ("arrows_step_by_the_base_and_shift_by_ten", "5", true, false, 1.0, Some("6")),
            ("arrows_step_by_the_base_and_shift_by_ten", "0", false, false, 1.0, Some("-1")),
            ("arrows_step_by_the_base_and_shift_by_ten", "0.25", true, false, 0.01, Some("0.26")),
            ("arrows_step_by_the_base_and_shift_by_ten", "0.1", false, false, 0.1, Some("0.0")),
            ("arrows_step_by_the_base_and_shift_by_ten", "2.5 mm", true, false, 0.1, Some("2.6 mm")),
            ("an_expression_or_a_word_is_left_alone", "2.54 + 1", true, false, 0.1, None),
            ("an_expression_or_a_word_is_left_alone", "", true, false, 1.0, None),
            ("an_expression_or_a_word_is_left_alone", "abc", true, false, 1.0, None),
            ("an_expression_or_a_word_is_left_alone", "-", true, false, 1.0, None),
        ];
        for (label, text, up, tens, base, expected) in cases {
            assert_eq!(step(text, *up, *tens, *base).as_deref(), *expected, "{label}");
        }
        let fields: &[(&str, Option<&str>, &str, bool, bool, Option<&str>)] = &[
            ("the_unit_sets_the_base", None, "2.5 mm", true, false, Some("2.6 mm")),
            ("the_unit_sets_the_base", None, "10 mil", true, true, Some("20 mil")),
            ("the_unit_sets_the_base", None, "90\u{b0}", false, false, Some("89\u{b0}")),
            ("the_unit_sets_the_base", Some("mm"), "0.2", true, false, Some("0.3")),
            ("the_unit_sets_the_base", Some("in"), "0.2", true, false, Some("0.21")),
            ("the_unit_sets_the_base", Some("deg"), "3", true, true, Some("13")),
        ];
        for (label, unit, text, up, tens, expected) in fields {
            assert_eq!(step_field(text, *unit, *up, *tens).as_deref(), *expected, "{label}");
        }
    }

}
