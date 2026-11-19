// Port of KiCad 10.0.8 pcbnew/drc/rule_editor/drc_re_validator_numeric_ctrl.cpp, drc_re_validator_min_max_ctrl.cpp, drc_re_validator_min_preferred_max_ctrl.cpp, drc_re_validator_checkbox_list.cpp, drc_re_validator_combo_ctrl.cpp, and the validators of drc_rule_editor_utils.cpp. A control is given as its text, its check states, or its selection.

use super::constraint_data::wx_is_space;
use super::enums::ValidationResult;
use super::utils::format_error_message;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericCtrlState {
    Valid,
    Empty,
    NotNumeric,
    NotInteger,
    NotGreaterThanZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinMaxState {
    Valid,
    MinGreaterThanMax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinPreferredMaxState {
    Valid,
    MinGreaterThanPreferred,
    PreferredGreaterThanMax,
    MinGreaterThanMax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckboxListState {
    Valid,
    NotSelected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComboCtrlState {
    Valid,
    NothingSelected,
}

/// A number that C's `strtod` reads at the start of a text: its value, the bytes it used, and whether it is out of
/// range (`ERANGE`). `None` when no number starts the text.
fn c_strtod(text: &str) -> Option<(f64, usize, bool)> {
    let bytes = text.as_bytes();
    let mut pos = bytes.iter().take_while(|b| wx_is_space(**b as char)).count();
    let start = pos;
    if matches!(bytes.get(pos), Some(b'+' | b'-')) {
        pos += 1;
    }

    let rest = text[pos..].to_ascii_lowercase();
    for word in ["infinity", "inf", "nan"] {
        if rest.starts_with(word) {
            let end = pos + word.len();
            let value: f64 = text[start..end].to_ascii_lowercase().parse().ok()?;
            return Some((value, end, false));
        }
    }

    let digits = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let int_digits = digits(pos);
    pos += int_digits;
    let mut frac_digits = 0;
    if bytes.get(pos) == Some(&b'.') {
        frac_digits = digits(pos + 1);
        if int_digits + frac_digits > 0 {
            pos += 1 + frac_digits;
        }
    }
    if int_digits + frac_digits == 0 {
        return None;
    }
    if matches!(bytes.get(pos), Some(b'e' | b'E')) {
        let mut exp = pos + 1;
        if matches!(bytes.get(exp), Some(b'+' | b'-')) {
            exp += 1;
        }
        let exp_digits = digits(exp);
        if exp_digits > 0 {
            pos = exp + exp_digits;
        }
    }

    let literal = &text[start..pos];
    let value: f64 = literal.parse().ok()?;
    let has_nonzero_digit = literal.split(['e', 'E']).next().is_some_and(|mantissa| mantissa.bytes().any(|b| (b'1'..=b'9').contains(&b)));
    let out_of_range = value.is_infinite() || (value == 0.0 && has_nonzero_digit);
    Some((value, pos, out_of_range))
}

/// A number that C's `strtol` reads at the start of a text in base 10 into a 32-bit `long`.
fn c_strtol(text: &str) -> Option<(i64, usize, bool)> {
    let bytes = text.as_bytes();
    let mut pos = bytes.iter().take_while(|b| wx_is_space(**b as char)).count();
    let start = pos;
    if matches!(bytes.get(pos), Some(b'+' | b'-')) {
        pos += 1;
    }
    let count = bytes[pos..].iter().take_while(|b| b.is_ascii_digit()).count();
    if count == 0 {
        return None;
    }
    pos += count;
    let value: i128 = text[start..pos].parse().unwrap_or(i128::MAX);
    let out_of_range = value > i128::from(i32::MAX) || value < i128::from(i32::MIN);
    Some((value.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i64, pos, out_of_range))
}

/// `wxString::ToDouble`: the value of the number at the start of the text, and whether the whole text is that number.
pub fn wx_to_double(text: &str) -> (f64, bool) {
    match c_strtod(text) {
        Some((value, end, out_of_range)) => (value, end == text.len() && !out_of_range),
        None => (0.0, false),
    }
}

pub fn wx_to_long(text: &str) -> Option<i64> {
    match c_strtol(text) {
        Some((value, end, false)) if end == text.len() => Some(value),
        _ => None,
    }
}

/// `VALIDATOR_NUMERIC_CTRL::Validate`.
pub fn validate_numeric_text(text: &str, can_be_zero: bool, integer_only: bool) -> NumericCtrlState {
    let value = text.trim_matches(wx_is_space);
    if value.is_empty() {
        return NumericCtrlState::Empty;
    }

    let buf = value.replace(',', ".");

    if integer_only {
        let Some(int_val) = wx_to_long(&buf) else {
            return NumericCtrlState::NotInteger;
        };
        if !can_be_zero && int_val <= 0 {
            return NumericCtrlState::NotGreaterThanZero;
        }
    } else {
        let (float_val, ok) = wx_to_double(&buf);
        if !ok {
            return NumericCtrlState::NotNumeric;
        }
        if !can_be_zero && float_val <= 0.0 {
            return NumericCtrlState::NotGreaterThanZero;
        }
    }

    NumericCtrlState::Valid
}

/// `VALIDATE_MIN_MAX_CTRL::Validate`.
pub fn validate_min_max_text(min_text: &str, max_text: &str) -> MinMaxState {
    let (min_value, _) = wx_to_double(min_text);
    let (max_value, _) = wx_to_double(max_text);
    if min_value > max_value { MinMaxState::MinGreaterThanMax } else { MinMaxState::Valid }
}

/// `VALIDATE_MIN_PREFERRED_MAX_CTRL::Validate`.
pub fn validate_min_preferred_max_text(min_text: &str, preferred_text: &str, max_text: &str) -> MinPreferredMaxState {
    let (min_value, _) = wx_to_double(min_text);
    let (preferred_value, _) = wx_to_double(preferred_text);
    let (max_value, _) = wx_to_double(max_text);
    if min_value > preferred_value {
        MinPreferredMaxState::MinGreaterThanPreferred
    } else if preferred_value > max_value {
        MinPreferredMaxState::PreferredGreaterThanMax
    } else if min_value > max_value {
        MinPreferredMaxState::MinGreaterThanMax
    } else {
        MinPreferredMaxState::Valid
    }
}

/// `VALIDATE_CHECKBOX_LIST::Validate`.
pub fn validate_checkbox_list(checked: &[bool]) -> CheckboxListState {
    if checked.iter().any(|&c| c) { CheckboxListState::Valid } else { CheckboxListState::NotSelected }
}

/// `VALIDATOR_COMBO_CTRL::Validate`; `wxNOT_FOUND` is -1.
pub fn validate_combo_selection(selection: i32) -> ComboCtrlState {
    if selection == -1 { ComboCtrlState::NothingSelected } else { ComboCtrlState::Valid }
}

fn add_numbered(error_count: &mut i32, validation_message: &mut String, message: &str) -> bool {
    *error_count += 1;
    validation_message.push_str(&format_error_message(*error_count, message));
    false
}

/// `DRC_RULE_EDITOR_UTILS::ValidateNumericCtrl`.
pub fn validate_numeric_ctrl(text: &str, label: &str, can_be_zero: bool, error_count: &mut i32, validation_message: &mut String) -> bool {
    match validate_numeric_text(text, can_be_zero, false) {
        NumericCtrlState::Empty => add_numbered(error_count, validation_message, &format!("{label} should not be empty.")),
        NumericCtrlState::NotNumeric => {
            add_numbered(error_count, validation_message, &format!("The value of {label} must be a valid number."))
        }
        NumericCtrlState::NotGreaterThanZero => {
            add_numbered(error_count, validation_message, &format!("The value of {label} must be greater than 0."))
        }
        NumericCtrlState::Valid | NumericCtrlState::NotInteger => true,
    }
}

/// `DRC_RULE_EDITOR_UTILS::ValidateIntegerCtrl`.
pub fn validate_integer_ctrl(text: &str, label: &str, can_be_zero: bool, error_count: &mut i32, validation_message: &mut String) -> bool {
    match validate_numeric_text(text, can_be_zero, true) {
        NumericCtrlState::Empty => add_numbered(error_count, validation_message, &format!("{label} should not be empty.")),
        NumericCtrlState::NotInteger => {
            add_numbered(error_count, validation_message, &format!("The value of {label} must be a valid integer."))
        }
        NumericCtrlState::NotGreaterThanZero => {
            add_numbered(error_count, validation_message, &format!("The value of {label} must be greater than 0."))
        }
        NumericCtrlState::Valid | NumericCtrlState::NotNumeric => true,
    }
}

/// `DRC_RULE_EDITOR_UTILS::ValidateComboCtrl`.
pub fn validate_combo_ctrl(selection: i32, label: &str, error_count: &mut i32, validation_message: &mut String) -> bool {
    match validate_combo_selection(selection) {
        ComboCtrlState::NothingSelected => add_numbered(error_count, validation_message, &format!("Please choose {label}.")),
        ComboCtrlState::Valid => true,
    }
}

/// `DRC_RULE_EDITOR_UTILS::ValidateMinMaxCtrl`.
pub fn validate_min_max_ctrl(
    min_text: &str,
    max_text: &str,
    min_label: &str,
    max_label: &str,
    error_count: &mut i32,
    validation_message: &mut String,
) -> bool {
    match validate_min_max_text(min_text, max_text) {
        MinMaxState::MinGreaterThanMax => {
            add_numbered(error_count, validation_message, &format!("{min_label} value cannot be greater than {max_label} value."))
        }
        MinMaxState::Valid => true,
    }
}

/// `DRC_RULE_EDITOR_UTILS::ValidateMinPreferredMaxCtrl`.
#[allow(clippy::too_many_arguments)]
pub fn validate_min_preferred_max_ctrl(
    min_text: &str,
    preferred_text: &str,
    max_text: &str,
    min_label: &str,
    preferred_label: &str,
    max_label: &str,
    error_count: &mut i32,
    validation_message: &mut String,
) -> bool {
    let (first, second) = match validate_min_preferred_max_text(min_text, preferred_text, max_text) {
        MinPreferredMaxState::MinGreaterThanPreferred => (min_label, preferred_label),
        MinPreferredMaxState::PreferredGreaterThanMax => (preferred_label, max_label),
        MinPreferredMaxState::MinGreaterThanMax => (min_label, max_label),
        MinPreferredMaxState::Valid => return true,
    };
    add_numbered(error_count, validation_message, &format!("{first} value cannot be greater than {second} value."))
}

/// `DRC_RULE_EDITOR_UTILS::ValidateCheckBoxCtrls`.
pub fn validate_check_box_ctrls(checked: &[bool], label: &str, error_count: &mut i32, validation_message: &mut String) -> bool {
    match validate_checkbox_list(checked) {
        CheckboxListState::NotSelected => {
            add_numbered(error_count, validation_message, &format!("Please select at least one option from {label} list."))
        }
        CheckboxListState::Valid => true,
    }
}

pub fn validate_numeric_value(value: f64, can_be_zero: bool, label: &str, result: &mut ValidationResult) -> bool {
    if !can_be_zero && value <= 0.0 {
        result.add_error(&format!("The value of {label} must be greater than 0."));
        return false;
    }
    true
}

/// `ValidateNumericString`: `std::stol` and `std::stod`, which skip leading white space and reject a number out of
/// range.
pub fn validate_numeric_string(value_str: &str, can_be_zero: bool, integer_only: bool, label: &str, result: &mut ValidationResult) -> bool {
    if value_str.is_empty() {
        result.add_error(&format!("{label} should not be empty."));
        return false;
    }

    let invalid = if integer_only { format!("The value of {label} must be a valid integer.") } else { format!("The value of {label} must be a valid number.") };

    let parsed = if integer_only {
        c_strtol(value_str).map(|(value, end, out_of_range)| (value as f64, end, out_of_range))
    } else {
        c_strtod(value_str)
    };

    let Some((value, end, false)) = parsed else {
        result.add_error(&invalid);
        return false;
    };

    if end != value_str.len() {
        result.add_error(&invalid);
        return false;
    }

    if !can_be_zero && value <= 0.0 {
        result.add_error(&format!("The value of {label} must be greater than 0."));
        return false;
    }

    true
}

pub fn validate_min_max(min: f64, max: f64, min_label: &str, max_label: &str, result: &mut ValidationResult) -> bool {
    if min > max {
        result.add_error(&format!("{min_label} value cannot be greater than {max_label} value."));
        return false;
    }
    true
}

pub fn validate_min_preferred_max(
    min: f64,
    preferred: f64,
    max: f64,
    min_label: &str,
    pref_label: &str,
    max_label: &str,
    result: &mut ValidationResult,
) -> bool {
    let mut valid = true;
    if min > preferred {
        result.add_error(&format!("{min_label} value cannot be greater than {pref_label} value."));
        valid = false;
    }
    if preferred > max {
        result.add_error(&format!("{pref_label} value cannot be greater than {max_label} value."));
        valid = false;
    }
    if min > max {
        result.add_error(&format!("{min_label} value cannot be greater than {max_label} value."));
        valid = false;
    }
    valid
}

pub fn validate_at_least_one_selected(selected: &[bool], label: &str, result: &mut ValidationResult) -> bool {
    if selected.iter().any(|&s| s) {
        return true;
    }
    result.add_error(&format!("Please select at least one option from {label} list."));
    false
}

pub fn validate_selection(selection_index: i32, label: &str, result: &mut ValidationResult) -> bool {
    if selection_index < 0 {
        result.add_error(&format!("Please choose {label}."));
        return false;
    }
    true
}
