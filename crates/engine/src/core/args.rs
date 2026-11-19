use serde_json::{Map, Value, json};

use crate::kiid::Kiid;

use super::CommandError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    Id,
    Ids,
    Text,
    Texts,
    Integer,
    Box,
    Json,
    Bool,
    /// `[x, y]` in nanometres.
    Point,
    /// A list of at least two points.
    Points,
    /// A point, or a pin named `REF:PIN` (a reference or a symbol uuid, then a pin number or name).
    Anchor,
    /// A list of anchors.
    Anchors,
    /// An angle in degrees: 0, 90, 180 or 270.
    Angle,
    /// A list of objects `{ "reference", "field", "value" }`, each a string.
    FieldEdits,
    /// A decimal number, such as an angle in degrees.
    Number,
}

/// One edit of the symbol fields table: the value of one field of the symbols with one reference.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldEdit {
    pub reference: String,
    pub field: String,
    pub value: String,
}

/// Where a command puts or connects something: a point, or a pin of a symbol.
#[derive(Debug, Clone, PartialEq)]
pub enum Anchor {
    Point([i64; 2]),
    Pin { symbol: String, pin: String },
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
    Texts(Vec<String>),
    Integer(i64),
    Box([i64; 4]),
    Json(Value),
    Bool(bool),
    Point([i64; 2]),
    Points(Vec<[i64; 2]>),
    Anchor(Anchor),
    Anchors(Vec<Anchor>),
    FieldEdits(Vec<FieldEdit>),
    Number(f64),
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
        match self.get(name) {
            Some(ArgValue::Ids(ids)) => ids,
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

    /// The strings of a list argument; empty when the argument is absent.
    pub fn texts(&self, name: &str) -> &[String] {
        match self.get(name) {
            Some(ArgValue::Texts(texts)) => texts,
            None => &[],
            other => panic!("argument `{name}` is {other:?}, not a list of text"),
        }
    }

    pub fn int(&self, name: &str) -> i64 {
        match self.get(name) {
            Some(ArgValue::Integer(value)) => *value,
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

    pub fn number(&self, name: &str) -> f64 {
        match self.get(name) {
            Some(ArgValue::Number(value)) => *value,
            other => panic!("argument `{name}` is {other:?}, not a number"),
        }
    }

    pub fn opt_number(&self, name: &str) -> Option<f64> {
        match self.get(name) {
            Some(ArgValue::Number(value)) => Some(*value),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not a number"),
        }
    }

    pub fn opt_box(&self, name: &str) -> Option<[i64; 4]> {
        match self.get(name) {
            Some(ArgValue::Box(value)) => Some(*value),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not a box"),
        }
    }

    pub fn opt_int(&self, name: &str) -> Option<i64> {
        match self.get(name) {
            Some(ArgValue::Integer(value)) => Some(*value),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not an integer"),
        }
    }

    pub fn opt_id(&self, name: &str) -> Option<Kiid> {
        match self.get(name) {
            Some(ArgValue::Id(id)) => Some(*id),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not an id"),
        }
    }

    pub fn opt_ids(&self, name: &str) -> Option<&[Kiid]> {
        match self.get(name) {
            Some(ArgValue::Ids(ids)) => Some(ids),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not a list of ids"),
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
            Some(ArgValue::Points(points)) => points,
            other => panic!("argument `{name}` is {other:?}, not a list of points"),
        }
    }

    pub fn anchor(&self, name: &str) -> &Anchor {
        self.opt_anchor(name).unwrap_or_else(|| panic!("argument `{name}` has no value"))
    }

    pub fn opt_anchor(&self, name: &str) -> Option<&Anchor> {
        match self.get(name) {
            Some(ArgValue::Anchor(anchor)) => Some(anchor),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not an anchor"),
        }
    }

    pub fn anchors(&self, name: &str) -> &[Anchor] {
        match self.get(name) {
            Some(ArgValue::Anchors(anchors)) => anchors,
            other => panic!("argument `{name}` is {other:?}, not a list of anchors"),
        }
    }

    pub fn field_edits(&self, name: &str) -> &[FieldEdit] {
        match self.get(name) {
            Some(ArgValue::FieldEdits(edits)) => edits,
            other => panic!("argument `{name}` is {other:?}, not a list of field edits"),
        }
    }
}

fn parse_field_edit(value: &Value) -> Result<FieldEdit, String> {
    let object = value.as_object().ok_or_else(|| format!("expected an object with reference, field, and value, found {value}"))?;
    if let Some(unknown) = object.keys().find(|key| !matches!(key.as_str(), "reference" | "field" | "value")) {
        return Err(format!("a field edit has no member {unknown:?}"));
    }
    let text = |key: &str| object.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("a field edit needs the string {key:?}"));
    Ok(FieldEdit { reference: text("reference")?, field: text("field")?, value: text("value")? })
}

fn parse_point(value: &Value) -> Result<[i64; 2], String> {
    let list = value.as_array().filter(|list| list.len() == 2).ok_or_else(|| format!("expected [x, y], found {value}"))?;
    Ok([parse_integer(&list[0])?, parse_integer(&list[1])?])
}

fn parse_anchor(value: &Value) -> Result<Anchor, String> {
    if let Some(text) = value.as_str() {
        let (symbol, pin) = text.rsplit_once(':').filter(|(s, p)| !s.is_empty() && !p.is_empty()).ok_or_else(|| {
            format!("{text:?} is not REF:PIN, such as \"U1:3\"")
        })?;
        return Ok(Anchor::Pin { symbol: symbol.to_string(), pin: pin.to_string() });
    }
    parse_point(value).map(Anchor::Point).map_err(|_| format!("expected [x, y] or \"REF:PIN\", found {value}"))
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
        ArgKind::Texts => {
            let list = value.as_array().ok_or_else(|| format!("expected an array of strings, found {value}"))?;
            let text = |value: &Value| value.as_str().map(str::to_string).ok_or_else(|| format!("expected a string, found {value}"));
            list.iter().map(text).collect::<Result<_, _>>().map(ArgValue::Texts)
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
            let list = value.as_array().filter(|list| list.len() >= 2).ok_or_else(|| format!("expected at least two [x, y] points, found {value}"))?;
            list.iter().map(parse_point).collect::<Result<_, _>>().map(ArgValue::Points)
        }
        ArgKind::Anchor => parse_anchor(value).map(ArgValue::Anchor),
        ArgKind::Anchors => {
            let list = value.as_array().filter(|list| !list.is_empty()).ok_or_else(|| format!("expected a list of anchors, found {value}"))?;
            list.iter().map(parse_anchor).collect::<Result<_, _>>().map(ArgValue::Anchors)
        }
        ArgKind::Angle => match parse_integer(value)? {
            angle @ (0 | 90 | 180 | 270) => Ok(ArgValue::Integer(angle)),
            other => Err(format!("{other} is not one of 0, 90, 180, 270")),
        },
        ArgKind::FieldEdits => {
            let list = value.as_array().filter(|list| !list.is_empty()).ok_or_else(|| format!("expected a list of field edits, found {value}"))?;
            list.iter().map(parse_field_edit).collect::<Result<_, _>>().map(ArgValue::FieldEdits)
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
            ArgKind::Texts => json!({ "type": "array", "items": { "type": "string" } }),
            ArgKind::Integer => json!({ "type": "integer" }),
            ArgKind::Json => json!({}),
            ArgKind::Box => json!({ "type": "array", "items": { "type": "integer" }, "minItems": 4, "maxItems": 4 }),
            ArgKind::Bool => json!({ "type": "boolean" }),
            ArgKind::Point => point_schema(),
            ArgKind::Points => json!({ "type": "array", "items": point_schema(), "minItems": 2 }),
            ArgKind::Anchor => anchor_schema(),
            ArgKind::Anchors => json!({ "type": "array", "items": anchor_schema(), "minItems": 1 }),
            ArgKind::Angle => json!({ "type": "integer", "enum": [0, 90, 180, 270] }),
            ArgKind::FieldEdits => json!({
                "type": "array",
                "minItems": 1,
                "items": {
                    "type": "object",
                    "properties": { "reference": { "type": "string" }, "field": { "type": "string" }, "value": { "type": "string" } },
                    "required": ["reference", "field", "value"],
                    "additionalProperties": false
                }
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

fn point_schema() -> Value {
    json!({ "type": "array", "items": { "type": "integer" }, "minItems": 2, "maxItems": 2 })
}

fn anchor_schema() -> Value {
    json!({ "oneOf": [point_schema(), { "type": "string", "pattern": "^.+:.+$" }] })
}

impl Args {
    /// The strings of a list argument, or `None` when the argument is absent.
    pub fn opt_texts(&self, name: &str) -> Option<&[String]> {
        match self.get(name) {
            Some(ArgValue::Texts(texts)) => Some(texts),
            None => None,
            other => panic!("argument `{name}` is {other:?}, not a list of text"),
        }
    }
}
