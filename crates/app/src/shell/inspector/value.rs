// Port of KiCad 10.0.8 common/properties/pg_editors.cpp (PG_UNIT_EDITOR, PG_RATIO_EDITOR), common/properties/pg_properties.cpp (PGPROPERTY_STRING, PGPROPERTY_ANGLE), common/widgets/unit_binder.cpp (GetValue, GetDoubleValue, ChangeValue) and include/properties/property_validators.h (VALIDATION_ERROR::Format).

use kelvin_engine::font::strings::{EscapeContext, escape_string};
use kelvin_engine::libeval::numeric::NumericEvaluator;
use kelvin_engine::libeval::units::{EdaDataType, EdaUnits, IuScale, PCB_IU_SCALE, SCH_IU_SCALE, double_value_from_string_units, format_g};
use kelvin_engine::properties::units::{get_text, string_from_value, value_from_string};
use kelvin_engine::properties::value::Rgba;
use kelvin_engine::properties::value::CoordType;
use kelvin_engine::properties::{Display, PropError, Property as Prop, Value, ValueKind};
use kelvin_engine::sch::common::unescape_string;
use serde_json::{Value as Json, json};

use super::super::origin::OriginTransforms;
use super::super::props::trimmed;

pub const NOT_A_VALUE: &str = "You have entered invalid value. Press ESC to cancel editing.";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Doc {
    pub schematic: bool,
    pub units: EdaUnits,
    pub origin: OriginTransforms,
}

impl Doc {
    fn scale(self) -> &'static IuScale {
        if self.schematic { &SCH_IU_SCALE } else { &PCB_IU_SCALE }
    }

    fn nm(self) -> i64 {
        if self.schematic { 100 } else { 1 }
    }
}

fn number(value: &Value) -> Option<f64> {
    match *value {
        Value::Int(v) | Value::Enum(v) | Value::OptInt(Some(v)) => Some(f64::from(v)),
        Value::Long(v) => Some(v as f64),
        Value::Uint(v) => Some(f64::from(v)),
        Value::Double(v) | Value::Angle(v) | Value::OptDouble(Some(v)) => Some(v),
        _ => None,
    }
}

fn data_type(display: Display) -> EdaDataType {
    if display == Display::Area { EdaDataType::Area } else { EdaDataType::Distance }
}

fn with_label(figure: String, units: EdaUnits, data: EdaDataType) -> String {
    if figure.is_empty() {
        return figure;
    }
    let label = get_text(units, data);
    let label = label.trim_start();
    if matches!(units, EdaUnits::Degrees | EdaUnits::Percent) { format!("{figure}{label}") } else { format!("{figure} {label}") }
}

fn displayed_coord(prop: &Prop, n: f64, doc: Doc) -> f64 {
    match prop.coord {
        CoordType::AbsX => doc.origin.to_display_abs([n, 0.0])[0],
        CoordType::AbsY => doc.origin.to_display_abs([0.0, n])[1],
        CoordType::RelX => doc.origin.to_display_rel([n, 0.0])[0],
        CoordType::RelY => doc.origin.to_display_rel([0.0, n])[1],
        CoordType::NotACoord => n,
    }
}

fn internal_coord(prop: &Prop, iu: i64, doc: Doc) -> i64 {
    match prop.coord {
        CoordType::AbsX => doc.origin.from_display_abs([iu, 0])[0],
        CoordType::AbsY => doc.origin.from_display_abs([0, iu])[1],
        CoordType::RelX => doc.origin.from_display_rel([iu, 0])[0],
        CoordType::RelY => doc.origin.from_display_rel([0, iu])[1],
        CoordType::NotACoord => iu,
    }
}

fn decidegrees(display: Display) -> f64 {
    if display == Display::Decidegree { 10.0 } else { 1.0 }
}

pub fn field_text(prop: &Prop, value: &Value, doc: Doc) -> String {
    let Some(n) = number(value) else {
        return match value {
            Value::Str(s) => unescape_string(s),
            _ => String::new(),
        };
    };
    match prop.display {
        Display::Size | Display::Coord | Display::Area => {
            let data = data_type(prop.display);
            let n = if prop.display == Display::Coord { displayed_coord(prop, n, doc) } else { n };
            with_label(string_from_value(doc.scale(), doc.units, n, false, data), doc.units, data)
        }
        Display::Degree | Display::Decidegree => {
            let degrees = if matches!(value, Value::Angle(_)) { n } else { n / decidegrees(prop.display) };
            with_label(string_from_value(doc.scale(), EdaUnits::Degrees, degrees, false, EdaDataType::Distance), EdaUnits::Degrees, EdaDataType::Distance)
        }
        Display::Time => with_label(string_from_value(doc.scale(), EdaUnits::Ps, n, false, EdaDataType::Distance), EdaUnits::Ps, EdaDataType::Distance),
        Display::Ratio => format_g(n, 6),
        Display::Net | Display::Default => match value {
            Value::Double(v) | Value::OptDouble(Some(v)) => trimmed(*v),
            _ => format!("{n}"),
        },
    }
}

fn evaluated(text: &str, units: EdaUnits) -> String {
    let mut eval = NumericEvaluator::new(units);
    if !text.is_empty() && eval.process(text) { eval.result().to_owned() } else { text.to_owned() }
}

fn optional(kind: ValueKind) -> bool {
    matches!(kind, ValueKind::OptInt | ValueKind::OptDouble)
}

fn integer(kind: ValueKind, iu: i64) -> Value {
    match kind {
        ValueKind::Long => Value::Long(iu),
        ValueKind::Uint => Value::Uint(iu as u32),
        ValueKind::OptInt => Value::OptInt(Some(iu as i32)),
        ValueKind::Double => Value::Double(iu as f64),
        ValueKind::OptDouble => Value::OptDouble(Some(iu as f64)),
        _ => Value::Int(iu as i32),
    }
}

fn empty(kind: ValueKind) -> Value {
    if kind == ValueKind::OptDouble { Value::OptDouble(None) } else { Value::OptInt(None) }
}

pub fn parse(prop: &Prop, text: &str, doc: Doc) -> Result<Value, String> {
    let kind = prop.kind;
    if optional(kind) && text.trim().is_empty() {
        return Ok(empty(kind));
    }
    match prop.display {
        Display::Size | Display::Coord | Display::Area => {
            let iu = value_from_string(doc.scale(), doc.units, &evaluated(text, doc.units), data_type(prop.display));
            Ok(integer(kind, if prop.display == Display::Coord { internal_coord(prop, iu, doc) } else { iu }))
        }
        Display::Time => Ok(integer(kind, value_from_string(doc.scale(), EdaUnits::Ps, &evaluated(text, EdaUnits::Ps), EdaDataType::Distance))),
        Display::Degree | Display::Decidegree => {
            let degrees = double_value_from_string_units(doc.scale(), EdaUnits::Degrees, &evaluated(text, EdaUnits::Degrees), EdaDataType::Distance);
            let scaled = degrees * decidegrees(prop.display);
            Ok(match kind {
                ValueKind::Angle => Value::Angle(degrees),
                ValueKind::Double => Value::Double(scaled),
                ValueKind::OptDouble => Value::OptDouble(Some(scaled)),
                _ => integer(kind, scaled.round() as i64),
            })
        }
        Display::Ratio | Display::Net | Display::Default => plain(kind, text),
    }
}

fn plain(kind: ValueKind, text: &str) -> Result<Value, String> {
    fn bad<E>(_: E) -> String {
        NOT_A_VALUE.to_owned()
    }
    let t = text.trim();
    match kind {
        ValueKind::Str => Ok(Value::Str(escape_string(text, EscapeContext::QuotedStr))),
        ValueKind::Int => t.parse::<i64>().map(|v| Value::Int(v as i32)).map_err(bad),
        ValueKind::OptInt => t.parse::<i64>().map(|v| Value::OptInt(Some(v as i32))).map_err(bad),
        ValueKind::Long => t.parse::<i64>().map(Value::Long).map_err(bad),
        ValueKind::Uint => t.parse::<u64>().map(|v| Value::Uint(v as u32)).map_err(bad),
        ValueKind::Double => t.parse::<f64>().map(Value::Double).map_err(bad),
        ValueKind::OptDouble => t.parse::<f64>().map(|v| Value::OptDouble(Some(v))).map_err(bad),
        ValueKind::Angle => t.parse::<f64>().map(Value::Angle).map_err(bad),
        ValueKind::Bool | ValueKind::Enum(_) | ValueKind::Color => Err(NOT_A_VALUE.to_owned()),
    }
}

pub fn to_json(prop: &Prop, value: &Value, doc: Doc) -> Json {
    let per = match prop.display {
        Display::Size | Display::Coord => doc.nm(),
        Display::Area => doc.nm() * doc.nm(),
        _ => 1,
    };
    match *value {
        Value::Int(v) | Value::OptInt(Some(v)) => json!(i64::from(v) * per),
        Value::Long(v) => json!(v * per),
        Value::Uint(v) => json!(i64::from(v) * per),
        Value::Double(v) | Value::OptDouble(Some(v)) => json!(v * per as f64),
        Value::OptInt(None) | Value::OptDouble(None) => Json::Null,
        Value::Angle(v) => json!(v),
        Value::Bool(v) => json!(v),
        Value::Str(ref s) => json!(s),
        Value::Enum(v) => json!(v),
        Value::Color(Rgba { r, g, b, a }) => json!({ "r": r, "g": g, "b": b, "a": a }),
    }
}

pub fn refusal(prop: &Prop, value: &Value, error: &PropError, doc: Doc) -> String {
    let unit = !matches!(value, Value::Double(_) | Value::OptDouble(_));
    let limit = |text: &str| match text.parse::<f64>() {
        Ok(v) => string_from_value(doc.scale(), doc.units, v, unit, EdaDataType::Distance),
        Err(_) => text.to_owned(),
    };
    let message = match error {
        PropError::TooLarge { maximum, .. } => format!("Value must be less than or equal to {}", limit(maximum)),
        PropError::TooSmall { minimum, .. } => format!("Value must be greater than or equal to {}", limit(minimum)),
        other => other.to_string(),
    };
    format!("{}: {message}", prop.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: Prop = Prop::DEFAULT;

    const MM: Doc = Doc { schematic: false, units: EdaUnits::Mm, origin: OriginTransforms::NONE };
    const SCH_MILS: Doc = Doc { schematic: true, units: EdaUnits::Mils, origin: OriginTransforms::NONE };

    fn prop(kind: ValueKind, display: Display) -> Prop {
        Prop { name: "Width", kind, display, ..D }
    }

    #[test]
    fn unit_binder_takes_units_and_arithmetic() {
        let width = prop(ValueKind::Int, Display::Size);
        assert_eq!(parse(&width, "0.25", MM), Ok(Value::Int(250_000)));
        assert_eq!(parse(&width, "0.25 mm", MM), Ok(Value::Int(250_000)));
        assert_eq!(parse(&width, "10mil", MM), Ok(Value::Int(254_000)));
        assert_eq!(parse(&width, "0.2+0.05", MM), Ok(Value::Int(250_000)));
        assert_eq!(parse(&width, "1in/100", MM), Ok(Value::Int(254_000)));
        assert_eq!(parse(&width, "", MM), Ok(Value::Int(0)));
        assert_eq!(parse(&prop(ValueKind::OptInt, Display::Size), " ", MM), Ok(Value::OptInt(None)));
        assert_eq!(parse(&width, "50", SCH_MILS), Ok(Value::Int(12_700)));
    }

    #[test]
    fn editor_text_carries_the_unit_label() {
        let width = prop(ValueKind::Int, Display::Size);
        assert_eq!(field_text(&width, &Value::Int(250_000), MM), "0.25 mm");
        assert_eq!(field_text(&width, &Value::Int(12_700), SCH_MILS), "50 mils");
        assert_eq!(field_text(&prop(ValueKind::Double, Display::Degree), &Value::Double(90.0), MM), "90\u{b0}");
        assert_eq!(field_text(&prop(ValueKind::Int, Display::Decidegree), &Value::Int(900), MM), "90\u{b0}");
        assert_eq!(field_text(&prop(ValueKind::OptInt, Display::Size), &Value::OptInt(None), MM), "");
    }

    #[test]
    fn angles_scale_to_the_property() {
        assert_eq!(parse(&prop(ValueKind::Int, Display::Decidegree), "45", MM), Ok(Value::Int(450)));
        assert_eq!(parse(&prop(ValueKind::Double, Display::Degree), "30+15", MM), Ok(Value::Double(45.0)));
        assert_eq!(parse(&prop(ValueKind::Angle, Display::Decidegree), "12.5\u{b0}", MM), Ok(Value::Angle(12.5)));
    }

    #[test]
    fn plain_values_and_strings() {
        assert_eq!(parse(&prop(ValueKind::Uint, Display::Default), "3", MM), Ok(Value::Uint(3)));
        assert_eq!(parse(&prop(ValueKind::Uint, Display::Default), "-3", MM), Err(NOT_A_VALUE.to_owned()));
        assert_eq!(parse(&prop(ValueKind::OptDouble, Display::Ratio), "", MM), Ok(Value::OptDouble(None)));
        assert_eq!(parse(&prop(ValueKind::Str, Display::Default), "say \"hi\"", MM), Ok(Value::Str("say {dblquote}hi{dblquote}".into())));
    }

    #[test]
    fn json_is_in_nanometres() {
        assert_eq!(to_json(&prop(ValueKind::Int, Display::Size), &Value::Int(12_700), SCH_MILS), json!(1_270_000));
        assert_eq!(to_json(&prop(ValueKind::OptInt, Display::Size), &Value::OptInt(None), MM), Json::Null);
    }

    #[test]
    fn coordinates_show_and_take_the_display_origin_and_the_inverted_axes() {
        use kelvin_engine::geom::V2;
        let doc = Doc { origin: OriginTransforms { origin: V2::new(10_000_000, 20_000_000), invert_x: false, invert_y: true }, ..MM };
        let coordinate = |coord| Prop { name: "Position", kind: ValueKind::Int, display: Display::Coord, coord, ..D };
        let (x, y, dx, dy) = (coordinate(CoordType::AbsX), coordinate(CoordType::AbsY), coordinate(CoordType::RelX), coordinate(CoordType::RelY));
        assert_eq!(field_text(&x, &Value::Int(12_500_000), doc), "2.5 mm");
        assert_eq!(field_text(&y, &Value::Int(23_000_000), doc), "-3 mm");
        assert_eq!(field_text(&dx, &Value::Int(1_000_000), doc), "1 mm");
        assert_eq!(field_text(&dy, &Value::Int(1_000_000), doc), "-1 mm");
        assert_eq!(parse(&x, "2.5", doc), Ok(Value::Int(12_500_000)));
        assert_eq!(parse(&y, "-3", doc), Ok(Value::Int(23_000_000)));
        assert_eq!(parse(&dy, "-1", doc), Ok(Value::Int(1_000_000)));
        assert_eq!(field_text(&x, &Value::Int(12_500_000), MM), "12.5 mm");
    }

    #[test]
    fn a_limit_reads_in_user_units() {
        let radius = prop(ValueKind::Int, Display::Size);
        let error = PropError::TooLarge { actual: "2000000".into(), maximum: "1270000".into() };
        assert_eq!(refusal(&radius, &Value::Int(2_000_000), &error, MM), "Width: Value must be less than or equal to 1.27 mm");
    }
}
