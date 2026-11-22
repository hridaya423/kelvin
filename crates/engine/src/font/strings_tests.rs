use std::cmp::Ordering;

use super::strings::escape_html;
use crate::import::common::string_utils::{replace_illegal_file_name_chars, replace_illegal_file_name_chars_hex, unescape_html};
use crate::jobs::bom_strings::value_string_compare;
use crate::pcb::footprint_editor::trailing_int;
use crate::pcb::sort::str_num_cmp as str_num_cmp_board;
use crate::pcb::units::format_double2str;
use crate::sch::lib_symbol::{str_num_cmp, str_num_cmp_ignore_case};
use crate::sch::variants::{DEFAULT_VARIANT_NAME, sort_variant_names};

fn sign(ordering: Ordering) -> i32 {
    ordering as i32
}

#[test]
fn the_trailing_integer_is_the_run_of_digits_at_the_end() {
    for (text, number) in [("", 0), ("foo", 0), ("0", 0), ("42", 42), ("1001", 1001), ("Foo42", 42), ("12Foo42", 42), ("12Foo4.2", 2)] {
        assert_eq!(trailing_int(text), number, "{text:?}");
    }
}

#[test]
fn the_natural_order_puts_numbers_by_value_and_letters_by_case() {
    let cases = [
        ("a", "b", -1, -1),
        ("b", "a", 1, 1),
        ("a", "a", 0, 0),
        ("a", "A", 1, 0),
        ("A", "a", -1, 0),
        ("a", "", 1, 1),
        ("", "a", -1, -1),
        ("1", "", 1, 1),
        ("", "1", -1, -1),
        ("10", "2", 1, 1),
        ("2", "10", -1, -1),
        ("2", "2", 0, 0),
        ("10", "10", 0, 0),
        ("01", "1", 0, 0),
        ("01a", "1a", 0, 0),
        ("01a", "1b", -1, -1),
        ("01b", "1a", 1, 1),
        ("10 ten", "2 two", 1, 1),
        ("SYM1", "sym2", -1, -1),
        ("sym2", "SYM1", 1, 1),
        ("a10b20c30", "a10b20c31", -1, -1),
        ("a10b20c31", "a10b20c30", 1, 1),
        ("10UF", "10UF", 0, 0),
        ("10uF", "10uF", 0, 0),
        ("u10", "u10", 0, 0),
        ("U10", "U10", 0, 0),
        ("u10", "U10", 1, 0),
        ("U10", "u10", -1, 0),
        ("U10.1", "U10.10", -1, -1),
        ("U10-1", "U10-10", -1, -1),
        ("U10,1", "U10,10", -1, -1),
        ("U10.A", "U10.a", -1, 0),
        ("U10-A", "U10-a", -1, 0),
        ("U10,A", "U10,a", -1, 0),
    ];
    for (first, second, sensitive, insensitive) in cases {
        assert_eq!(sign(str_num_cmp(first, second)), sensitive, "{first} and {second}");
        assert_eq!(sign(str_num_cmp_ignore_case(first, second)), insensitive, "{first} and {second}, ignoring case");
        assert_eq!(str_num_cmp_board(first, second).signum(), sensitive, "{first} and {second}, board");
    }
}

#[test]
fn values_compare_by_their_numeric_value_with_the_unit_letter_as_decimal_point() {
    for (first, second, result) in [
        ("100", "10", 1),
        ("10K", "1K", 1),
        ("10K", "1K5", 1),
        ("10K", "10,000", 0),
        ("1K5", "1.5K", 0),
        ("1K5", "1,5K", 0),
        ("K5", "1K", -1),
        ("1K5", "K55", 1),
        ("1R5", "1.5", 0),
        ("1u5F", "1.5uF", 0),
        ("1\u{b5}5", "1u5", 0),
    ] {
        assert_eq!(value_string_compare(first, second), result, "{first} and {second}");
    }
}

#[test]
fn doubles_print_without_trailing_zeros_and_without_an_exponent() {
    for (value, text) in [(0.0, "0"), (1.0, "1"), (1.05, "1.05"), (0.00001523, "0.00001523"), (0.00000000000000001523, "0"), (623523.0, "623523")] {
        assert_eq!(format_double2str(value), text);
    }
}

#[test]
fn html_text_escapes_and_unescapes_back() {
    for (original, entities) in [("I will display \u{20ac} \u{20ac}", "I will display &#8364; &#x20AC;"), ("&lt;", "&amp;lt;"), ("Don't \u{3a9}", "Don&apos;t \u{3a9}")] {
        assert_eq!(unescape_html(&escape_html(original)), original);
        assert_eq!(unescape_html(entities), original);
    }
}

#[test]
fn illegal_file_name_characters_become_hex_or_the_given_character() {
    assert_eq!(replace_illegal_file_name_chars_hex("valid_filename-123._ok"), "valid_filename-123._ok");
    let hex = replace_illegal_file_name_chars_hex("bad\\name/with?illegal*chars|\"<>.txt");
    for part in ["%5c", "%2f", "%3f", "%2a", "%7c", "%22", "%3c", "%3e", ".txt", "bad"] {
        assert!(hex.contains(part), "{hex}: {part}");
    }
    assert_eq!(replace_illegal_file_name_chars("a*bad?name|file", '_'), "a_bad_name_file");
}

#[test]
fn the_default_variant_sorts_first() {
    let mut names = ["Variant1", DEFAULT_VARIANT_NAME];
    names.sort_by(|a, b| sort_variant_names(a, b));
    assert_eq!(names, [DEFAULT_VARIANT_NAME, "Variant1"]);
}
