use kelvin_engine::sexpr::{ParseErrorKind, parse};

#[test]
fn a_quoted_string_ends_on_its_own_line() {
    for source in ["(a \"b\nc\")", "(a \"b\\\nc\")"] {
        assert_eq!(parse(source).unwrap_err().kind, ParseErrorKind::UnterminatedString, "{source:?}");
    }
    assert!(parse("(a \"b\\nc\"\n(d \"e\"))").is_ok());
}
