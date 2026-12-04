use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Function, Promise, Runtime, context::EvalOptions, promise::PromiseState};
use serde_json::Value;

use crate::clock::{Clock, Over};
use crate::error::Failure;
use crate::guest::{Event, Guest};
use crate::heap::{Counted, Heap};
use crate::logs::LogSink;

const PRELUDE: &str = include_str!("prelude.js");
const PRELUDE_NAME: &str = "kelvin.js";
const WRAPPER_LINES: u32 = 1;

pub(crate) struct JsRequest {
    pub source: String,
    pub file: String,
    pub params: Value,
    pub heap: Arc<Heap>,
}

enum Message {
    Call { op: String, args: String, sent: Instant },
    Done(Result<String, Failure>),
}

pub(crate) struct JsGuest {
    messages: Receiver<Message>,
    replies: Option<Sender<String>>,
    clock: Arc<Clock>,
}

pub(crate) fn spawn(request: JsRequest, clock: Arc<Clock>, logs: LogSink) -> Result<JsGuest, Failure> {
    let (send, messages) = channel();
    let (replies, answers) = channel();
    let guest_clock = clock.clone();
    let stack = clock.limits.stack * 4 + (4 << 20);
    std::thread::Builder::new()
        .name("kelvin-script".into())
        .stack_size(stack)
        .spawn(move || {
            let done = evaluate(&request, &guest_clock, &logs, send.clone(), answers);
            let _ = send.send(Message::Done(done));
        })
        .map_err(|error| Failure::new("cannot start the script", "", error.to_string(), ""))?;
    Ok(JsGuest { messages, replies: Some(replies), clock })
}

impl Guest for JsGuest {
    fn wait(&mut self, timeout: Duration) -> Event {
        match self.messages.recv_timeout(timeout) {
            Ok(Message::Call { op, args, sent }) => Event::Call { op, args, sent },
            Ok(Message::Done(done)) => Event::Done(done),
            Err(RecvTimeoutError::Timeout) => Event::Quiet,
            Err(RecvTimeoutError::Disconnected) => Event::Lost("the script thread stopped without a result".to_string()),
        }
    }

    fn reply(&mut self, reply: String) {
        if let Some(replies) = &self.replies {
            let _ = replies.send(reply);
        }
    }

    fn abandon(&mut self) {
        self.clock.stop();
        self.replies = None;
    }
}

impl Drop for JsGuest {
    fn drop(&mut self) {
        self.clock.stop();
    }
}

pub(crate) fn timed_out(clock: &Clock, file: &str) -> Failure {
    let limits = clock.limits;
    match clock.over() {
        Some(Over::Total) => Failure::new(
            "time limit",
            file,
            format!("the run took longer than {} s including engine calls", limits.wall.as_secs()),
            "do less in one run, or batch calls in one kelvin.apply",
        ),
        _ => Failure::new(
            "time limit",
            file,
            format!("the script ran for more than {} s outside engine calls", limits.cpu.as_secs_f64()),
            "look for a loop that never ends; every run must finish",
        ),
    }
}

fn evaluate(request: &JsRequest, clock: &Arc<Clock>, logs: &LogSink, send: Sender<Message>, answers: Receiver<String>) -> Result<String, Failure> {
    let broken = |error: rquickjs::Error| Failure::new("cannot start the script", &request.file, error.to_string(), "");
    let runtime = Runtime::new_with_alloc(Counted(request.heap.clone())).map_err(broken)?;
    runtime.set_max_stack_size(clock.limits.stack);
    let interrupt = clock.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || interrupt.must_stop())));
    let context = Context::full(&runtime).map_err(broken)?;
    context.with(|ctx| {
        install(&ctx, request, logs.clone(), send, answers).catch(&ctx).map_err(|error| describe(&ctx, error, request, clock))?;
        let body = compile(&ctx, request).map_err(|error| describe(&ctx, error, request, clock))?;
        let run: Function = ctx.globals().get("__kelvinRun").map_err(broken)?;
        let promise: Promise = run.call((body,)).catch(&ctx).map_err(|error| describe(&ctx, error, request, clock))?;
        loop {
            match promise.state() {
                PromiseState::Resolved => {
                    return promise
                        .result::<String>()
                        .expect("a resolved promise has a result")
                        .catch(&ctx)
                        .map_err(|error| describe(&ctx, error, request, clock));
                }
                PromiseState::Rejected => {
                    let rejected = promise.result::<rquickjs::Value>().expect("a rejected promise has a reason").catch(&ctx);
                    return Err(match rejected {
                        Ok(_) => unreachable!("a rejected promise gives an error"),
                        Err(error) => describe(&ctx, error, request, clock),
                    });
                }
                PromiseState::Pending => {
                    let drained = ctx.drain_jobs();
                    if clock.must_stop() {
                        return Err(timed_out(clock, &request.file));
                    }
                    if drained.is_ok() && promise.state() == PromiseState::Pending {
                        return Err(Failure::new(
                            "the script never finished",
                            &request.file,
                            "it awaits a promise that nothing resolves",
                            "scripts have no timers, network or files; every kelvin call returns its value at once",
                        ));
                    }
                }
            }
        }
    })
}

fn install<'js>(ctx: &Ctx<'js>, request: &JsRequest, logs: LogSink, send: Sender<Message>, answers: Receiver<String>) -> rquickjs::Result<()> {
    let host = Function::new(ctx.clone(), move |op: String, args: String| -> String {
        let closed = || r#"{"err":{"error":"time limit","cause":"the run was stopped","target":"","hint":""}}"#.to_string();
        if send.send(Message::Call { op, args, sent: Instant::now() }).is_err() {
            return closed();
        }
        answers.recv().unwrap_or_else(|_| closed())
    })?;
    let log = Function::new(ctx.clone(), move |line: String| logs.push(line))?;
    let globals = ctx.globals();
    globals.set("__kelvinHost", host)?;
    globals.set("__kelvinLog", log)?;
    let mut options = EvalOptions::default();
    options.filename = Some(PRELUDE_NAME.to_string());
    ctx.eval_with_options::<(), _>(PRELUDE, options)?;
    globals.set("params", ctx.json_parse(request.params.to_string())?)?;
    Ok(())
}

fn eval_function<'js>(ctx: &Ctx<'js>, file: &str, source: String) -> Result<Function<'js>, CaughtError<'js>> {
    let mut options = EvalOptions::default();
    options.filename = Some(file.to_string());
    options.strict = false;
    ctx.eval_with_options::<Function, _>(source, options).catch(ctx)
}

fn compile<'js>(ctx: &Ctx<'js>, request: &JsRequest) -> Result<Function<'js>, CaughtError<'js>> {
    let source = module_syntax(&request.source);
    let expression = source.trim().trim_end_matches(';');
    if !expression.is_empty()
        && let Ok(function) = eval_function(ctx, &request.file, format!("(async function (kelvin, params) {{ return (\n{expression}\n); }})"))
    {
        return Ok(function);
    }
    eval_function(ctx, &request.file, format!("(async function (kelvin, params) {{ var __kelvinDefault;\n{source}\nreturn __kelvinDefault; }})"))
}

fn code_lines(source: &str) -> Vec<bool> {
    enum At {
        Code,
        Line,
        Block,
        Text(u8),
        Template,
    }
    let mut starts = vec![true];
    let (mut at, mut nesting): (At, Vec<Option<u32>>) = (At::Code, Vec::new());
    let bytes = source.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let (byte, next) = (bytes[index], bytes.get(index + 1).copied());
        match (&at, byte) {
            (_, b'\n') => {
                if matches!(at, At::Line | At::Text(_)) {
                    at = At::Code;
                }
                starts.push(matches!(at, At::Code));
            }
            (At::Line, _) => {}
            (At::Block, b'*') if next == Some(b'/') => {
                at = At::Code;
                index += 1;
            }
            (At::Block, _) => {}
            (At::Text(_) | At::Template, b'\\') => {
                if next == Some(b'\n') {
                    starts.push(false);
                }
                index += 1;
            }
            (At::Text(quote), _) if byte == *quote => at = At::Code,
            (At::Text(_), _) => {}
            (At::Template, b'`') => {
                nesting.pop();
                at = At::Code;
            }
            (At::Template, b'$') if next == Some(b'{') => {
                nesting.push(Some(0));
                at = At::Code;
                index += 1;
            }
            (At::Template, _) => {}
            (At::Code, b'/') if next == Some(b'/') => at = At::Line,
            (At::Code, b'/') if next == Some(b'*') => {
                at = At::Block;
                index += 1;
            }
            (At::Code, b'\'' | b'"') => at = At::Text(byte),
            (At::Code, b'`') => {
                nesting.push(None);
                at = At::Template;
            }
            (At::Code, b'{') => {
                if let Some(Some(depth)) = nesting.last_mut() {
                    *depth += 1;
                }
            }
            (At::Code, b'}') => match nesting.last_mut() {
                Some(Some(0)) => {
                    nesting.pop();
                    at = At::Template;
                }
                Some(Some(depth)) => *depth -= 1,
                _ => {}
            },
            (At::Code, _) => {}
        }
        index += 1;
    }
    starts
}

fn module_syntax(source: &str) -> String {
    let lines: Vec<String> = source
        .split('\n')
        .zip(code_lines(source))
        .map(|(line, code)| {
            if !code {
                line.to_string()
            } else if let Some(rest) = line.strip_prefix("export default ") {
                format!("__kelvinDefault = {rest}")
            } else if let Some(rest) = line.strip_prefix("export ") {
                rest.to_string()
            } else {
                line.to_string()
            }
        })
        .collect();
    lines.join("\n")
}

fn position(stack: &str, file: &str) -> Option<(u32, u32)> {
    let needle = format!("{file}:");
    let rest = &stack[stack.find(&needle)? + needle.len()..];
    let mut numbers = rest.split(|c: char| !c.is_ascii_digit()).map(str::parse::<u32>);
    let line = numbers.next()?.ok()?;
    let column = numbers.next().and_then(Result::ok).unwrap_or(1);
    Some((line.checked_sub(WRAPPER_LINES)?.max(1), column))
}

fn excerpt(source: &str, line: u32) -> Option<&str> {
    source.split('\n').nth(line.checked_sub(1)? as usize).map(str::trim).filter(|text| !text.is_empty())
}

fn describe<'js>(ctx: &Ctx<'js>, error: CaughtError<'js>, request: &JsRequest, clock: &Clock) -> Failure {
    if clock.must_stop() {
        return timed_out(clock, &request.file);
    }
    let heap = &request.heap;
    let out_of_memory = || {
        Failure::new(
            "memory limit",
            &request.file,
            format!("the run used more than {} MB of script memory, nested plugins included", heap.limit() >> 20),
            "filter data before collecting it, and return less",
        )
    };
    let (object, name, message, stack) = match error {
        CaughtError::Exception(exception) => {
            let name: String = exception.get("name").unwrap_or_else(|_| "Error".to_string());
            let message = exception.message().unwrap_or_default();
            let stack = exception.stack().unwrap_or_default();
            (Some(exception.into_object()), name, message, stack)
        }
        CaughtError::Value(value) => {
            if value.is_null() && heap.exhausted() {
                return out_of_memory();
            }
            let text = ctx.json_stringify(value).ok().flatten().and_then(|text| text.to_string().ok());
            if clock.must_stop() {
                let mut failure = timed_out(clock, &request.file);
                failure.cause.push_str(", while the thrown value was turned into text");
                return failure;
            }
            return Failure::new("the script threw", &request.file, text.unwrap_or_else(|| "a value that is not plain data".to_string()), "throw new Error(\"what went wrong\") to say why");
        }
        CaughtError::Error(rquickjs::Error::Allocation) => return out_of_memory(),
        CaughtError::Error(error) => return Failure::new("the script failed", &request.file, error.to_string(), ""),
    };
    if heap.exhausted() && message.contains("out of memory") {
        return out_of_memory();
    }
    let at = position(&stack, &request.file);
    let place = match at {
        Some((line, column)) => format!("{}:{line}:{column}", request.file),
        None => request.file.clone(),
    };
    let line = at.and_then(|(line, _)| excerpt(&request.source, line)).map(|text| format!("\n  at line: {text}")).unwrap_or_default();
    if name == "KelvinError"
        && let Some(object) = object
    {
        let text = |key: &str| object.get::<_, String>(key).unwrap_or_default();
        let target = match text("target") {
            target if target.is_empty() => place.clone(),
            target => format!("{target}, {place}"),
        };
        return Failure::new(&text("error"), target, format!("{}{line}", text("cause")), text("hint"));
    }
    let hint = match name.as_str() {
        "SyntaxError" if request.source.contains("import ") => "scripts have no imports: kelvin and params are globals",
        "SyntaxError" => "the script is the body of an async function; return the result",
        "ReferenceError" => "only kelvin, params, mm, mil, toMm, toMil, console and standard JavaScript exist",
        "TypeError" => "kelvin.help(name) and kelvin.commands(words) describe the API and its results",
        _ => "",
    };
    Failure::new(&name, place, format!("{message}{line}"), hint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_code_lines_lose_export() {
        let source = "export const a = `x\nexport b ${ {c: `\nexport d`} } e\nexport f`;\n/*\nexport g */\nexport default 1; // `\nexport const h = '`';\nexport i";
        assert_eq!(
            module_syntax(source),
            "const a = `x\nexport b ${ {c: `\nexport d`} } e\nexport f`;\n/*\nexport g */\n__kelvinDefault = 1; // `\nconst h = '`';\ni"
        );
    }

    #[test]
    fn positions_leave_out_the_wrapper() {
        assert_eq!(position("    at <anonymous> (index.js:4:7)\n", "index.js"), Some((3, 7)));
        assert_eq!(position("    at index.js:2:1", "index.js"), Some((1, 1)));
        assert_eq!(position("    at kelvin.js:9:1", "index.js"), None);
    }
}
