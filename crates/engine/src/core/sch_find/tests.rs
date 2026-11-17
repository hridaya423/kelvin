use super::{Mode, Search};

fn search(find: &str, mode: Mode, match_case: bool) -> Search {
    Search {
        find: find.to_string(),
        replace: String::new(),
        match_case,
        mode,
        all_fields: false,
        all_pins: false,
        replace_references: false,
    }
}

fn replaced(text: &str, find: &str, replacement: &str, mode: Mode, match_case: bool) -> (String, bool) {
    let mut text = text.to_string();
    let changed = search(find, mode, match_case).replace_in(&mut text, find, replacement);
    (text, changed)
}

#[test]
fn plain_and_whole_word_matches() {
    assert!(search("r1", Mode::Plain, false).matches("Resistor R1"));
    assert!(!search("r1", Mode::Plain, true).matches("Resistor R1"));
    assert!(search("R1", Mode::WholeWord, false).matches("R10 R1"));
    assert!(!search("R1", Mode::WholeWord, false).matches("R10 xR1 R1_A"));
    assert!(search("R1", Mode::WholeWord, false).matches("(R1)"));
}

#[test]
fn wildcard_matches_the_whole_text() {
    assert!(search("R*", Mode::Wildcard, false).matches("r10"));
    assert!(search("R?", Mode::Wildcard, true).matches("R1"));
    assert!(!search("R?", Mode::Wildcard, true).matches("R10"));
    assert!(search("*1*", Mode::Wildcard, true).matches("C10"));
    assert!(!search("*1", Mode::Wildcard, true).matches("C10"));
    assert!(search("a*b*c", Mode::Wildcard, true).matches("aXbYbZc"));
}

#[test]
fn replace_keeps_the_original_case_outside_the_matches() {
    assert_eq!(replaced("Abc aBc", "ABC", "X", Mode::Plain, false), ("X X".to_string(), true));
    assert_eq!(replaced("Abc aBc", "ABC", "X", Mode::Plain, true), ("Abc aBc".to_string(), false));
    assert_eq!(replaced("R1 R10 R1", "R1", "R2", Mode::WholeWord, true), ("R2 R10 R2".to_string(), true));
    assert_eq!(replaced("a*b", "*", "-", Mode::Wildcard, true), ("a-b".to_string(), true));
    assert_eq!(replaced("", "x", "y", Mode::Plain, true), (String::new(), false));
}
