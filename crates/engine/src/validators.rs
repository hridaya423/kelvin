// Port of KiCad 10.0.8 common/validators.cpp (FIELD_VALIDATOR constructor, GetFieldValidationErrorMessage and
// NETNAME_VALIDATOR::IsValid).

use crate::sch::connectivity::design::ref_des_prefix;
use crate::sch::field::FieldId;

fn excluded_characters(field: FieldId) -> Vec<char> {
    let mut excludes = vec!['\r', '\n', '\t'];
    match field {
        FieldId::Reference => excludes.push(' '),
        FieldId::SheetName => excludes.push('/'),
        _ => {}
    }
    excludes
}

fn cannot_be_empty(field: FieldId) -> bool {
    matches!(field, FieldId::Reference | FieldId::SheetName | FieldId::SheetFilename)
}

fn character_name(character: char) -> String {
    match character {
        '\r' => "carriage return".to_string(),
        '\n' => "line feed".to_string(),
        '\t' => "tab".to_string(),
        ' ' => "space".to_string(),
        other => format!("'{other}'"),
    }
}

fn joined_names(names: &[String]) -> String {
    let mut joined = String::new();
    for (index, name) in names.iter().enumerate() {
        if !joined.is_empty() {
            if names.len() == 2 {
                joined.push_str(" or ");
            } else if index < names.len() - 2 {
                joined.push_str(", or ");
            } else {
                joined.push_str(", ");
            }
        }
        joined.push_str(name);
    }
    joined
}

pub fn get_field_validation_error_message(field: FieldId, value: &str) -> String {
    if cannot_be_empty(field) && value.is_empty() {
        return match field {
            FieldId::SheetName => "A sheet must have a name.",
            FieldId::SheetFilename => "A sheet must have a file specified.",
            _ => "The value of the field cannot be empty.",
        }
        .to_string();
    }

    let found: Vec<String> = excluded_characters(field).into_iter().filter(|character| value.contains(*character)).map(character_name).collect();
    if !found.is_empty() {
        let bad = joined_names(&found);
        return match field {
            FieldId::Reference => format!("The reference designator cannot contain {bad} character(s)."),
            FieldId::Value => format!("The value field cannot contain {bad} character(s)."),
            FieldId::Footprint => format!("The footprint field cannot contain {bad} character(s)."),
            FieldId::Datasheet => format!("The datasheet field cannot contain {bad} character(s)."),
            FieldId::SheetName => format!("The sheet name cannot contain {bad} character(s)."),
            FieldId::SheetFilename => format!("The sheet filename cannot contain {bad} character(s)."),
            _ => format!("The field cannot contain {bad} character(s)."),
        };
    }

    if field == FieldId::Reference && value.contains("${") {
        return "The reference designator cannot contain text variable references".to_string();
    }
    if field == FieldId::Reference && ref_des_prefix(value).is_empty() {
        return "References must start with a letter.".to_string();
    }
    String::new()
}

pub fn netname_validator_is_valid(value: &str, allow_spaces: bool) -> String {
    if value.contains('\r') || value.contains('\n') {
        return "Signal names cannot contain CR or LF characters".to_string();
    }
    if !allow_spaces && (value.contains(' ') || value.contains('\t')) {
        return "Signal names cannot contain spaces".to_string();
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_name_without_a_slash_is_valid_and_one_with_a_slash_is_rejected() {
        for (input, expected) in [
            ("SimpleSheet", "SimpleSheet"),
            ("POWER PROTECTION/MONITORING", "POWER PROTECTION_MONITORING"),
            ("A/B/C", "A_B_C"),
            ("/", "_"),
            ("no_slash_here", "no_slash_here"),
            ("trailing/", "trailing_"),
            ("/leading", "_leading"),
        ] {
            let sanitized = input.replace('/', "_");
            assert_eq!(sanitized, expected);
            assert_eq!(get_field_validation_error_message(FieldId::SheetName, &sanitized), "", "{sanitized}");
        }
        assert_eq!(get_field_validation_error_message(FieldId::SheetName, "POWER PROTECTION/MONITORING"), "The sheet name cannot contain '/' character(s).");
    }

    #[test]
    fn the_messages_follow_the_field_and_join_the_characters_as_kicad_does() {
        assert_eq!(get_field_validation_error_message(FieldId::SheetName, ""), "A sheet must have a name.");
        assert_eq!(get_field_validation_error_message(FieldId::SheetFilename, ""), "A sheet must have a file specified.");
        assert_eq!(get_field_validation_error_message(FieldId::Reference, ""), "The value of the field cannot be empty.");
        assert_eq!(get_field_validation_error_message(FieldId::Value, ""), "");
        assert_eq!(get_field_validation_error_message(FieldId::Reference, "R 1"), "The reference designator cannot contain space character(s).");
        assert_eq!(get_field_validation_error_message(FieldId::Reference, "R\t1"), "The reference designator cannot contain tab character(s).");
        assert_eq!(get_field_validation_error_message(FieldId::Value, "a\nb\tc"), "The value field cannot contain line feed or tab character(s).");
        assert_eq!(get_field_validation_error_message(FieldId::Footprint, "a\r\nb\tc"), "The footprint field cannot contain carriage return, line feed, tab character(s).");
        assert_eq!(get_field_validation_error_message(FieldId::Reference, "${x}"), "The reference designator cannot contain text variable references");
        assert_eq!(get_field_validation_error_message(FieldId::Reference, "12?"), "References must start with a letter.");
        assert_eq!(get_field_validation_error_message(FieldId::Reference, "R12"), "");
    }

    #[test]
    fn a_netname_may_hold_spaces_unless_the_validator_forbids_them() {
        assert_eq!(netname_validator_is_valid("Net with spaces", true), "");
        assert_eq!(netname_validator_is_valid("Single_word", true), "");
        assert_ne!(netname_validator_is_valid("Net with spaces", false), "");
        assert_eq!(netname_validator_is_valid("Single_word", false), "");
        for allow in [true, false] {
            assert_ne!(netname_validator_is_valid("Net\nname", allow), "");
            assert_ne!(netname_validator_is_valid("Net\rname", allow), "");
        }
        assert_ne!(netname_validator_is_valid("Net\twith\ttabs", false), "");
        assert_eq!(netname_validator_is_valid("Net\twith\ttabs", true), "");
    }
}
