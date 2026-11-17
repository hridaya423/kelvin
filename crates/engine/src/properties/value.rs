// Port of KiCad 10.0.8 include/properties/property.h (PROPERTY_DISPLAY, ENUM_MAP, validators) and include/properties/property_validators.h.


use super::item::{Cx, ItemRef};
/// `PROPERTY_DISPLAY`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Default,
    Size,
    Area,
    Coord,
    Degree,
    Decidegree,
    Ratio,
    Time,
    Net,
}

/// `ORIGIN_TRANSFORMS::COORD_TYPES_T`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordType {
    NotACoord,
    AbsX,
    AbsY,
    RelX,
    RelY,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

/// The one value type that crosses the property interface (`wxAny` in KiCad).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i32),
    Long(i64),
    Uint(u32),
    Double(f64),
    Bool(bool),
    Str(String),
    /// An `ENUM_MAP` value, a layer or a net code.
    Enum(i32),
    Color(Rgba),
    /// Degrees.
    Angle(f64),
    OptInt(Option<i32>),
    OptDouble(Option<f64>),
}

/// What an `ENUM_MAP` offers for a property.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Choices {
    Fixed(&'static [(i32, &'static str)]),
    /// `LSET::AllLayersMask()` with `LSET::Name`.
    AllLayers,
    /// A footprint sits on F.Cu or B.Cu only.
    FootprintLayers,
    /// The nets of the board (`PT_NET`); the context supplies them.
    Nets,
    /// A list that the application supplies at run time (fonts, pin types by name); empty here.
    Dynamic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ValueKind {
    Int,
    Long,
    Uint,
    Double,
    Bool,
    Str,
    Enum(Choices),
    Color,
    Angle,
    OptInt,
    OptDouble,
}

impl ValueKind {
    pub fn accepts(self, value: &Value) -> bool {
        matches!(
            (self, value),
            (ValueKind::Int, Value::Int(_))
                | (ValueKind::Long, Value::Long(_))
                | (ValueKind::Uint, Value::Uint(_))
                | (ValueKind::Double, Value::Double(_))
                | (ValueKind::Bool, Value::Bool(_))
                | (ValueKind::Str, Value::Str(_))
                | (ValueKind::Enum(_), Value::Enum(_))
                | (ValueKind::Color, Value::Color(_))
                | (ValueKind::Angle, Value::Angle(_))
                | (ValueKind::OptInt, Value::OptInt(_))
                | (ValueKind::OptDouble, Value::OptDouble(_))
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PropError {
    NoSuchProperty(String),
    NotAvailable,
    ReadOnly,
    WrongType { expected: ValueKind },
    NotAChoice(i32),
    TooLarge { actual: String, maximum: String },
    TooSmall { actual: String, minimum: String },
    Invalid(String),
    /// The property has a setter in KiCad that needs code outside this stream.
    SetterIncomplete(&'static str),
}

impl std::fmt::Display for PropError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PropError::NoSuchProperty(name) => write!(f, "no property \"{name}\""),
            PropError::NotAvailable => write!(f, "the property is not available for this item"),
            PropError::ReadOnly => write!(f, "the property is read-only"),
            PropError::WrongType { expected } => write!(f, "the value does not match the property type {expected:?}"),
            PropError::NotAChoice(value) => write!(f, "{value} is not one of the choices"),
            PropError::TooLarge { maximum, .. } => write!(f, "Value must be less than or equal to {maximum}"),
            PropError::TooSmall { minimum, .. } => write!(f, "Value must be greater than or equal to {minimum}"),
            PropError::Invalid(message) => write!(f, "{message}"),
            PropError::SetterIncomplete(needs) => write!(f, "the setter is incomplete: needs {needs}"),
        }
    }
}

impl std::error::Error for PropError {}

impl Value {
    pub fn as_int(&self) -> Option<i32> {
        match self {
            Value::Int(v) | Value::Enum(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Double(v) => Some(*v),
            Value::Int(v) | Value::Enum(v) => Some(f64::from(*v)),
            Value::Long(v) => Some(*v as f64),
            Value::Uint(v) => Some(f64::from(*v)),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(v) => Some(v),
            _ => None,
        }
    }
}

/// `PROPERTY_VALIDATORS` and the lambdas that registrations pass to `SetValidator`.
#[derive(Debug, Clone, Copy)]
pub enum Validator {
    RangeInt(i32, i32),
    PositiveInt,
    PositiveRatio,
    /// A lambda that the registration passes to `SetValidator` and that reads the item.
    Item(fn(&Cx, &ItemRef, &Value) -> Result<(), PropError>),
}

impl Validator {
    /// A null optional is always valid; a `None` value passes.
    pub fn check(self, cx: &Cx, item: &ItemRef, value: &Value) -> Result<(), PropError> {
        if let Validator::Item(check) = self {
            return check(cx, item, value);
        }
        let int = match value {
            Value::Int(v) | Value::Enum(v) => Some(*v),
            Value::OptInt(Some(v)) => Some(*v),
            Value::OptInt(None) => return Ok(()),
            _ => None,
        };
        match (self, int, value) {
            (Validator::RangeInt(min, max), Some(v), _) => {
                if v > max {
                    Err(PropError::TooLarge { actual: v.to_string(), maximum: max.to_string() })
                } else if v < min {
                    Err(PropError::TooSmall { actual: v.to_string(), minimum: min.to_string() })
                } else {
                    Ok(())
                }
            }
            (Validator::PositiveInt, Some(v), _) => {
                if v < 0 {
                    Err(PropError::TooSmall { actual: v.to_string(), minimum: "0".into() })
                } else {
                    Ok(())
                }
            }
            (Validator::PositiveRatio, _, Value::Double(v)) => {
                if *v > 1.0 {
                    Err(PropError::TooLarge { actual: v.to_string(), maximum: "1".into() })
                } else if *v < 0.0 {
                    Err(PropError::TooSmall { actual: v.to_string(), minimum: "0".into() })
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        }
    }
}
