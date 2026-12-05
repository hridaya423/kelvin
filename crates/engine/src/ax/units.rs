use serde_json::Value;

use crate::core::{ArgDef, ArgKind};

use super::error::AxError;
use super::nm_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Nm,
    Sch,
    Mm,
    Raw,
}

pub const SCH_NM: i64 = 100;
const LARGEST_MM: f64 = 10_000.0;
const LARGEST_RADIUS_MM: f64 = 1_000.0;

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
        ArgKind::Json | ArgKind::Number if text.contains("in millimetres") && !arg.name.ends_with("_mm") => Measure::Mm,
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
        (Measure::Mm, _) => "nm",
        (_, ArgKind::Integer) => "nm",
        (_, ArgKind::Point) => "[x,y] nm",
        (_, ArgKind::Points) => "[x,y][] nm",
        (_, ArgKind::Box) => "[x1,y1,x2,y2] nm",
        (_, ArgKind::Anchor) => "[x,y] nm or \"REF:PIN\"",
        (_, ArgKind::Anchors) => "anchor[]",
        _ => return None,
    })
}

pub fn length(measure: Measure, name: &str, value: &Value) -> Result<Option<Value>, AxError> {
    match value {
        Value::String(text) => {
            let nm = nm_of(text).ok_or_else(|| AxError::argument(name, format!("{text:?} is not a length"), "write a whole number of nanometres, or a length with its unit such as \"2.54mm\", \"10mil\" or \"0.1in\""))?;
            if nm.unsigned_abs() as f64 > LARGEST_MM * 1e6 {
                return Err(AxError::argument(name, format!("{text} is larger than any board"), "write a length with its unit, such as \"0.25mm\""));
            }
            match measure {
                Measure::Sch if nm % SCH_NM != 0 => Err(AxError::argument(
                    name,
                    format!("{text} is not a whole number of schematic units: a schematic stores lengths in steps of 100 nm"),
                    format!("write a multiple of 100 nm, such as \"{}mm\"", (nm as f64 / SCH_NM as f64).round() * SCH_NM as f64 / 1e6),
                )),
                Measure::Sch => Ok(Some(Value::from(nm / SCH_NM))),
                Measure::Mm => Ok(Some(Value::from(nm as f64 / 1e6))),
                _ => Ok(Some(Value::from(nm))),
            }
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

pub fn facade_lengths(mut args: Value) -> Result<Value, AxError> {
    let Some(fields) = args.as_object_mut() else { return Ok(args) };
    for (name, value) in fields.iter_mut().filter(|(name, _)| matches!(name.as_str(), "near" | "place" | "radius" | "box")) {
        match value {
            Value::Array(items) => {
                for item in items {
                    *item = facade_mm(name, item)?;
                }
            }
            Value::String(_) if name != "radius" => {}
            other => *other = facade_mm(name, other)?,
        }
    }
    Ok(args)
}

fn facade_mm(name: &str, value: &Value) -> Result<Value, AxError> {
    let (largest, what) = match name {
        "radius" => (LARGEST_RADIUS_MM, "search radius"),
        _ => (LARGEST_MM, "board"),
    };
    let mm = match value {
        Value::Number(number) => number.as_f64().unwrap_or(f64::INFINITY),
        Value::String(text) => nm_of(text).ok_or_else(|| AxError::argument(name, format!("{text:?} is not a length"), "write millimetres, or a length with its unit such as \"87.63mm\""))? as f64 / 1e6,
        _ => return Ok(value.clone()),
    };
    match value {
        Value::Number(number) if mm.abs() > largest => Err(AxError::argument(
            name,
            format!("{number} mm is larger than any {what}: a number here is millimetres, and this one looks like nanometres from a read"),
            format!("write {} (millimetres) or \"{number}nm\"; in a script, toMm(x) turns a read into millimetres", mm / 1e6),
        )),
        _ if mm.abs() > largest => Err(AxError::argument(name, format!("{value} is larger than any {what}"), "write a length with its unit, such as \"87.63mm\"")),
        _ => Ok(Value::from(mm)),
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
    fn a_length_is_a_string_with_its_unit() {
        assert_eq!(length(Measure::Nm, "dx", &Value::from(1)).unwrap(), None);
        assert_eq!(length(Measure::Nm, "dx", &Value::from("250000nm")).unwrap(), Some(Value::from(250_000)));
        assert!(length(Measure::Nm, "dx", &Value::from("2.54")).is_err());
        assert!(length(Measure::Nm, "dx", &Value::from("20000mm")).is_err());
        assert_eq!(length(Measure::Nm, "dx", &Value::from("10mil")).unwrap(), Some(Value::from(254_000)));
        assert_eq!(length(Measure::Sch, "size", &Value::from("1.27mm")).unwrap(), Some(Value::from(12_700)));
        assert_eq!(length(Measure::Nm, "dx", &Value::from("1e-3mm")).unwrap(), Some(Value::from(1_000)));
        assert_eq!(raw_integer("count", &Value::from("3")).unwrap(), Some(Value::from(3)));
        assert!(raw_integer("count", &Value::from("3mm")).is_err());
    }
}
