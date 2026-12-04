use serde_json::Value;

use crate::core::{ArgDef, ArgKind};

use super::error::AxError;
use super::nm_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Nm,
    Sch,
    Raw,
}

const SCH_NM: f64 = 100.0;
const LARGEST_MM: f64 = 10_000.0;

const LENGTH_WORDS: [&str; 23] = [
    "error", "width", "thickness", "size", "clearance", "gap", "pitch", "radius", "margin", "expansion", "diameter", "drill", "length", "offset", "annular", "hole", "spacing", "grid", "dx", "dy", "distance", "height", "min",
];

const COUNT_WORDS: [&str; 15] = ["percentage", "choice", "index", "steps", "count", "ratio", "precision", "units", "delay", "spokes", "level", "mode", "style", "exponent", "notation"];

fn says_sch(text: &str, schematic: bool) -> bool {
    text.contains("schematic unit") || (schematic && text.contains("internal unit"))
}

fn says_nm(text: &str, schematic: bool) -> bool {
    text.contains("nanometre") || text.contains("nanometer") || text.contains(" nm") || (!schematic && text.contains("internal unit"))
}

fn enumerated(text: &str) -> bool {
    let choices = text.split([',', ':', ';', '(']).filter(|part| {
        let mut words = part.split_whitespace();
        matches!((words.next(), words.next()), (Some(number), Some(word)) if number.parse::<i64>().is_ok() && word != "to" && word.chars().all(char::is_alphabetic))
    });
    choices.count() >= 2
}

fn length_named(name: &str) -> bool {
    let words: Vec<&str> = name.split('_').collect();
    words.iter().any(|word| LENGTH_WORDS.contains(word)) && !words.iter().any(|word| COUNT_WORDS.contains(word)) || matches!(name, "x" | "y")
}

pub fn measure(command_text: &str, arg: &ArgDef, schematic: bool) -> Measure {
    let text = arg.description.to_lowercase();
    let command = command_text.to_lowercase();
    match arg.kind {
        ArgKind::Point | ArgKind::Points | ArgKind::Box | ArgKind::Anchor | ArgKind::Anchors => {
            if says_sch(&text, schematic) || (!says_nm(&text, schematic) && says_sch(&command, schematic)) { Measure::Sch } else { Measure::Nm }
        }
        ArgKind::Integer if enumerated(&text) => Measure::Raw,
        ArgKind::Integer if says_sch(&text, schematic) => Measure::Sch,
        ArgKind::Integer if says_nm(&text, schematic) => Measure::Nm,
        ArgKind::Integer if length_named(arg.name) && says_sch(&command, schematic) => Measure::Sch,
        ArgKind::Integer if length_named(arg.name) && (command.contains("in nanometres") || command.contains("are in nanometres") || command.contains("lengths are in nanometres")) => Measure::Nm,
        _ => Measure::Raw,
    }
}

pub fn doc_kind(measure: Measure, kind: ArgKind) -> Option<&'static str> {
    Some(match (measure, kind) {
        (Measure::Raw, _) => return None,
        (_, ArgKind::Integer) => "length",
        (_, ArgKind::Point) => "[x,y] length",
        (_, ArgKind::Points) => "[x,y][] length",
        (_, ArgKind::Box) => "[x1,y1,x2,y2] length",
        (_, ArgKind::Anchor) => "[x,y] length or \"REF:PIN\"",
        (_, ArgKind::Anchors) => "anchor[]",
        _ => return None,
    })
}

fn units_of(measure: Measure, name: &str, mm: f64) -> Result<i64, AxError> {
    if mm.abs() > LARGEST_MM {
        return Err(AxError::argument(name, format!("{mm} mm is larger than any board; bare numbers are millimetres here"), "write a length with its unit, such as \"0.25mm\", \"10mil\" or \"250000nm\""));
    }
    Ok(match measure {
        Measure::Sch => (mm * 1e6 / SCH_NM).round() as i64,
        _ => (mm * 1e6).round() as i64,
    })
}

pub fn length(measure: Measure, name: &str, value: &Value) -> Result<Option<Value>, AxError> {
    match value {
        Value::Number(number) => {
            let mm = number.as_f64().ok_or_else(|| AxError::argument(name, "the number is out of range", "write a length in mm"))?;
            Ok(Some(Value::from(units_of(measure, name, mm)?)))
        }
        Value::String(text) => {
            let nm = match text.trim().parse::<f64>() {
                Ok(mm) => return Ok(Some(Value::from(units_of(measure, name, mm)?))),
                Err(_) => nm_of(text).ok_or_else(|| AxError::argument(name, format!("{text:?} is not a length"), "write mm as a bare number, or a length with its unit such as \"2.54mm\", \"10mil\" or \"0.1in\""))?,
            };
            Ok(Some(Value::from(match measure {
                Measure::Sch => (nm as f64 / SCH_NM).round() as i64,
                _ => nm,
            })))
        }
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(length(measure, name, item)?.unwrap_or_else(|| item.clone()));
            }
            Ok(Some(Value::Array(out)))
        }
        _ => Ok(None),
    }
}

pub fn raw_integer(name: &str, value: &Value) -> Result<Option<Value>, AxError> {
    let Value::String(text) = value else { return Ok(None) };
    match text.trim().parse::<i64>() {
        Ok(number) => Ok(Some(Value::from(number))),
        Err(_) if nm_of(text).is_some() => Err(AxError::argument(name, format!("`{name}` is a number, not a length"), "pass a whole number")),
        Err(_) => Err(AxError::argument(name, format!("{text:?} is not a whole number"), "pass a whole number")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::COMMANDS;

    #[test]
    fn lengths_are_told_from_counts() {
        let mut lengths = Vec::new();
        let mut counts = Vec::new();
        for command in COMMANDS {
            let schematic = super::super::edit::schematic_side(command.name);
            for arg in command.args.iter().filter(|arg| arg.kind == ArgKind::Integer) {
                match measure(command.description, arg, schematic) {
                    Measure::Raw => counts.push(format!("{}.{}", command.name, arg.name)),
                    measure => lengths.push(format!("{}.{} {measure:?}", command.name, arg.name)),
                }
            }
        }
        for known in ["item.move.dx Nm", "constraints.set.min_clearance Nm", "schematic_formatting.set.connection_grid_size Sch", "schematic_formatting.set.default_text_size Sch"] {
            assert!(lengths.iter().any(|seen| seen == known), "{known} is a length: {lengths:#?}");
        }
        for known in ["board_defaults.set.zone_pad_connection", "board_defaults.set.zone_fill_mode", "board_item.create_array.count"] {
            assert!(!lengths.iter().any(|seen| seen.starts_with(&format!("{known} "))), "{known} is a count: {lengths:#?}");
        }
        assert!(counts.len() > 50, "{counts:?}");
        if std::env::var_os("KELVIN_AX_LIST_LENGTHS").is_some() {
            panic!("{lengths:#?}");
        }
    }

    #[test]
    fn a_bare_number_is_millimetres() {
        assert_eq!(length(Measure::Nm, "dx", &Value::from(1)).unwrap(), Some(Value::from(1_000_000)));
        assert_eq!(length(Measure::Nm, "dx", &Value::from("10mil")).unwrap(), Some(Value::from(254_000)));
        assert_eq!(length(Measure::Sch, "size", &Value::from("1.27mm")).unwrap(), Some(Value::from(12_700)));
        assert_eq!(length(Measure::Nm, "dx", &Value::from("1e-3mm")).unwrap(), Some(Value::from(1_000)));
        assert!(length(Measure::Nm, "dx", &Value::from(2_540_000)).is_err());
        assert_eq!(raw_integer("count", &Value::from("3")).unwrap(), Some(Value::from(3)));
        assert!(raw_integer("count", &Value::from("3mm")).is_err());
    }
}
