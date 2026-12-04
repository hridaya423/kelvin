use kelvin_engine::core::{COMMANDS, Call, Draft, DraftMark, Engine, args::schema};
use kelvin_engine::geom::V2;
use kelvin_engine::pcb::board_outline::board_polygon_outlines;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::Failure;
use crate::logs::LogSink;
use crate::policy::{self, Permissions};
use crate::reads::{self, Check, PartKind};
use crate::reference;
use crate::registry::Plugin;

pub(crate) struct HostState {
    pub(crate) draft: Draft,
    pub(crate) permissions: Permissions,
    pub(crate) selection: Vec<String>,
    pub(crate) marks: Vec<DraftMark>,
    pub(crate) callable: Vec<Plugin>,
    pub(crate) logs: LogSink,
    pub(crate) depth: u32,
}

impl HostState {
    pub(crate) fn new(engine: &mut Engine, permissions: Permissions, selection: Vec<String>, callable: Vec<Plugin>, logs: LogSink) -> HostState {
        let draft = engine.begin_draft();
        HostState { draft, permissions, selection, marks: Vec::new(), callable, logs, depth: 0 }
    }
}

pub(crate) struct Host<'a> {
    pub(crate) engine: &'a mut Engine,
    pub(crate) state: &'a mut HostState,
}

const APPLY_LIMIT: usize = 20_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Apply {
    calls: Vec<Call>,
    #[serde(default)]
    preview: bool,
}

#[derive(Deserialize)]
struct PartsOf {
    kind: PartKind,
    refs: Option<Value>,
}

#[derive(Deserialize)]
struct ZonesAt {
    points: Vec<[i64; 2]>,
}

#[derive(Deserialize)]
struct ReportOf {
    check: Check,
    #[serde(default)]
    options: Value,
}

#[derive(Deserialize)]
struct Query {
    name: String,
    #[serde(default)]
    args: Value,
}

fn parse<T: serde::de::DeserializeOwned>(op: &str, args: Value) -> Result<T, Failure> {
    serde_json::from_value(args).map_err(|error| Failure::new("bad arguments", format!("kelvin.{op}"), error.to_string(), ""))
}

fn unknown(name: &str, kind: &str) -> Failure {
    let near = policy::similar(name, 5);
    let hint = match near.is_empty() {
        true => "kelvin.commands(\"words\") searches the names".to_string(),
        false => format!("did you mean {}? kelvin.commands(\"words\") searches the names", near.join(", ")),
    };
    Failure::new(&format!("unknown {kind}"), name, format!("no {kind} has this name"), hint)
}

impl Host<'_> {
    pub fn call(&mut self, op: &str, args: Value) -> Result<Value, Failure> {
        match op {
            "query" => self.query(parse(op, args)?),
            "apply" => self.apply(parse(op, args)?),
            "items" => {
                self.state.permissions.require_read("kelvin.items")?;
                reads::items(self.engine, parse(op, args)?).map(Value::Array)
            }
            "parts" => {
                self.state.permissions.require_read("kelvin.footprints")?;
                let PartsOf { kind, refs } = parse(op, args)?;
                let refs = refs.as_ref().map(reads::wanted).transpose()?;
                reads::parts(self.engine, kind, refs.as_deref()).map(Value::Array)
            }
            "pads" => {
                self.state.permissions.require_read("kelvin.pads")?;
                let refs = args.get("refs").filter(|refs| !refs.is_null()).map(reads::wanted).transpose()?;
                reads::pads(self.engine, refs.as_deref()).map(Value::Array)
            }
            "properties" => {
                self.state.permissions.require_read("kelvin.properties")?;
                reads::properties(self.engine, args["id"].as_str().unwrap_or_default())
            }
            "report" => {
                self.state.permissions.require_read("kelvin.drc")?;
                let ReportOf { check, options } = parse(op, args)?;
                reads::report(self.engine, check, options)
            }
            "commands" => Ok(self.commands(args["filter"].as_str().unwrap_or_default())),
            "help" => help(args["name"].as_str().unwrap_or_default()),
            "outline" => self.outline(),
            "selection" => Ok(json!(self.state.selection)),
            "plugins" => Ok(json!(self.state.callable.iter().map(|plugin| json!({ "id": plugin.manifest.id, "name": plugin.manifest.name, "description": plugin.manifest.description, "params": plugin.manifest.params })).collect::<Vec<_>>())),
            "zones_at" => {
                self.state.permissions.require_read("kelvin.board.zonesAt")?;
                let ZonesAt { points } = parse(op, args)?;
                reads::zones_at(self.engine, &points)
            }
            "mark" => {
                self.state.marks.push(self.state.draft.mark());
                Ok(json!(self.state.marks.len() - 1))
            }
            "release" => {
                self.mark_index(&args)?;
                self.state.marks.pop();
                Ok(Value::Null)
            }
            "rewind" => {
                let index = self.mark_index(&args)?;
                let mark = self.state.marks[index];
                self.engine.rewind_draft(&mut self.state.draft, mark);
                self.state.marks.truncate(index);
                Ok(Value::Null)
            }
            other => Err(Failure::new("unknown operation", other, "the kelvin object has no such operation", "")),
        }
    }

    fn mark_index(&self, args: &Value) -> Result<usize, Failure> {
        let index = args["mark"].as_u64().unwrap_or(u64::MAX) as usize;
        if index + 1 != self.state.marks.len() {
            return Err(Failure::new("bad savepoint", "kelvin.attempt", "attempts must end in the reverse order of their start", ""));
        }
        Ok(index)
    }

    fn query(&mut self, query: Query) -> Result<Value, Failure> {
        let Some(op) = policy::operation(&query.name) else { return Err(unknown(&query.name, "query")) };
        if op.command {
            return Err(Failure::new("not a query", op.name, "it is a command that changes the design", format!("use kelvin.apply({{command: {:?}, args: {{...}}}})", op.name)));
        }
        self.state.permissions.require_read(op.name)?;
        if let Some(reason) = op.refusal() {
            return Err(Failure::new("not allowed in a script", op.name, reason, ""));
        }
        let args = if query.args.is_null() { json!({}) } else { query.args };
        self.engine.query(op.name, &args).map_err(|error| {
            Failure::new("query failed", op.name, error.to_string(), format!("kelvin.help({:?}) lists the arguments", op.name))
        })
    }

    fn apply(&mut self, apply: Apply) -> Result<Value, Failure> {
        if apply.calls.len() > APPLY_LIMIT {
            return Err(Failure::new("too many calls", "kelvin.apply", format!("{} calls; one apply takes at most {APPLY_LIMIT}", apply.calls.len()), "apply them in slices; the run is still one undo step"));
        }
        if apply.calls.is_empty() {
            return Err(Failure::new("nothing to apply", "kelvin.apply", "the list of calls is empty", ""));
        }
        for (index, call) in apply.calls.iter().enumerate() {
            let target = format!("calls[{index}] {}", call.command);
            let Some(def) = COMMANDS.iter().find(|def| def.name == call.command) else {
                return Err(match policy::operation(&call.command) {
                    Some(op) if !op.command => Failure::new("not a command", target, "it is a query", format!("use kelvin.query({:?}, {{...}})", op.name)),
                    Some(op) => Failure::new("not allowed in a script", target, op.refusal().unwrap_or("it works outside the design"), ""),
                    None => Failure { target, ..unknown(&call.command, "command") },
                });
            };
            if let Some(reason) = policy::refusal(def.name, def.args) {
                return Err(Failure::new("not allowed in a script", target, reason, ""));
            }
        }
        let mark = self.state.draft.mark();
        let applied = self.engine.extend_draft(&mut self.state.draft, &apply.calls).map_err(|error| {
            let hint = match &error.error {
                kelvin_engine::core::CommandError::Argument { .. } => format!("kelvin.help({:?}) lists the arguments", error.command),
                kelvin_engine::core::CommandError::UnknownItem(_) => "ids come from kelvin.footprints(), kelvin.items() or the diff of an earlier apply".to_string(),
                _ => String::new(),
            };
            Failure::new("command failed", format!("calls[{}] {}", error.index, error.command), error.error.to_string(), hint)
        })?;
        if apply.preview {
            self.engine.rewind_draft(&mut self.state.draft, mark);
        } else if let Err(denied) = self.state.permissions.require_writes(self.engine, "kelvin.apply", &applied.diff) {
            self.engine.rewind_draft(&mut self.state.draft, mark);
            return Err(denied);
        }
        Ok(serde_json::to_value(applied).expect("engine results serialize"))
    }

    fn commands(&self, filter: &str) -> Value {
        json!(reference::operations(filter))
    }

    fn outline(&mut self) -> Result<Value, Failure> {
        self.state.permissions.require_read("kelvin.board.outline")?;
        let Some((_, board)) = self.engine.design().board.as_ref() else {
            return Err(Failure::new("no board", "kelvin.board.outline", "the open design has no board", ""));
        };
        let (closed, set) = board_polygon_outlines(board, false);
        let points = |chain: &kelvin_engine::geom::shape_line_chain::ShapeLineChain| -> Vec<[i32; 2]> { chain.cpoints().iter().map(|&V2 { x, y }| [x, y]).collect() };
        let polygons: Vec<Value> = set
            .cpolygons()
            .iter()
            .map(|polygon| {
                let mut chains = polygon.iter();
                json!({
                    "outline": chains.next().map(&points).unwrap_or_default(),
                    "holes": chains.map(&points).collect::<Vec<_>>(),
                })
            })
            .collect();
        Ok(json!({ "closed": closed, "polygons": polygons }))
    }
}

fn help(name: &str) -> Result<Value, Failure> {
    let Some(op) = policy::operation(name) else { return Err(unknown(name, "command or query")) };
    let mut help = json!({
        "name": op.name,
        "kind": if op.command { "command" } else { "query" },
        "title": op.title,
        "description": op.description,
        "args": schema(op.args),
    });
    if let Some(reason) = op.refusal() {
        help["refused"] = json!(format!("scripts cannot call it: {reason}"));
    }
    Ok(help)
}
