// Port of KiCad 10.0.8 common/increment.cpp (STRING_INCREMENTER with the settings that DS_DATA_ITEM_TEXT::IncrementLabel uses).

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Integer,
    Alphabetic,
    Skip,
}

fn trailing_run(text: &[u8]) -> (usize, Part) {
    let last = *text.last().expect("callers pass a non-empty string");
    let run = |matches: fn(u8) -> bool| text.iter().rev().take_while(|byte| matches(**byte)).count();
    if last.is_ascii_digit() {
        (run(|b| b.is_ascii_digit()), Part::Integer)
    } else if last.is_ascii_lowercase() {
        (run(|b| b.is_ascii_lowercase()), Part::Alphabetic)
    } else if last.is_ascii_uppercase() {
        (run(|b| b.is_ascii_uppercase()), Part::Alphabetic)
    } else {
        (run(|b| !b.is_ascii_alphanumeric()), Part::Skip)
    }
}

const ALPHABET: &[u8; 26] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// `IndexFromAlphabetic`: A is 0, Z is 25, AA is 26.
fn index_from_alphabetic(text: &str) -> i64 {
    let last = text.len() - 1;
    text.bytes()
        .enumerate()
        .map(|(i, byte)| {
            let digit = i64::from(byte - b'A') + i64::from(i != last);
            digit * 26_i64.pow((last - i) as u32)
        })
        .sum()
}

/// `AlphabeticFromIndex( aN, alphabet, true )`. KiCad reads before the alphabet for an index
/// that has a zero digit in a tens column (676 gives `ZA`); no result exists there.
fn alphabetic_from_index(mut n: i64) -> Option<String> {
    let mut digits = Vec::new();
    let mut first_round = true;
    loop {
        let mut digit = n % 26;
        if !first_round {
            digit -= 1;
        }
        digits.push(*ALPHABET.get(usize::try_from(digit).ok()?)?);
        n /= 26;
        first_round = false;
        if n == 0 {
            break;
        }
    }
    digits.reverse();
    String::from_utf8(digits).ok()
}

fn increment_part(part: &str, kind: Part, delta: i32) -> Option<String> {
    match kind {
        Part::Integer => {
            let number = part.parse::<i64>().ok()?.checked_add(i64::from(delta))?;
            if number < 0 {
                return None;
            }
            let digits = number.to_string();
            let padded = part.starts_with('0') && digits.len() < part.len();
            Some(if padded { format!("{digits:0>width$}", width = part.len()) } else { digits })
        }
        Part::Alphabetic => {
            let upper = part.to_ascii_uppercase();
            let next = alphabetic_from_index(index_from_alphabetic(&upper) + i64::from(delta))?;
            Some(if part == upper { next } else { next.to_ascii_lowercase() })
        }
        Part::Skip => None,
    }
}

/// Steps the rightmost letter or number of `text` by `delta`, carrying within its own type.
/// `None` when nothing can be stepped.
pub fn increment_string(text: &str, delta: i32) -> Option<String> {
    let bytes = text.as_bytes();
    let mut end = bytes.len();
    let mut skipped = Vec::new();
    while end > 0 {
        let (length, kind) = trailing_run(&bytes[..end]);
        let start = end - length;
        if kind == Part::Skip {
            skipped.push(start..end);
            end = start;
            continue;
        }
        let part = std::str::from_utf8(&bytes[start..end]).expect("digits and letters are ASCII");
        let stepped = increment_part(part, kind, delta)?;
        let mut result = bytes[..start].to_vec();
        result.extend_from_slice(stepped.as_bytes());
        for range in skipped.iter().rev() {
            result.extend_from_slice(&bytes[range.clone()]);
        }
        return String::from_utf8(result).ok();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::increment_string;

    #[test]
    fn steps_numbers_and_letters() {
        assert_eq!(increment_string("A1", 1).as_deref(), Some("A2"));
        assert_eq!(increment_string("1", 2).as_deref(), Some("3"));
        assert_eq!(increment_string("007", 3).as_deref(), Some("010"));
        assert_eq!(increment_string("99", 1).as_deref(), Some("100"));
        assert_eq!(increment_string("A", 1).as_deref(), Some("B"));
        assert_eq!(increment_string("Z", 1).as_deref(), Some("AA"));
        assert_eq!(increment_string("z", 2).as_deref(), Some("ab"));
        assert_eq!(increment_string("AZ", 1).as_deref(), Some("BA"));
        assert_eq!(increment_string("Row C-", 1).as_deref(), Some("Row D-"));
    }

    #[test]
    fn rejects_text_with_nothing_to_step() {
        assert_eq!(increment_string("", 1), None);
        assert_eq!(increment_string("---", 1), None);
        assert_eq!(increment_string("2", -3), None);
    }
}
