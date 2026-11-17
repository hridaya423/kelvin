use super::increment_string;

#[test]
fn increment_string_steps_the_last_number_and_keeps_its_width() {
    assert_eq!(increment_string("D0", 1).as_deref(), Some("D1"));
    assert_eq!(increment_string("A09B", 1).as_deref(), Some("A10B"));
    assert_eq!(increment_string("BUS7_2", 3).as_deref(), Some("BUS7_5"));
    assert_eq!(increment_string("007", 1).as_deref(), Some("008"));
    assert_eq!(increment_string("99", 1).as_deref(), Some("100"));
    assert_eq!(increment_string("CLK", 1).as_deref(), Some("CLK"));
    assert_eq!(increment_string("", 1).as_deref(), Some(""));
    assert_eq!(increment_string("R0", -1), None);
}
