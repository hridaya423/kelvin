// Port of KiCad 10.0.8 eeschema/sim/sim_model.cpp (SIM_MODEL::InferSimModel).

use std::sync::LazyLock;

use regex::Regex;

use super::model::{
    Resolve, SIM_DEVICE_FIELD, SIM_DEVICE_SUBTYPE_FIELD, SIM_LIBRARY_FIELD, SIM_NAME_FIELD, SIM_PARAMS_FIELD, SIM_PINS_FIELD,
    SIM_VALUE_FIELD, SimField, get_field_value,
};
use super::value::Notation;

/// The `Sim.*` field values that `InferSimModel` fills in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inferred {
    pub device_type: String,
    pub model_type: String,
    pub model_params: String,
    pub pin_map: String,
}

static IDEAL_VAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9\\,. ]+)([fFpPnNuUmMkKgGtTμµ𝛍𝜇𝝁 ]|M(e|E)(g|G))?([fFhHΩΩ𝛀𝛺𝝮rR]|ohm)?([-1-9 ]*)([fFhHΩΩ𝛀𝛺𝝮rR]|ohm)?$")
        .expect("the ideal value pattern is valid")
});

static SOURCE_VAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9\\,. ]+)([fFpPnNuUmMkKgGtTμµ𝛍𝜇𝝁 ]|M(e|E)(g|G))?([vVaA])?([-1-9 ]*)([vVaA])?$")
        .expect("the source value pattern is valid")
});

fn convert_notation(units: &str, notation: Notation) -> String {
    if units == "µ" || units == "μ" {
        return "u".to_string();
    }
    match notation {
        Notation::Spice if units == "M" => "Meg".to_string(),
        Notation::Si if capitalize(units) == "Meg" => "M".to_string(),
        _ => units.to_string(),
    }
}

/// `wxString::Capitalize`.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars.flat_map(char::to_lowercase)).collect(),
        None => String::new(),
    }
}

/// Reads `.` and `,` as decimal or thousands separators and rewrites the mantissa with a `.` decimal separator.
fn convert_separators(mantissa: &mut String) -> bool {
    *mantissa = mantissa.replace(' ', "");
    let chars: Vec<char> = mantissa.chars().collect();
    let mut ambiguous = '?';
    let mut thousands = '?';
    let mut thousands_found = false;
    let mut decimal = '?';
    let mut decimal_found = false;
    let mut digits = 0;
    for ii in (0..chars.len()).rev() {
        let c = chars[ii];
        if c.is_ascii_digit() {
            digits += 1;
        } else if c == '.' || c == ',' {
            if decimal != '?' || thousands != '?' {
                if c == decimal {
                    if thousands_found || decimal_found {
                        return false;
                    }
                    decimal_found = true;
                } else if c == thousands {
                    if digits != 3 {
                        return false;
                    }
                    thousands_found = true;
                }
            } else if ambiguous != '?' {
                if c == ambiguous {
                    thousands = ambiguous;
                    thousands_found = true;
                    decimal = if c == '.' { ',' } else { '.' };
                } else {
                    decimal = ambiguous;
                    decimal_found = true;
                    thousands = c;
                    thousands_found = true;
                }
            } else if (ii == 1 && chars[0] == '0') || digits != 3 {
                decimal = c;
                decimal_found = true;
                thousands = if c == '.' { ',' } else { '.' };
            } else {
                ambiguous = c;
            }
            digits = 0;
        } else {
            digits = 0;
        }
    }
    if decimal == '?' && thousands == '?' {
        decimal = '.';
        thousands = ',';
    }
    *mantissa = mantissa.replace(thousands, "").replace(decimal, ".");
    true
}

fn group<'t>(captures: &regex::Captures<'t>, index: usize) -> &'t str {
    captures.get(index).map_or("", |m| m.as_str())
}

/// The value of a numeric field: the mantissa with its fraction digits and the converted exponent prefix.
fn number_value(captures: &regex::Captures, notation: Notation) -> Option<String> {
    let mut mantissa = group(captures, 1).to_string();
    let exponent = group(captures, 2);
    let fraction = group(captures, 6);
    if !convert_separators(&mut mantissa) {
        return None;
    }
    Some(if mantissa.contains('.') || fraction.is_empty() {
        format!("{mantissa}{}", convert_notation(exponent, notation))
    } else {
        format!("{mantissa}.{fraction}{}", convert_notation(exponent, notation))
    })
}

fn first_char(text: &str) -> &str {
    text.char_indices().nth(1).map_or(text, |(end, _)| &text[..end])
}

/// `SIM_MODEL::InferSimModel`: the R, L, C, V or I model of a two-pin symbol without a model, or `None`.
/// `pin_numbers` are the symbol's pins in number order.
pub fn infer_sim_model(
    prefix: &str,
    pin_numbers: &[String],
    fields: &[SimField],
    resolve: Resolve,
    depth: i32,
    notation: Notation,
) -> Option<Inferred> {
    let field = |name: &str| get_field_value(Some(fields), name, resolve, depth);
    let library = field(SIM_LIBRARY_FIELD);
    let model_name = field(SIM_NAME_FIELD);
    let mut value = field(SIM_VALUE_FIELD);
    let mut inferred = Inferred {
        device_type: field(SIM_DEVICE_FIELD),
        model_type: field(SIM_DEVICE_SUBTYPE_FIELD),
        model_params: field(SIM_PARAMS_FIELD),
        pin_map: field(SIM_PINS_FIELD),
    };
    if pin_numbers.len() != 2 {
        return None;
    }
    let prefix_letter = first_char(prefix);
    let default_pin_map = format!("{}=+ {}=-", pin_numbers[0], pin_numbers[1]);
    let device = inferred.device_type.as_str();
    if (matches!(device, "R" | "L" | "C") && inferred.model_type.is_empty())
        || (library.is_empty()
            && model_name.is_empty()
            && device.is_empty()
            && inferred.model_type.is_empty()
            && !value.is_empty()
            && (prefix.starts_with('R') || prefix.starts_with('L') || prefix.starts_with('C')))
    {
        if inferred.model_params.is_empty() {
            let param = prefix_letter.to_lowercase();
            match IDEAL_VAL.captures(&value) {
                Some(captures) => inferred.model_params = format!("{param}=\"{}\"", number_value(&captures, notation)?),
                None => {
                    inferred.model_type = "=".to_string();
                    inferred.model_params = format!("{param}=\"{value}\"");
                }
            }
        }
        if inferred.device_type.is_empty() {
            inferred.device_type = prefix_letter.to_string();
        }
        if inferred.pin_map.is_empty() {
            inferred.pin_map = default_pin_map;
        }
        return Some(inferred);
    }
    if (matches!(device, "V" | "I") && (inferred.model_type.is_empty() || inferred.model_type == "DC"))
        || (device.is_empty()
            && inferred.model_type.is_empty()
            && !value.is_empty()
            && (prefix.starts_with('V') || prefix.starts_with('I')))
    {
        if !value.is_empty() {
            let mut param = "dc";
            if let Some(rest) = value.strip_prefix("DC ") {
                value = rest.to_string();
            } else if let Some(rest) = value.strip_prefix("AC ") {
                value = rest.to_string();
                param = "ac";
            }
            let params = &inferred.model_params;
            inferred.model_params = match SOURCE_VAL.captures(&value) {
                Some(captures) => format!("{param}=\"{}\" {params}", number_value(&captures, notation)?),
                None => format!("{param}=\"{value}\" {params}"),
            };
        }
        if inferred.device_type.is_empty() {
            inferred.device_type = prefix_letter.to_string();
        }
        if inferred.model_type.is_empty() {
            inferred.model_type = "DC".to_string();
        }
        if inferred.pin_map.is_empty() {
            inferred.pin_map = default_pin_map;
        }
        return Some(inferred);
    }
    None
}
