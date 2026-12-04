use std::sync::Arc;

use kelvin_engine::core::{Author, Engine};
use serde_json::{Map, Value, json};

use crate::clock::{Clock, Limits};
use crate::error::Failure;
use crate::guest::Guest;
use crate::heap::Heap;
use crate::host::HostState;
use crate::logs::LogSink;
use crate::manifest::{Manifest, Param, ParamKind, Runtime};
use crate::policy::Permissions;
use crate::python::{self, Python};
use crate::reads::{self, PartKind};
use crate::registry::Plugin;
use crate::run::{Mode, Outcome, Script, Session};
use crate::trust;

pub const SELECTION: &str = "@selection";

fn names(engine: &Engine, query: &str, list: &str, keys: &[&str]) -> Option<Vec<String>> {
    engine.design().board.as_ref()?;
    let listed = engine.query(query, &json!({})).ok()?;
    let rows = listed[list].as_array()?;
    Some(rows.iter().flat_map(|row| keys.iter().filter_map(|key| row[*key].as_str())).filter(|name| !name.is_empty()).map(str::to_string).collect())
}

fn known(engine: &Engine, param: &Param, name: &str) -> Result<(), Failure> {
    let (query, list, keys, what): (_, _, &[&str], _) = match param.kind {
        ParamKind::Net => ("nets", "nets", &["name"], "net"),
        ParamKind::Layer => ("layers", "layers", &["name", "user_name"], "layer"),
        _ => return Ok(()),
    };
    let Some(names) = names(engine, query, list, keys) else { return Ok(()) };
    if names.iter().any(|known| known == name) {
        return Ok(());
    }
    let wanted = name.to_lowercase();
    let mut near: Vec<&str> = names.iter().filter(|known| known.to_lowercase().contains(&wanted)).map(String::as_str).take(8).collect();
    if near.is_empty() {
        near = names.iter().map(String::as_str).take(8).collect();
    }
    Err(Failure::new("bad parameter", param.name.clone(), format!("the board has no {what} {name:?}"), format!("such as {}", near.join(", "))))
}

fn references(engine: &Engine, param: &Param, value: &Value, selection: &[String]) -> Result<Value, Failure> {
    let selected = value.as_str() == Some(SELECTION);
    let patterns = if selected { selection.to_vec() } else { reads::wanted(value)? };
    let kind = if engine.design().board.is_some() { PartKind::Footprint } else { PartKind::Symbol };
    let found = if patterns.is_empty() { Vec::new() } else { reads::parts(engine, kind, Some(&patterns))? };
    if found.is_empty() {
        let (cause, hint) = match selected {
            true => ("no part is selected".to_string(), format!("select parts, or set {} to references such as R1,C*", param.name)),
            false => (format!("{value} names no part"), "references such as R1, a list R1,C3, or globs R*".to_string()),
        };
        return Err(Failure::new("bad parameter", param.name.clone(), cause, hint));
    }
    Ok(Value::Array(found.iter().map(|part| part["reference"].clone()).collect()))
}

pub fn params(engine: &Engine, manifest: &Manifest, given: &Map<String, Value>, selection: &[String]) -> Result<Value, Failure> {
    if let Some(unknown) = given.keys().find(|name| !manifest.params.iter().any(|param| &param.name == *name)) {
        let known: Vec<&str> = manifest.params.iter().map(|param| param.name.as_str()).collect();
        let hint = match known.is_empty() {
            true => "the plugin takes no parameters".to_string(),
            false => format!("its parameters are {}", known.join(", ")),
        };
        return Err(Failure::new("unknown parameter", unknown.clone(), format!("{} has no parameter of this name", manifest.id), hint));
    }
    let mut out = Map::new();
    for param in &manifest.params {
        let selection_default = (param.kind == ParamKind::Ref).then(|| json!(SELECTION));
        let value = given.get(&param.name).filter(|value| !value.is_null()).or(param.default.as_ref()).or(selection_default.as_ref());
        let Some(value) = value else {
            return Err(Failure::new("missing parameter", param.name.clone(), format!("it is a {} without a default", param.kind.name()), ""));
        };
        let mut value = param.coerce(value)?;
        if let Some(name) = value.as_str() {
            known(engine, param, name)?;
        }
        if param.kind == ParamKind::Ref {
            value = references(engine, param, &value, selection)?;
        }
        out.insert(param.name.clone(), value);
    }
    Ok(Value::Object(out))
}

#[derive(Default)]
pub struct Runner {
    pub python: Python,
}

pub struct Invocation<'a> {
    pub params: &'a Map<String, Value>,
    pub selection: &'a [String],
    pub callable: Vec<Plugin>,
    pub mode: Mode,
    pub limits: Option<Limits>,
}

impl Runner {
    pub fn run(&mut self, engine: &mut Engine, plugin: &Plugin, invocation: Invocation<'_>) -> Result<Outcome, Failure> {
        Ok(self.start(engine, plugin, invocation)?.drive(engine))
    }

    pub fn start(&mut self, engine: &mut Engine, plugin: &Plugin, invocation: Invocation<'_>) -> Result<Session, Failure> {
        trust::check(plugin)?;
        let manifest = &plugin.manifest;
        let params = params(engine, manifest, invocation.params, invocation.selection)?;
        let default_limits = match manifest.runtime {
            Runtime::Js => Limits::default(),
            Runtime::Python => python::limits(),
        };
        let script = Script {
            source: plugin.source.clone(),
            file: manifest.entry.clone(),
            params,
            label: manifest.name.clone(),
            author: Author::Agent { name: manifest.name.clone() },
            permissions: Permissions::of(&manifest.permissions),
            selection: invocation.selection.to_vec(),
            limits: invocation.limits.unwrap_or(default_limits),
            callable: invocation.callable,
        };
        match manifest.runtime {
            Runtime::Js => Session::start(engine, script, invocation.mode),
            Runtime::Python => {
                let logs = LogSink::new(script.limits.log_bytes);
                let state = HostState::new(engine, &script, logs.clone())?;
                let clock = Arc::new(Clock::start(script.limits));
                let heap = Heap::new(script.limits.memory);
                let guest = self.python.guest(plugin, &script.params, logs).map(|guest| Box::new(guest) as Box<dyn Guest>);
                Ok(Session::over(state, script, invocation.mode, clock, heap, guest))
            }
        }
    }
}
