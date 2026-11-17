// The command table as an MCP tool: the JSON Schema of a command's arguments, and the job that a JSON object of
// arguments builds. A JSON object becomes the command line that carries the same arguments, so that one parser and
// one set of checks serve both.

use serde_json::{Map, Number, Value, json};

use crate::cli::argparse::{Action, Arg, Command, Kind};
use crate::cli::common::{ERR_ARGS, Failure};
use crate::cli::{PROGRAM_NAME, job_from_argv, tree};
use kelvin_engine::jobs::Job;

/// The JSON name of an argument: the long name without the dashes, in snake case.
pub fn property_name(arg: &Arg) -> String {
    arg.key().trim_start_matches('-').replace('-', "_")
}

fn find<'a>(root: &'a Command, path: &[&str]) -> Option<&'a Command> {
    path.iter().try_fold(root, |command, name| command.find(name))
}

fn is_listed(arg: &Arg) -> bool {
    !arg.names.contains(&"--help") && !arg.names.contains(&"--version")
}

fn property(arg: &Arg) -> Value {
    let mut schema = Map::new();
    let (kind, default) = match &arg.kind {
        Kind::Flag => ("boolean", Some(Value::Bool(false))),
        Kind::Bool(default) => ("boolean", Some(Value::Bool(*default))),
        Kind::Str(default) => ("string", Some(Value::String((*default).to_string()))),
        Kind::Int(default) => ("integer", Some(Value::from(*default))),
        Kind::Float(default) => ("number", Number::from_f64(*default).map(Value::Number)),
        Kind::List => ("array", Some(Value::Array(Vec::new()))),
        Kind::Required => ("string", None),
    };
    schema.insert("type".into(), Value::String(kind.into()));
    if matches!(arg.kind, Kind::List) {
        schema.insert("items".into(), json!({ "type": "string" }));
    }
    if !arg.help.is_empty() {
        schema.insert("description".into(), Value::String(arg.help.clone()));
    }
    if let Some(choices) = &arg.choices {
        schema.insert("enum".into(), choices.iter().cloned().map(Value::String).collect());
    }
    if let Some(default) = default {
        schema.insert("default".into(), default);
    }
    Value::Object(schema)
}

/// The JSON Schema of the arguments of one leaf command, for example `["pcb", "export", "gerbers"]`.
pub fn command_schema(path: &[&str]) -> Option<Value> {
    let root = tree();
    let command = find(&root, path).filter(|command| matches!(command.action, Action::Job(_)))?;
    let listed: Vec<&Arg> = command.arguments.iter().filter(|arg| is_listed(arg)).collect();
    let properties: Map<String, Value> = listed.iter().map(|arg| (property_name(arg), property(arg))).collect();
    let required: Vec<Value> = listed.iter().filter(|arg| arg.positional).map(|arg| Value::String(property_name(arg))).collect();
    Some(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": format!("{PROGRAM_NAME} {}", path.join(" ")),
        "description": command.description,
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    }))
}

fn mismatch(name: &str, expected: &str) -> Failure {
    Failure::new(ERR_ARGS, &format!("Argument \"{name}\" must be {expected}"))
}

/// The tokens of one JSON property: what the user would type for it.
fn tokens(arg: &Arg, name: &str, value: &Value) -> Result<Vec<String>, Failure> {
    let flag = arg.names.iter().rev().find(|n| n.starts_with("--")).map_or_else(String::new, |n| (*n).to_string());
    let one = |text: String| Ok(vec![flag.clone(), text]);
    match (&arg.kind, value) {
        (Kind::Flag, Value::Bool(set)) => Ok(if *set { vec![flag] } else { Vec::new() }),
        (Kind::Flag, _) => Err(mismatch(name, "a boolean")),
        (Kind::Bool(_), Value::Bool(value)) => one(value.to_string()),
        (Kind::Bool(_), _) => Err(mismatch(name, "a boolean")),
        (Kind::Str(_), Value::String(text)) => one(text.clone()),
        (Kind::Str(_), _) => Err(mismatch(name, "a string")),
        (Kind::Int(_), Value::Number(number)) => match number.as_i64() {
            Some(value) => one(value.to_string()),
            None => Err(mismatch(name, "an integer")),
        },
        (Kind::Int(_), _) => Err(mismatch(name, "an integer")),
        (Kind::Float(_), Value::Number(number)) => one(number.to_string()),
        (Kind::Float(_), _) => Err(mismatch(name, "a number")),
        (Kind::List, Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(|text| vec![flag.clone(), text.to_string()]).ok_or_else(|| mismatch(name, "a list of strings")))
            .collect::<Result<Vec<_>, _>>()
            .map(|pairs| pairs.concat()),
        (Kind::List, _) => Err(mismatch(name, "a list of strings")),
        (Kind::Required, Value::String(text)) => Ok(vec![text.clone()]),
        (Kind::Required, _) => Err(mismatch(name, "a string")),
    }
}

/// The command line that carries the arguments of a JSON object to the command at `path`.
pub fn argv_from_json(path: &[&str], arguments: &Value) -> Result<Vec<String>, Failure> {
    let root = tree();
    let command = find(&root, path)
        .filter(|command| matches!(command.action, Action::Job(_)))
        .ok_or_else(|| Failure::new(ERR_ARGS, &format!("Unknown command: {}", path.join(" "))))?;
    let Value::Object(object) = arguments else {
        return Err(Failure::new(ERR_ARGS, "The arguments must be a JSON object"));
    };
    let listed: Vec<&Arg> = command.arguments.iter().filter(|arg| is_listed(arg)).collect();
    if let Some(unknown) = object.keys().find(|key| !listed.iter().any(|arg| &property_name(arg) == *key)) {
        return Err(Failure::new(ERR_ARGS, &format!("Unknown argument: {unknown}")));
    }
    let mut argv = vec![PROGRAM_NAME.to_string()];
    argv.extend(path.iter().map(|word| (*word).to_string()));
    let mut positional = Vec::new();
    for arg in listed {
        let name = property_name(arg);
        let Some(value) = object.get(&name) else {
            if arg.positional {
                return Err(Failure::new(ERR_ARGS, &format!("{}: 1 argument(s) expected. 0 provided.", arg.names[0])));
            }
            continue;
        };
        let words = tokens(arg, &name, value)?;
        if arg.positional { positional.extend(words) } else { argv.extend(words) }
    }
    argv.extend(positional);
    Ok(argv)
}

/// The job of the command at `path`, built from a JSON object of arguments with the checks of the command line.
pub fn job_from_json(path: &[&str], arguments: &Value) -> Result<Job, Failure> {
    job_from_argv(&argv_from_json(path, arguments)?)
}
