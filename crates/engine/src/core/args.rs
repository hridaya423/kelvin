use serde_json::{Map, Value, json};

use crate::kiid::Kiid;

use super::CommandError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    Id,
    Ids,
    Text,
    Integer,
    Box,
    Bool,
    /// `[x, y]` in nanometres.
    Point,
    /// A list of `[x, y]` points in nanometres.
    Points,
    /// A decimal number, such as an angle in degrees.
    Number,
    /// Any JSON value, `null` included; the argument's description says what it holds.
    Json,
}

/// One argument of a command or a query. `default` is JSON text.
#[derive(Debug, Clone, Copy)]
pub struct ArgDef {
    pub name: &'static str,
    pub kind: ArgKind,
    pub required: bool,
    pub default: Option<&'static str>,
    pub description: &'static str,
    pub values: &'static [&'static str],
}

impl ArgDef {
    pub const fn new(name: &'static str, kind: ArgKind, description: &'static str) -> ArgDef {
        ArgDef { name, kind, required: false, default: None, description, values: &[] }
    }

    pub const fn required(self) -> ArgDef {
        ArgDef { required: true, ..self }
    }

    pub const fn default(self, json: &'static str) -> ArgDef {
        ArgDef { default: Some(json), ..self }
    }

    pub const fn values(self, values: &'static [&'static str]) -> ArgDef {
        ArgDef { values, ..self }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum ArgValue {
    Id(Kiid),
    Ids(Vec<Kiid>),
    Text(String),
    Integer(i64),
    Box([i64; 4]),
    Bool(bool),
    Point([i64; 2]),
    Points(Vec<[i64; 2]>),
    Number(f64),
    Json(Value),
}

/// Arguments after the parse: every value has the type its definition names. A getter for a name that the table does
/// not define, or with the wrong type, is a broken command and panics.
#[derive(Debug, Clone, PartialEq)]
pub struct Args {
    values: Vec<(&'static str, Option<ArgValue>)>,
}

impl Args {
    pub fn parse(defs: &'static [ArgDef], json: &Value) -> Result<Args, CommandError> {
        let empty = Map::new();
        let object = match json {
            Value::Null => &empty,
            Value::Object(object) => object,
            _ => return Err(CommandError::argument("args", "the arguments are a JSON object".to_string())),
        };
        if let Some(unknown) = object.keys().find(|key| !defs.iter().any(|def| def.name == *key)) {
            return Err(CommandError::argument(unknown, "the command has no argument of this name".to_string()));
        }
        let mut values = Vec::with_capacity(defs.len());
        for def in defs {
            let given = object.get(def.name).filter(|value| def.kind == ArgKind::Json || !value.is_null());
            let default = def.default.map(|text| serde_json::from_str(text).expect("a default is valid JSON"));
            let value = match given.or(default.as_ref()) {
                Some(value) => Some(parse_value(def, value).map_err(|reason| CommandError::argument(def.name, reason))?),
                None if def.required => return Err(CommandError::argument(def.name, "the argument is required".to_string())),
                None => None,
            };
            values.push((def.name, value));
        }
        Ok(Args { values })
    }

    fn get(&self, name: &str) -> Option<&ArgValue> {
        self.values.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no argument `{name}` in the table")).1.as_ref()
    }

    pub fn id(&self, name: &str) -> Kiid {
        match self.get(name) {
            Some(ArgValue::Id(id)) => *id,
            other => panic!("argument `{name}` is {other:?}, not an id"),
        }
    }

    pub fn ids(&self, name: &str) -> &[Kiid] {
        self.opt_ids(name).unwrap_or_else(|| panic!("argument `{name}` has no value"))
    }

    pub fn opt_ids(&self, name: &str) -> Option<&[Kiid]> {
        match self.get(name) {
            Some(ArgValue::Ids(ids)) => Some(ids),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not a list of ids"),
        }
    }

    pub fn text(&self, name: &str) -> &str {
        self.opt_text(name).unwrap_or_else(|| panic!("argument `{name}` has no value"))
    }

    pub fn opt_text(&self, name: &str) -> Option<&str> {
        match self.get(name) {
            Some(ArgValue::Text(text)) => Some(text),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not text"),
        }
    }

    pub fn int(&self, name: &str) -> i64 {
        self.opt_int(name).unwrap_or_else(|| panic!("argument `{name}` has no value"))
    }

    pub fn opt_int(&self, name: &str) -> Option<i64> {
        match self.get(name) {
            Some(ArgValue::Integer(value)) => Some(*value),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not an integer"),
        }
    }

    pub fn json(&self, name: &str) -> &Value {
        self.opt_json(name).unwrap_or_else(|| panic!("argument `{name}` has no value"))
    }

    pub fn opt_json(&self, name: &str) -> Option<&Value> {
        match self.get(name) {
            Some(ArgValue::Json(value)) => Some(value),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not a JSON value"),
        }
    }

    pub fn opt_box(&self, name: &str) -> Option<[i64; 4]> {
        match self.get(name) {
            Some(ArgValue::Box(value)) => Some(*value),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not a box"),
        }
    }

    pub fn bool(&self, name: &str) -> bool {
        self.opt_bool(name).unwrap_or_else(|| panic!("argument `{name}` has no value"))
    }

    pub fn opt_bool(&self, name: &str) -> Option<bool> {
        match self.get(name) {
            Some(ArgValue::Bool(value)) => Some(*value),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not a boolean"),
        }
    }

    pub fn point(&self, name: &str) -> [i64; 2] {
        self.opt_point(name).unwrap_or_else(|| panic!("argument `{name}` has no value"))
    }

    pub fn opt_point(&self, name: &str) -> Option<[i64; 2]> {
        match self.get(name) {
            Some(ArgValue::Point(value)) => Some(*value),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not a point"),
        }
    }

    pub fn points(&self, name: &str) -> &[[i64; 2]] {
        match self.get(name) {
            Some(ArgValue::Points(value)) => value,
            other => panic!("argument `{name}` is {other:?}, not a list of points"),
        }
    }

    pub fn number(&self, name: &str) -> f64 {
        match self.get(name) {
            Some(ArgValue::Number(value)) => *value,
            other => panic!("argument `{name}` is {other:?}, not a number"),
        }
    }

    pub fn opt_id(&self, name: &str) -> Option<Kiid> {
        match self.get(name) {
            Some(ArgValue::Id(id)) => Some(*id),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not an id"),
        }
    }
}

fn parse_point(value: &Value) -> Result<[i64; 2], String> {
    let list = value.as_array().filter(|list| list.len() == 2).ok_or_else(|| format!("expected [x, y], found {value}"))?;
    Ok([parse_integer(&list[0])?, parse_integer(&list[1])?])
}

fn parse_id(value: &Value) -> Result<Kiid, String> {
    let text = value.as_str().ok_or_else(|| format!("expected an id string, found {value}"))?;
    Kiid::parse(text).ok_or_else(|| format!("{text:?} is not a UUID"))
}

fn parse_integer(value: &Value) -> Result<i64, String> {
    value.as_i64().ok_or_else(|| format!("expected an integer, found {value}"))
}

fn parse_value(def: &ArgDef, value: &Value) -> Result<ArgValue, String> {
    match def.kind {
        ArgKind::Id => parse_id(value).map(ArgValue::Id),
        ArgKind::Ids => {
            let list = value.as_array().ok_or_else(|| format!("expected an array of id strings, found {value}"))?;
            if list.is_empty() {
                return Err("the list holds no id".to_string());
            }
            list.iter().map(parse_id).collect::<Result<_, _>>().map(ArgValue::Ids)
        }
        ArgKind::Text => {
            let text = value.as_str().ok_or_else(|| format!("expected a string, found {value}"))?;
            if !def.values.is_empty() && !def.values.contains(&text) {
                return Err(format!("{text:?} is not one of {}", def.values.join(", ")));
            }
            Ok(ArgValue::Text(text.to_string()))
        }
        ArgKind::Integer => parse_integer(value).map(ArgValue::Integer),
        ArgKind::Json => Ok(ArgValue::Json(value.clone())),
        ArgKind::Box => {
            let list = value.as_array().filter(|list| list.len() == 4).ok_or_else(|| format!("expected [x1, y1, x2, y2], found {value}"))?;
            let numbers: Vec<i64> = list.iter().map(parse_integer).collect::<Result<_, _>>()?;
            Ok(ArgValue::Box([numbers[0], numbers[1], numbers[2], numbers[3]]))
        }
        ArgKind::Bool => value.as_bool().map(ArgValue::Bool).ok_or_else(|| format!("expected true or false, found {value}")),
        ArgKind::Point => parse_point(value).map(ArgValue::Point),
        ArgKind::Points => {
            let list = value.as_array().ok_or_else(|| format!("expected a list of [x, y], found {value}"))?;
            list.iter().map(parse_point).collect::<Result<_, _>>().map(ArgValue::Points)
        }
        ArgKind::Number => {
            value.as_f64().filter(|number| number.is_finite()).map(ArgValue::Number).ok_or_else(|| format!("expected a number, found {value}"))
        }
    }
}

/// The JSON Schema of an argument list, as MCP tools and the palette read it.
pub fn schema(defs: &[ArgDef]) -> Value {
    let mut properties = Map::new();
    for def in defs {
        let mut property = match def.kind {
            ArgKind::Id => json!({ "type": "string", "format": "uuid" }),
            ArgKind::Ids => json!({ "type": "array", "items": { "type": "string", "format": "uuid" }, "minItems": 1 }),
            ArgKind::Text => json!({ "type": "string" }),
            ArgKind::Integer => json!({ "type": "integer" }),
            ArgKind::Json => json!({}),
            ArgKind::Box => json!({ "type": "array", "items": { "type": "integer" }, "minItems": 4, "maxItems": 4 }),
            ArgKind::Bool => json!({ "type": "boolean" }),
            ArgKind::Point => json!({ "type": "array", "items": { "type": "integer" }, "minItems": 2, "maxItems": 2 }),
            ArgKind::Points => json!({
                "type": "array",
                "items": { "type": "array", "items": { "type": "integer" }, "minItems": 2, "maxItems": 2 }
            }),
            ArgKind::Number => json!({ "type": "number" }),
        };
        property["description"] = json!(def.description);
        if let Some(default) = def.default {
            property["default"] = serde_json::from_str(default).expect("a default is valid JSON");
        }
        if !def.values.is_empty() {
            property["enum"] = json!(def.values);
        }
        properties.insert(def.name.to_string(), property);
    }
    let required: Vec<&str> = defs.iter().filter(|def| def.required).map(|def| def.name).collect();
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}
