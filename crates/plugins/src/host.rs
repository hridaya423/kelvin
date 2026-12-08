use kelvin_engine::core::{COMMANDS, Call, Draft, DraftMark, Engine, args::schema};
use kelvin_engine::geom::V2;
use kelvin_engine::pcb::board_outline::board_polygon_outlines;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::clock::Limits;
use crate::error::Failure;
use crate::export;
use crate::facade;
use crate::logs::LogSink;
use crate::outputs::{Outputs, Reach};
use crate::outside;
use crate::panel;
use crate::policy::{self, Permission, Permissions};
use crate::parts;
use crate::reads::{self, Check, PartKind};
use crate::reference;
use crate::registry::Plugin;
use crate::run::{Mode, Script};
use crate::stitch;

pub(crate) struct HostState {
    pub(crate) draft: Draft,
    pub(crate) permissions: Permissions,
    pub(crate) selection: Vec<String>,
    pub(crate) marks: Vec<DraftMark>,
    pub(crate) callable: Vec<Plugin>,
    pub(crate) logs: LogSink,
    pub(crate) depth: u32,
    pub(crate) limits: Limits,
    pub(crate) calls: usize,
    pub(crate) changes: usize,
    pub(crate) reach: Reach,
    pub(crate) outputs: Outputs,
    mode: Mode,
    pub(crate) by_user: bool,
    pub(crate) attached: bool,
    clean: DraftMark,
}

impl HostState {
    pub(crate) fn new(engine: &mut Engine, script: &Script, mode: Mode, logs: LogSink) -> Result<HostState, Failure> {
        let draft = engine.begin_draft().map_err(|busy| Failure::new("the design is busy", &script.label, busy.to_string(), "run it again when the other run ends"))?;
        let clean = draft.mark();
        Ok(HostState {
            draft,
            permissions: script.permissions.clone(),
            selection: script.selection.clone(),
            marks: Vec::new(),
            callable: script.callable.clone(),
            logs,
            depth: 0,
            limits: script.limits,
            calls: 0,
            changes: 0,
            reach: Reach { external: script.external, dry: mode == Mode::Preview, reads: script.reads.clone() },
            outputs: Outputs::default(),
            mode,
            by_user: false,
            attached: false,
            clean,
        })
    }

    pub(crate) fn for_agent(&self) -> bool {
        !self.by_user && (self.mode == Mode::Park || self.attached)
    }
}

pub(crate) struct Host<'a> {
    pub(crate) engine: &'a mut Engine,
    pub(crate) state: &'a mut HostState,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mark {
    mark: usize,
}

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

fn writes_or_starts(op: &str) -> Option<&'static str> {
    Some(match op {
        "export_fab" => "kelvin.export.fab",
        "export_ibom" => "kelvin.export.ibom",
        "export_model" => "kelvin.export.model",
        "export_render3d" => "kelvin.export.render3d",
        "export_layers" => "kelvin.export.layers",
        "panel_write" => "kelvin.panel.write",
        "part_import" => "kelvin.parts.import",
        "part_create" => "kelvin.parts.create",
        "blender_open" => "kelvin.blender.open",
        _ => return None,
    })
}

fn no_preview_download(target: &str) -> Failure {
    Failure::new(
        "preview cannot download a part",
        target,
        "an import downloads the part and keeps it in the parts cache before it can say what it would write",
        "run it without preview: true",
    )
}

fn no_file_read(op: &policy::Operation, args: &Value, target: &str) -> Result<(), Failure> {
    match policy::read_argument(op, args) {
        Some(arg) => Err(Failure::new("not allowed in a script", target, format!("`{arg}` names a file, and scripts have no file system"), format!("leave `{arg}` out"))),
        None => Ok(()),
    }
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
    fn gate(&self, op: &str) -> Result<(), Failure> {
        let Some(target) = writes_or_starts(op) else { return Ok(()) };
        if self.state.mode == Mode::Preview {
            return if op == "part_import" { Err(no_preview_download(target)) } else { Ok(()) };
        }
        if self.state.for_agent() && self.state.draft.mark() != self.state.clean {
            return Err(Failure::new(
                "the design changes of this run are not accepted",
                target,
                "a file written now would show a design the user has not accepted",
                "leave this call out of the run; when the user has accepted the proposal, call execute again with only this call",
            ));
        }
        Ok(())
    }

    pub fn call(&mut self, op: &str, args: Value) -> Result<Value, Failure> {
        self.gate(op)?;
        let permissions = &self.state.permissions;
        match op {
            "query" => self.query(parse(op, args)?),
            "apply" => self.apply(parse(op, args)?),
            "items" => {
                let filter = parse(op, args)?;
                for (_, kind) in reads::item_documents(self.engine, &filter)? {
                    permissions.require(if kind == "schematic" { Permission::SchematicRead } else { Permission::BoardRead }, "kelvin.items")?;
                }
                reads::items(self.engine, filter).map(Value::Array)
            }
            "parts" => {
                let PartsOf { kind, refs } = parse(op, args)?;
                match kind {
                    PartKind::Footprint => permissions.require(Permission::BoardRead, "kelvin.footprints")?,
                    PartKind::Symbol => permissions.require(Permission::SchematicRead, "kelvin.symbols")?,
                }
                let refs = refs.as_ref().map(reads::wanted).transpose()?;
                reads::parts(self.engine, kind, refs.as_deref()).map(Value::Array)
            }
            "pads" => {
                permissions.require(Permission::BoardRead, "kelvin.pads")?;
                let refs = args.get("refs").filter(|refs| !refs.is_null()).map(reads::wanted).transpose()?;
                reads::pads(self.engine, refs.as_deref()).map(Value::Array)
            }
            "properties" => {
                let id = args["id"].as_str().unwrap_or_default();
                permissions.require(reads::document_of(self.engine, id), "kelvin.properties")?;
                reads::properties(self.engine, id)
            }
            "report" => {
                let ReportOf { check, options } = parse(op, args)?;
                match check {
                    Check::Drc => permissions.require(Permission::BoardRead, "kelvin.drc")?,
                    Check::Erc => permissions.require(Permission::SchematicRead, "kelvin.erc")?,
                }
                reads::report(self.engine, check, options)
            }
            "summary" => {
                permissions.require_any_read("kelvin.summary")?;
                facade::summary(self.engine, parse(op, args)?)
            }
            "find" => {
                permissions.require(facade::find_needs(&args), "kelvin.find")?;
                facade::find(self.engine, facade::lengths("kelvin.find", args)?)
            }
            "item" => {
                permissions.require_any_read("kelvin.item")?;
                facade::item(self.engine, parse(op, args)?)
            }
            "near" => {
                permissions.require(Permission::BoardRead, "kelvin.near")?;
                facade::near(self.engine, parse(op, facade::lengths("kelvin.near", args)?)?)
            }
            "drc_local" => {
                permissions.require(Permission::BoardRead, "kelvin.drc.local")?;
                facade::drc_local(self.engine, parse(op, facade::lengths("kelvin.drc.local", args)?)?)
            }
            "stitch_plan" => {
                permissions.require(Permission::BoardRead, "kelvin.board.stitchPlan")?;
                stitch::stitch_plan(self.engine, parse(op, args)?)
            }
            "pours" => {
                permissions.require(Permission::BoardRead, "kelvin.board.pours")?;
                let net = args["net"].as_str().unwrap_or_default().to_string();
                stitch::pours(self.engine, &net)
            }
            "export_fab" => {
                permissions.require(Permission::BoardRead, "kelvin.export.fab")?;
                permissions.require(Permission::FilesWrite, "kelvin.export.fab")?;
                let args = parse(op, args)?;
                export::fab(self.engine, &self.state.reach, &mut self.state.outputs, args)
            }
            "export_ibom" => {
                permissions.require(Permission::BoardRead, "kelvin.export.ibom")?;
                permissions.require(Permission::FilesWrite, "kelvin.export.ibom")?;
                let args = parse(op, args)?;
                export::ibom(self.engine, &self.state.reach, &mut self.state.outputs, args)
            }
            "export_model" => {
                permissions.require(Permission::BoardRead, "kelvin.export.model")?;
                permissions.require(Permission::FilesWrite, "kelvin.export.model")?;
                let args = parse(op, args)?;
                export::model(self.engine, &self.state.reach, &mut self.state.outputs, args)
            }
            "export_layers" => {
                permissions.require(Permission::BoardRead, "kelvin.export.layers")?;
                permissions.require(Permission::FilesWrite, "kelvin.export.layers")?;
                let args = parse(op, args)?;
                export::layers(self.engine, &self.state.reach, &mut self.state.outputs, args)
            }
            "export_render3d" => {
                permissions.require(Permission::BoardRead, "kelvin.export.render3d")?;
                permissions.require(Permission::FilesWrite, "kelvin.export.render3d")?;
                let args = parse(op, args)?;
                export::render3d(self.engine, &self.state.reach, &mut self.state.outputs, args)
            }
            "panel_plan" => {
                permissions.require(Permission::BoardRead, "kelvin.panel.plan")?;
                if args["also"].as_str().is_some_and(|also| !also.is_empty()) {
                    permissions.require(Permission::FilesRead, "kelvin.panel.plan")?;
                }
                panel::planned(self.engine, &self.state.reach, parse(op, args)?)
            }
            "panel_write" => {
                permissions.require(Permission::BoardRead, "kelvin.panel.write")?;
                permissions.require(Permission::FilesWrite, "kelvin.panel.write")?;
                if args["also"].as_str().is_some_and(|also| !also.is_empty()) {
                    permissions.require(Permission::FilesRead, "kelvin.panel.write")?;
                }
                let args = parse(op, args)?;
                panel::write(self.engine, &self.state.reach, &mut self.state.outputs, args)
            }
            "datasheet" => {
                permissions.require(Permission::FilesRead, "kelvin.parts.datasheet")?;
                parts::datasheet(self.engine, &self.state.reach, parse(op, args)?)
            }
            "part_import" => {
                permissions.require(Permission::Network, "kelvin.parts.import")?;
                permissions.require(Permission::FilesWrite, "kelvin.parts.import")?;
                let args = parse(op, args)?;
                parts::import(self.engine, &mut self.state.outputs, args)
            }
            "part_create" => {
                permissions.require(Permission::FilesWrite, "kelvin.parts.create")?;
                let args = parse(op, args)?;
                parts::create(self.engine, &self.state.reach, &mut self.state.outputs, args)
            }
            "blender_open" => {
                permissions.require(Permission::ProgramsOpen, "kelvin.blender.open")?;
                permissions.require(Permission::FilesWrite, "kelvin.blender.open")?;
                let args = parse(op, args)?;
                let may_start = !self.state.for_agent();
                export::blender(self.engine, &self.state.reach, may_start, &mut self.state.outputs, args)
            }
            "commands" => Ok(self.commands(args["filter"].as_str().unwrap_or_default())),
            "help" => help(args["name"].as_str().unwrap_or_default()),
            "outline" => self.outline(),
            "selection" => Ok(json!(self.state.selection)),
            "plugins" => Ok(json!(self.state.callable.iter().map(|plugin| json!({ "id": plugin.manifest.id, "name": plugin.manifest.name, "description": plugin.manifest.description, "params": plugin.manifest.params })).collect::<Vec<_>>())),
            "zones_at" => {
                permissions.require(Permission::BoardRead, "kelvin.board.zonesAt")?;
                let ZonesAt { points } = parse(op, args)?;
                reads::zones_at(self.engine, &points)
            }
            "mark" => {
                self.state.marks.push(self.state.draft.mark());
                Ok(json!(self.state.marks.len() - 1))
            }
            "release" => {
                self.mark_index(parse(op, args)?)?;
                self.state.marks.pop();
                Ok(Value::Null)
            }
            "rewind" => {
                let index = self.mark_index(parse(op, args)?)?;
                let mark = self.state.marks[index];
                self.engine.rewind_draft(&mut self.state.draft, mark);
                self.state.marks.truncate(index);
                Ok(Value::Null)
            }
            other => Err(Failure::new("unknown operation", other, "the kelvin object has no such operation", "")),
        }
    }

    fn mark_index(&self, Mark { mark }: Mark) -> Result<usize, Failure> {
        if mark.checked_add(1) != Some(self.state.marks.len()) {
            return Err(Failure::new("bad savepoint", "kelvin.attempt", "attempts must end in the reverse order of their start", ""));
        }
        Ok(mark)
    }

    fn query(&mut self, query: Query) -> Result<Value, Failure> {
        let Some(op) = policy::operation(&query.name) else { return Err(unknown(&query.name, "query")) };
        if op.command {
            return Err(Failure::new("not a query", op.name, "it is a command that changes the design", format!("use kelvin.apply({{command: {:?}, args: {{...}}}})", op.name)));
        }
        match op.reads() {
            Some(permission) => self.state.permissions.require(permission, op.name)?,
            None => self.state.permissions.require_any_read(op.name)?,
        }
        if let Some(permission) = op.also_reads() {
            self.state.permissions.require(permission, op.name)?;
        }
        if let Some(reason) = op.refusal() {
            return Err(Failure::new("not allowed in a script", op.name, reason, ""));
        }
        let given = if query.args.is_null() { json!({}) } else { query.args };
        let args = self.engine.ax().resolve_query(op.name, &given).map_err(|error| script_failure(error, "kelvin.query"))?;
        no_file_read(&op, &args, op.name)?;
        let value = self.engine.query(op.name, &args).map_err(|error| {
            let cause = error.to_string();
            let hint = argument_hint(&cause, &args).unwrap_or_else(|| usage_hint(op.name));
            Failure::new("query failed", op.name, cause, hint)
        })?;
        Ok(kelvin_engine::ax::answer(op.name, &args, value))
    }

    fn apply(&mut self, mut apply: Apply) -> Result<Value, Failure> {
        let limit = self.state.limits.changes;
        if self.state.changes + apply.calls.len() > limit {
            return Err(Failure::new(
                "too many changes",
                "kelvin.apply",
                format!("this apply would bring the run to {} commands; a run applies at most {limit}", self.state.changes + apply.calls.len()),
                "split the work into several runs",
            ));
        }
        self.state.changes += apply.calls.len();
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
            if let Some(reason) = policy::refusal(def.effects, def.args) {
                return Err(Failure::new("not allowed in a script", target, reason, ""));
            }
        }
        crate::anchors::named_pads(self.engine, &mut apply.calls)?;
        let calls = self.engine.ax().resolve(&apply.calls).map_err(|error| script_failure(error, "kelvin.apply"))?;
        for (index, call) in calls.iter().enumerate() {
            if let Some(op) = policy::operation(&call.command) {
                let target = format!("calls[{index}] {}", call.command);
                no_file_read(&op, &call.args, &target)?;
                if self.state.for_agent() {
                    outside::worksheet_inside(&op, &call.args, &target)?;
                }
            }
        }
        let mark = self.state.draft.mark();
        let old = self.engine.design().board.as_ref().map(|(_, board)| board.clone());
        let applied = self.engine.extend_draft(&mut self.state.draft, &calls).map_err(|error| {
            let cause = error.error.to_string();
            let given = apply.calls.get(error.index).map_or(&Value::Null, |call| &call.args);
            let hint = argument_hint(&cause, given).unwrap_or_else(|| match &error.error {
                _ if cause.contains("the pair does not fit") => "the pair router starts straight or at 45 degrees from a pad: give waypoints that lie on those lines, or route each net with board.route {from, to, net}".to_string(),
                kelvin_engine::core::CommandError::Argument { .. } => usage_hint(&error.command),
                kelvin_engine::core::CommandError::UnknownItem(_) => "ids come from kelvin.footprints(), kelvin.items() or the diff of an earlier apply".to_string(),
                _ => String::new(),
            });
            Failure::new("command failed", format!("calls[{}] {}", error.index, error.command), cause, hint)
        })?;
        let warnings = old.as_ref().map_or_else(Vec::new, |old| kelvin_engine::ax::net_warnings(old, self.engine, &applied.diff, &calls));
        let touched = old.as_ref().and_then(|old| kelvin_engine::ax::touched_box(old, self.engine, &applied.diff));
        if apply.preview {
            self.engine.rewind_draft(&mut self.state.draft, mark);
        } else if let Err(denied) = self.state.permissions.require_writes(self.engine, "kelvin.apply", &applied.diff) {
            self.engine.rewind_draft(&mut self.state.draft, mark);
            return Err(denied);
        }
        let mut value = serde_json::to_value(applied).expect("engine results serialize");
        if !warnings.is_empty() {
            value["warnings"] = json!(warnings);
        }
        if let Some(area) = touched {
            let mm = |nm: i32| kelvin_engine::ax::mm(nm.into());
            value["touched"] = json!([mm(area.left()), mm(area.top()), mm(area.right()), mm(area.bottom())]);
        }
        Ok(value)
    }

    fn commands(&self, filter: &str) -> Value {
        match filter.trim() {
            "" => json!(reference::groups()),
            filter => json!(reference::operations(filter)),
        }
    }

    fn outline(&mut self) -> Result<Value, Failure> {
        self.state.permissions.require(Permission::BoardRead, "kelvin.board.outline")?;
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

fn script_failure(error: kelvin_engine::ax::AxError, call: &str) -> Failure {
    let fault = serde_json::to_value(error.error).ok().and_then(|fault| fault.as_str().map(str::to_owned)).unwrap_or_else(|| "bad argument".to_owned());
    Failure::new(&fault, error.target.unwrap_or_else(|| call.to_owned()), error.cause, error.hint)
}

fn usage_hint(name: &str) -> String {
    match reference::usage(name) {
        Some(signature) => format!("{signature}; kelvin.help({name:?}) describes each argument"),
        None => format!("kelvin.help({name:?}) lists the arguments"),
    }
}

fn argument_hint(cause: &str, args: &Value) -> Option<String> {
    if cause.contains("expected an integer, found") && cause.rsplit("found ").next().is_some_and(|found| found.contains('.')) {
        return Some("kelvin.query and kelvin.apply take lengths and positions in whole nanometres: write mm(117.5) or \"117.5mm\", not 117.5".to_string());
    }
    if !(cause.contains("is not a UUID") || cause.contains("no item has id")) {
        return None;
    }
    let is_uuid = |text: &str| text.len() == 36 && text.bytes().filter(|&b| b == b'-').count() == 4;
    let named = args.as_object()?.values().flat_map(|value| value.as_array().cloned().unwrap_or_else(|| vec![value.clone()])).find_map(|value| value.as_str().filter(|text| !is_uuid(text)).map(str::to_string))?;
    Some(format!("a name is not read in this place, which takes a UUID: kelvin.footprint({named:?}).id gives a footprint's id, kelvin.items({{kind, box}}) any item's"))
}

fn help(name: &str) -> Result<Value, Failure> {
    let Some(op) = policy::operation(name) else {
        return match reference::sdk(name) {
            Some(doc) => Ok(json!({ "name": doc.name, "kind": "script api", "about": doc.about })),
            None => Err(unknown(name, "command or query")),
        };
    };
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_argument_hint_names_only_calls_the_script_api_declares() {
        let hints = [
            argument_hint("argument `x`: expected an integer, found 117.5", &json!({})).unwrap(),
            argument_hint("argument `id`: \"U1\" is not a UUID", &json!({ "id": "U1" })).unwrap(),
        ];
        assert!(hints[0].contains("kelvin.apply") && hints[0].contains("mm(117.5)"), "{}", hints[0]);
        assert!(hints[1].contains("kelvin.footprint(\"U1\").id"), "{}", hints[1]);
        let declared: Vec<String> = reference::docs().into_iter().map(|doc| doc.name).collect();
        let named: Vec<&str> = hints.iter().flat_map(|hint| hint.match_indices("kelvin.").map(|(at, _)| hint[at..].split(|c: char| !(c.is_alphanumeric() || c == '.')).next().unwrap())).collect();
        assert_eq!(named.len(), 4, "{named:?}");
        for name in named {
            assert!(declared.iter().any(|known| known == name), "{name}");
        }
        assert_eq!(argument_hint("no net has this name", &json!({ "net": "GND" })), None);
    }
}
