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
    fn arrows_step_by_the_base_and_shift_by_ten() {
        assert_eq!(step("1.27", true, false, 0.1).as_deref(), Some("1.37"));
        assert_eq!(step("1.27", false, true, 0.1).as_deref(), Some("0.27"));
        assert_eq!(step("5", true, false, 1.0).as_deref(), Some("6"));
        assert_eq!(step("0", false, false, 1.0).as_deref(), Some("-1"));
        assert_eq!(step("0.25", true, false, 0.01).as_deref(), Some("0.26"));
        assert_eq!(step("0.1", false, false, 0.1).as_deref(), Some("0.0"));
        assert_eq!(step("2.5 mm", true, false, 0.1).as_deref(), Some("2.6 mm"));
    }

    #[test]
    fn an_expression_or_a_word_is_left_alone() {
        assert_eq!(step("2.54 + 1", true, false, 0.1), None);
        assert_eq!(step("", true, false, 1.0), None);
        assert_eq!(step("abc", true, false, 1.0), None);
        assert_eq!(step("-", true, false, 1.0), None);
    }

    #[test]
    fn the_unit_sets_the_base() {
        assert_eq!(step_field("2.5 mm", None, true, false).as_deref(), Some("2.6 mm"));
        assert_eq!(step_field("10 mil", None, true, true).as_deref(), Some("20 mil"));
        assert_eq!(step_field("90\u{b0}", None, false, false).as_deref(), Some("89\u{b0}"));
        assert_eq!(step_field("0.2", Some("mm"), true, false).as_deref(), Some("0.3"));
        assert_eq!(step_field("0.2", Some("in"), true, false).as_deref(), Some("0.21"));
        assert_eq!(step_field("3", Some("deg"), true, true).as_deref(), Some("13"));
    }
}
