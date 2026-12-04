use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::{Duration, Instant};

use kelvin_engine::core::{Author, Diff, Engine, Parked};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::clock::{Clock, Limits};
use crate::error::Failure;
use crate::guest::{Event, Guest};
use crate::host::Host;
use crate::invoke;
use crate::logs::{LogSink, Logs};
use crate::manifest::Runtime;
use crate::policy::Permissions;
use crate::registry::Plugin;
use crate::sandbox;
use crate::trust;

const GRACE: Duration = Duration::from_millis(500);

pub struct Script {
    pub source: String,
    pub file: String,
    pub params: Value,
    pub label: String,
    pub author: Author,
    pub permissions: Permissions,
    pub selection: Vec<String>,
    pub limits: Limits,
    pub callable: Vec<Plugin>,
}

impl Script {
    pub fn agent(source: impl Into<String>) -> Script {
        Script {
            source: source.into(),
            file: "script.js".to_string(),
            params: json!({}),
            label: "Agent script".to_string(),
            author: Author::Agent { name: "Agent".to_string() },
            permissions: Permissions::all(),
            selection: Vec::new(),
            limits: Limits::default(),
            callable: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Apply,
    Preview,
    Park,
}

pub struct Outcome {
    pub result: Result<Option<Value>, Failure>,
    pub logs: Logs,
    pub diff: Diff,
    pub revision: u64,
    pub parked: Option<Parked>,
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Timing {
    pub script: Duration,
    pub engine: Duration,
    pub total: Duration,
}

pub fn run(engine: &mut Engine, script: Script, mode: Mode) -> Outcome {
    let clock = Arc::new(Clock::start(script.limits));
    let logs = LogSink::new(script.limits.log_bytes);
    let request = sandbox::JsRequest { source: script.source.clone(), file: script.file.clone(), params: script.params.clone() };
    let guest = sandbox::spawn(request, clock.clone(), logs.clone());
    finish(engine, script, mode, &clock, &logs, guest)
}

pub(crate) fn finish(engine: &mut Engine, script: Script, mode: Mode, clock: &Clock, logs: &LogSink, guest: Result<impl Guest, Failure>) -> Outcome {
    let mut host = Host::new(engine, script.permissions, script.selection, script.callable, logs.clone());
    let result = guest.and_then(|mut guest| drive(&mut host, &mut guest, clock, &script.file));
    let result = result.and_then(|text| match text.as_str() {
        "" => Ok(None),
        text => serde_json::from_str(text).map(Some).map_err(|error| Failure::new("unreadable result", &script.file, error.to_string(), "return plain data")),
    });
    let Host { engine, draft, .. } = host;
    let mut diff = Diff::default();
    let mut parked = None;
    if result.is_ok() {
        diff = engine.draft_diff(&draft);
    }
    match mode {
        Mode::Apply if !diff.is_empty() => {
            engine.commit_draft(draft, &script.label, script.author);
        }
        Mode::Park if !diff.is_empty() => parked = Some(engine.park_draft(draft)),
        Mode::Apply | Mode::Park | Mode::Preview => engine.abort_draft(draft),
    }
    let timing = Timing { script: clock.script(), engine: clock.host(), total: clock.total() };
    Outcome { result, logs: logs.take(), diff, revision: engine.revision(), parked, timing }
}

fn drive(host: &mut Host<'_>, guest: &mut impl Guest, clock: &Clock, file: &str) -> Result<String, Failure> {
    loop {
        match guest.wait(clock.remaining() + GRACE) {
            Event::Call { op, args } => {
                if clock.over().is_some() {
                    guest.abandon();
                    return Err(sandbox::timed_out(clock, file));
                }
                let started = Instant::now();
                let reply = catch_unwind(AssertUnwindSafe(|| {
                    let args = serde_json::from_str(&args).map_err(|error| Failure::new("bad arguments", format!("kelvin.{op}"), error.to_string(), ""))?;
                    match op.as_str() {
                        "plugin" => nested(host, args, clock),
                        _ => host.call(&op, args),
                    }
                }));
                clock.add_host(started.elapsed());
                let reply = match reply {
                    Ok(Ok(value)) => json!({ "ok": value }),
                    Ok(Err(failure)) => json!({ "err": failure }),
                    Err(panic) => {
                        guest.abandon();
                        let cause = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()));
                        return Err(Failure::new(
                            "engine fault",
                            format!("kelvin.{op}"),
                            cause.unwrap_or_else(|| "the engine panicked".to_string()),
                            "the changes of this run were taken back; avoid this call and report it as a Kelvin bug",
                        ));
                    }
                };
                guest.reply(reply.to_string());
            }
            Event::Done(result) => return result,
            Event::Quiet => {
                if clock.over().is_some() {
                    guest.abandon();
                    return Err(sandbox::timed_out(clock, file));
                }
            }
            Event::Lost(cause) => return Err(Failure::new("the script stopped", file, cause, "")),
        }
    }
}

const NESTING: u32 = 3;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nested {
    id: String,
    #[serde(default)]
    params: Option<Map<String, Value>>,
}

fn nested(host: &mut Host<'_>, args: Value, clock: &Clock) -> Result<Value, Failure> {
    let call: Nested = serde_json::from_value(args).map_err(|error| Failure::new("bad arguments", "kelvin.plugin", error.to_string(), "kelvin.plugin(id, {name: value})"))?;
    let Some(plugin) = host.callable.iter().find(|plugin| plugin.manifest.id == call.id).cloned() else {
        let known: Vec<&str> = host.callable.iter().map(|plugin| plugin.manifest.id.as_str()).collect();
        return Err(Failure::new("no plugin has this id", call.id, "scripts call plugins that mount mcp", format!("callable: {}", known.join(", "))));
    };
    if plugin.manifest.runtime != Runtime::Js {
        return Err(Failure::new("a Python plugin cannot run inside a script", call.id, "only JavaScript plugins nest", "run it with the plugin tool"));
    }
    if host.depth == NESTING {
        return Err(Failure::new("plugins nest too deep", call.id, format!("the limit is {NESTING}"), ""));
    }
    trust::check(&plugin)?;
    let params = invoke::params(host.engine, &plugin.manifest, &call.params.unwrap_or_default(), &host.selection)?;
    let limits = Limits { cpu: clock.limits.cpu.saturating_sub(clock.script()), wall: clock.limits.wall.saturating_sub(clock.total()), ..clock.limits };
    let inner = Arc::new(Clock::start(limits));
    let request = sandbox::JsRequest { source: plugin.source.clone(), file: format!("{}/{}", plugin.manifest.id, plugin.manifest.entry), params };
    let file = request.file.clone();
    let mut guest = sandbox::spawn(request, inner.clone(), host.logs.clone())?;
    let narrowed = Permissions::of(&plugin.manifest.permissions).within(&host.permissions);
    let outer = std::mem::replace(&mut host.permissions, narrowed);
    let outer_marks = std::mem::take(&mut host.marks);
    let mark = host.draft.mark();
    host.depth += 1;
    let result = drive(host, &mut guest, &inner, &file);
    host.depth -= 1;
    host.permissions = outer;
    host.marks = outer_marks;
    match result {
        Ok(text) if text.is_empty() => Ok(Value::Null),
        Ok(text) => serde_json::from_str(&text).map_err(|error| Failure::new("unreadable result", file, error.to_string(), "return plain data")),
        Err(failure) => {
            host.engine.rewind_draft(&mut host.draft, mark);
            Err(failure)
        }
    }
}
