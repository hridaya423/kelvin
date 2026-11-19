// Port of KiCad 10.0.8 common/pin_numbers.cpp (PIN_NUMBERS::getNextSymbol and PIN_NUMBERS::Compare).

fn next_symbol(chars: &[char], cursor: &mut usize) -> String {
    let Some(&first) = chars.get(*cursor) else { return String::new() };
    let begin = *cursor;
    let signed_number = (first == '+' || first == '-') && chars.get(*cursor + 1).is_some_and(char::is_ascii_digit);
    if first.is_ascii_digit() || signed_number {
        *cursor += 1;
        while chars.get(*cursor).is_some_and(|c| c.is_ascii_digit() || matches!(c, 'v' | 'V' | '.')) {
            *cursor += 1;
        }
    } else {
        *cursor += 1;
        while chars.get(*cursor).is_some_and(|c| !c.is_ascii_digit()) {
            *cursor += 1;
        }
    }
    chars[begin..*cursor].iter().collect()
}

fn value(symbol: &str) -> f64 {
    symbol.replacen(['v', 'V'], ".", 1).parse().unwrap_or(0.0)
}

/// `PIN_NUMBERS::Compare`: pin numbers compare symbol by symbol, a numeric symbol by value, so that 2 comes before 10.
/// The result is -1 or 1 for neighbouring numeric values, -2 or 2 for any other difference, and 0 for equal numbers.
pub fn compare(lhs: &str, rhs: &str) -> i32 {
    let (lhs, rhs): (Vec<char>, Vec<char>) = (lhs.chars().collect(), rhs.chars().collect());
    let (mut cursor1, mut cursor2) = (0, 0);
    loop {
        let symbol1 = next_symbol(&lhs, &mut cursor1);
        let symbol2 = next_symbol(&rhs, &mut cursor2);
        match (symbol1.is_empty(), symbol2.is_empty()) {
            (true, true) => return 0,
            (true, false) => return -2,
            (false, true) => return 2,
            _ => {}
        }
        let numeric1 = symbol1.contains(|c: char| c.is_ascii_digit());
        let numeric2 = symbol2.contains(|c: char| c.is_ascii_digit());
        match (numeric1, numeric2) {
            (true, true) => {
                let (val1, val2) = (value(&symbol1), value(&symbol2));
                if val1 < val2 {
                    return if val1 == val2 - 1.0 { -1 } else { -2 };
                }
                if val1 > val2 {
                    return if val1 == val2 + 1.0 { 1 } else { 2 };
                }
            }
            (true, false) => return -2,
            (false, true) => return 2,
            (false, false) => match symbol1.cmp(&symbol2) {
                std::cmp::Ordering::Less => return -1,
                std::cmp::Ordering::Greater => return 1,
                std::cmp::Ordering::Equal => {}
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::compare;

    #[test]
    fn compare_gives_the_results_of_kicads_qa_cases() {
        let cases = [
            ("+V", "+V", 0),
            ("+V1234", "+V", 2),
            ("+V", "+V1234", -2),
            ("Pin1", "Pin2", -1),
            ("Pin2", "Pin1", 1),
            ("Pin1", "Pin1", 0),
            ("1Pin", "2Pin", -1),
            ("2Pin", "1Pin", 1),
            ("+3V3", "+3.3", 0),
            ("+5V", "+6V", -1),
            ("+6V", "+5V", 1),
            ("2", "10", -2),
        ];
        for (lhs, rhs, result) in cases {
            assert_eq!(compare(lhs, rhs), result, "{lhs} against {rhs}");
        }
    }
}
