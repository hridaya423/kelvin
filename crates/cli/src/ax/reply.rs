use kelvin_engine::ax::{AxError, Fault, Hint, toon};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Toon,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Mcp,
    Shell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Out {
    pub format: Format,
    pub syntax: Syntax,
}

#[derive(Serialize)]
struct Next {
    next: Vec<NextRow>,
}

#[derive(Serialize)]
struct NextRow {
    call: String,
    why: &'static str,
}

#[derive(Serialize)]
struct WithNext<'a, T: ?Sized> {
    #[serde(flatten)]
    body: &'a T,
    next: Vec<JsonHint<'a>>,
}

#[derive(Serialize)]
struct JsonHint<'a> {
    tool: &'static str,
    args: serde_json::Map<String, Value>,
    why: &'a str,
}

impl Out {
    pub fn text<T: Serialize + ?Sized>(&self, body: &T, next: &[Hint]) -> String {
        match self.format {
            Format::Toon => {
                let mut text = toon::to_string(body);
                if !next.is_empty() {
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    let next = next.iter().map(|hint| NextRow { call: self.call(hint), why: hint.why }).collect();
                    text.push_str(&toon::to_string(&Next { next }));
                }
                text
            }
            Format::Json if next.is_empty() => serde_json::to_string(body).expect("replies serialize"),
            Format::Json => {
                let next = next
                    .iter()
                    .map(|hint| match (self.syntax, script_of(hint)) {
                        (Syntax::Mcp, Some(code)) => JsonHint { tool: "execute", args: [("code".to_owned(), Value::String(code))].into_iter().collect(), why: hint.why },
                        _ => JsonHint { tool: hint.tool, args: hint.args.iter().map(|(name, value)| ((*name).to_owned(), value.clone())).collect(), why: hint.why },
                    })
                    .collect();
                serde_json::to_string(&WithNext { body, next }).expect("replies with hints are maps")
            }
        }
    }

    pub fn error(&self, error: &AxError) -> String {
        self.text(error, &error.next)
    }

    pub fn call(&self, hint: &Hint) -> String {
        let script = if self.syntax == Syntax::Mcp { script_of(hint) } else { None };
        if let Some(code) = script {
            return format!("execute {{code: {}}}", flow(&Value::String(code)));
        }
        match self.syntax {
            Syntax::Mcp if hint.args.is_empty() => hint.tool.to_owned(),
            Syntax::Mcp => {
                let args: Vec<String> = hint.args.iter().map(|(name, value)| format!("{name}: {}", flow(value))).collect();
                format!("{} {{{}}}", hint.tool, args.join(", "))
            }
            Syntax::Shell => shell_call(hint),
        }
    }
}

fn script_of(hint: &Hint) -> Option<String> {
    let arg = |name: &str| hint.args.iter().find(|(key, _)| *key == name).map(|(_, value)| value);
    match hint.tool {
        "find" => Some(format!("return kelvin.find({})", js(&Value::Object(hint.args.iter().map(|(name, value)| ((*name).to_owned(), value.clone())).collect())))),
        "query" => Some(format!("return kelvin.query({}, {})", js(arg("name")?), arg("args").map_or_else(|| "{}".to_owned(), js))),
        _ => None,
    }
}

fn js_string(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn js(value: &Value) -> String {
    match value {
        Value::String(text) => js_string(text),
        Value::Array(items) => format!("[{}]", items.iter().map(js).collect::<Vec<_>>().join(", ")),
        Value::Object(map) => {
            let key = |key: &str| if !key.is_empty() && !key.starts_with(|c: char| c.is_ascii_digit()) && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { key.to_owned() } else { js_string(key) };
            format!("{{{}}}", map.iter().map(|(name, value)| format!("{}: {}", key(name), js(value))).collect::<Vec<_>>().join(", "))
        }
        other => other.to_string(),
    }
}

fn flow(value: &Value) -> String {
    match value {
        Value::String(text) if bare(text) => text.clone(),
        Value::Array(items) => format!("[{}]", items.iter().map(flow).collect::<Vec<_>>().join(", ")),
        Value::Object(map) => format!("{{{}}}", map.iter().map(|(key, value)| format!("{key}: {}", flow(value))).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

fn bare(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|c| c.is_alphanumeric() || "_.+-/*?<>|~#$".contains(c))
        && text.parse::<f64>().is_err()
        && !matches!(text, "true" | "false" | "null")
}

fn shell_call(hint: &Hint) -> String {
    let mut words = vec!["kelvin ax".to_owned()];
    match (hint.tool, hint.args.as_slice()) {
        ("summary", [("of", value)]) => words.extend(["inspect".to_owned(), shell_word(value)]),
        ("check", [("review", Value::Bool(true)), rest @ ..]) => {
            words.push("review".to_owned());
            for (name, value) in rest {
                words.extend([format!("--{}", name.replace('_', "-")), shell_word(value)]);
            }
        }
        (tool, args) => {
            words.push(tool.to_owned());
            for (name, value) in args {
                let flag = format!("--{}", name.replace('_', "-"));
                match value {
                    Value::Array(items) if *name == "versions" => words.extend(items.iter().map(shell_word)),
                    Value::Bool(true) => words.push(flag),
                    value => words.extend([flag, shell_word(value)]),
                }
            }
        }
    }
    words.join(" ")
}

fn shell_word(value: &Value) -> String {
    let text = match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(|item| item.as_str().map_or_else(|| item.to_string(), str::to_owned)).collect::<Vec<_>>().join(","),
        other => other.to_string(),
    };
    if !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || "_.+-/,:=@%".contains(c)) {
        text
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

pub fn format_of(args: &mut Value) -> Result<Format, AxError> {
    match args.as_object_mut().and_then(|map| map.remove("format")) {
        None => Ok(Format::Toon),
        Some(value) => serde_json::from_value(value).map_err(|_| AxError::argument("format", "expected \"toon\" or \"json\"", "leave it out for TOON")),
    }
}

pub fn parse<T: DeserializeOwned>(tool: &str, args: Value) -> Result<T, AxError> {
    let args = if args.is_null() { Value::Object(serde_json::Map::new()) } else { args };
    serde_json::from_value(args).map_err(|error| AxError::new(Fault::BadArgument, Some(tool), error.to_string(), "fix that argument and call again"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[derive(Serialize)]
    struct Body {
        net: &'static str,
        pads: u32,
    }

    fn hints() -> Vec<Hint> {
        vec![
            Hint::new("find", "its tracks").arg("kind", "track").arg("net", "/USB Debug, PD/D_P"),
            Hint::new("check", "DRC around it").arg("parts", json!(["U1", "R2"])),
            Hint::new("summary", "one part").arg("of", "U1"),
            Hint::new("check", "ERC").arg("erc", true),
        ]
    }

    #[test]
    fn hints_read_as_calls_of_the_surface_that_asked() {
        let mcp = Out { format: Format::Toon, syntax: Syntax::Mcp };
        let text = mcp.text(&Body { net: "GND", pads: 4 }, &hints());
        assert_eq!(
            text,
            "net: GND\npads: 4\nnext[4]{call,why}:\n  \"execute {code: \\\"return kelvin.find({kind: 'track', net: '/USB Debug, PD/D_P'})\\\"}\",its tracks\n  \"check {parts: [U1, R2]}\",DRC around it\n  \"summary {of: U1}\",one part\n  \"check {erc: true}\",ERC"
        );
        let shell = Out { format: Format::Toon, syntax: Syntax::Shell };
        let calls: Vec<String> = hints().iter().map(|hint| shell.call(hint)).collect();
        assert_eq!(calls, ["kelvin ax find --kind track --net '/USB Debug, PD/D_P'", "kelvin ax check --parts U1,R2", "kelvin ax inspect U1", "kelvin ax check --erc"]);
        let json = Out { format: Format::Json, syntax: Syntax::Mcp };
        assert_eq!(
            json.text(&Body { net: "GND", pads: 4 }, &hints()[1..2]),
            r#"{"net":"GND","pads":4,"next":[{"tool":"check","args":{"parts":["U1","R2"]},"why":"DRC around it"}]}"#
        );
    }

    #[test]
    fn the_format_argument_is_taken_out_before_parsing() {
        let mut args = json!({ "of": "U1", "format": "json" });
        assert_eq!(format_of(&mut args), Ok(Format::Json));
        assert_eq!(args, json!({ "of": "U1" }));
        assert_eq!(format_of(&mut json!({ "format": "xml" })).unwrap_err().error, Fault::BadArgument);
    }
}
