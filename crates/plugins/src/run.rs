use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::{Duration, Instant};

use kelvin_engine::core::{Author, Diff, Engine, Parked};
use serde_json::{Value, json};

use crate::clock::{Clock, Limits};
use crate::error::Failure;
use crate::guest::{Event, Guest};
use crate::host::Host;
use crate::logs::{LogSink, Logs};
use crate::policy::Permissions;
use crate::sandbox;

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
    let mut host = Host::new(engine, script.permissions, script.selection);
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
                    host.call(&op, args)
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
