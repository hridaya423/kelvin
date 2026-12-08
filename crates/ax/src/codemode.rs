use std::path::{Path, PathBuf};

use kelvin_engine::ax::{AxError, Doc, Fault, engine_docs};
use kelvin_engine::core::{DocId, Engine};
use kelvin_plugins::{Failure, Invocation, Limits, Mode, Mount, Outcome, Plugin, Registry, Runner, Runtime, Scope, Script, scope_of};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::ax::{Format, Out, Reply, Syntax, format_of};
use crate::plugin;

pub const TESTS_AT_ONCE: usize = 2;
const SLOW: std::time::Duration = std::time::Duration::from_secs(1);

pub const INSTRUCTIONS: &str = "Kelvin edits KiCad 10 designs: open, then execute (one script per job: read, change, check, return a short answer), then save.\n\
In execute every kelvin.* call is synchronous and returns plain data (no await, .then or .catch). find kinds: part (a footprint), symbol, pad, net, track, via, zone. Names: R1, U3.14, +3V3, F.Cu. find, summary and drc take mm; apply and query whole nm or mm(1.27). Names in one apply are read before it runs: place in one apply, route in the next.\n\
One call does each of these jobs (search \"name\" shows the arguments); do not write your own algorithm for them:\n\
- place: board.place_footprint {footprint, near:\"U2.14\" (free spot) or at, reference, value, nets:{\"1\":\"VCC\"}, side:\"back\"}; route: board.route {from:\"C50.1\", to:\"U2.14\", net}; pair: board.route_diff_pair {from:\"J1:2\", to:\"U1:30\", gap}; then zone.fill\n\
- stitching vias: board.stitch_vias {net, spacing, offset}; swap a footprint: board.exchange_footprints {mode:\"change\", match:\"reference\", pattern, footprint}\n\
- schematic: schematic.annotate, wire.add, field.set; board from schematic: board.update_from_schematic; copy a channel: board.repeat_layout\n\
- board-house package (Gerbers, drill, BOM, placement): kelvin.export.fab({house, folder}); check a change: kelvin.drc.local({parts:[\"C50\"]})";

pub const EXECUTE: &str = "Runs JavaScript on the open design and returns what the script returns. \
Do a whole task in one script: read, apply, check (.drc.local), return a short answer. kelvin.* calls are synchronous. \
API (`search` finds more): kelvin.find({kind, ref, value, net, layer, near, radius, box, fields}), .summary(of?), .drc.local({near | box | parts}), \
.drc(), .erc(), .footprints(\"R*\"), .footprint(ref), .pads(refs), .symbols(), .layers(), .items({kind, box}), .properties(id), .board.outline(), .board.zonesAt(points), \
.apply(calls, {preview}), .query(name, args), .commands(words), .help(name); mm, toMm; a failure throws {error, cause, hint}. \
find, summary and drc take mm or \"87.63mm\" (toMm(x) for a read). apply and query take names (U1, U1.3, id:<uuid>) and lengths as whole nm, mm(1.27) or \"1.27mm\". Reads give nm and ids. All changes of a run are one undo step; a throw changes nothing. \
Limits: 5 s of script, 30 s in all. A result over 3 KB comes back with long lists cut.";

pub const PLUGIN: &str = "Plugins: a folder with kelvin-plugin.toml and a JS or Python script. list; scaffold {id} writes a working plugin; test {id or dir, params} runs it on a copy and gives errors, the DRC change and a picture; run applies it (one undo step); reload. \
Python has no sandbox, also in test; a project's Python plugin runs only after the user runs `kelvin plugin trust DIR`.";

pub fn execute_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "code": { "type": "string", "description": "The body of a function; `return` the answer." },
            "preview": { "type": "boolean", "description": "Report the changes and keep none." },
        },
        "required": ["code"],
    })
}

pub fn plugin_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "action": { "enum": ["list", "scaffold", "test", "run", "reload"] },
            "id": { "type": "string" },
            "dir": { "type": "string" },
            "params": { "type": "object" },
            "preview": { "type": "boolean" },
            "board": { "type": "string" },
            "selection": { "type": "array", "items": { "type": "string" } },
            "name": { "type": "string" },
            "description": { "type": "string" },
            "runtime": { "enum": ["js", "python"] },
            "scope": { "enum": ["project", "user"] },
        },
        "required": ["action"],
    })
}

const SYNONYMS: [(&str, &str); 17] = [
    ("board.place_footprint", "add put place part component capacitor resistor decoupling bypass flip bottom back side"),
    ("board.route", "route connect wire trace track pad to pad"),
    ("board.route_diff_pair", "route differential pair usb diff pair length match"),
    ("board.stitch_vias", "stitching stitch via vias ground gnd ring perimeter edge fence plane"),
    ("board.exchange_footprints", "replace swap change update footprint library package"),
    ("zone.fill", "refill fill pour copper zones"),
    ("board.place_tuning_pattern", "length match matching tune tuning skew serpentine meander delay"),
    ("schematic.annotate", "annotate renumber reannotate number references resistors"),
    ("board.update_from_schematic", "sync netlist update pcb from schematic footprints references forward annotate"),
    ("board.repeat_layout", "copy replicate channel layout multichannel repeat sheet"),
    ("field.set", "move text reference value field silkscreen position size"),
    ("wire.add", "wire connect schematic draw"),
    ("item.delete", "delete remove erase item"),
    ("board.add_via", "add via place"),
    ("kelvin.export.fab", "gerber gerbers drill excellon bom cpl position placement fabrication package jlcpcb pcbway manufacturing export"),
    ("kelvin.export.model", "3d model glb"),
    ("kelvin.drc.local", "check drc region touched part new violations after a change"),
];

pub fn docs() -> Vec<Doc> {
    let mut docs = engine_docs();
    docs.extend(kelvin_plugins::reference::docs());
    docs.extend(crate::cli::shell_docs());
    for (name, words) in SYNONYMS {
        if let Some(doc) = docs.iter_mut().find(|doc| doc.name == name) {
            doc.about.push_str(&format!("{} {words}.", crate::ax::KEYWORDS));
        }
    }
    docs
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecuteArgs {
    pub code: String,
    #[serde(default)]
    pub preview: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    List,
    Scaffold,
    Test,
    Run,
    Reload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Where {
    Project,
    User,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginArgs {
    pub action: Action,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub dir: Option<PathBuf>,
    #[serde(default)]
    pub params: Map<String, Value>,
    #[serde(default)]
    pub preview: bool,
    #[serde(default)]
    pub board: Option<PathBuf>,
    #[serde(default)]
    pub selection: Vec<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub runtime: Option<Runtime>,
    #[serde(default)]
    pub scope: Option<Where>,
}

impl PluginArgs {
    fn id(&self) -> Result<&str, AxError> {
        self.id.as_deref().ok_or_else(|| AxError::argument("id", "this action needs the plugin's id", "plugin {action: list} lists the ids"))
    }

    pub fn mode(&self, live: Mode) -> Mode {
        if self.preview { Mode::Preview } else { live }
    }
}

pub fn parse<T: serde::de::DeserializeOwned>(tool: &str, mut args: Value) -> Result<(T, Out), String> {
    let mut out = Out { format: Format::Toon, syntax: Syntax::Mcp };
    out.format = format_of(&mut args).map_err(|error| out.error(&error))?;
    let parsed = crate::ax::parse(tool, args).map_err(|error| out.error(&error))?;
    Ok((parsed, out))
}

#[derive(Serialize)]
struct Failed<'a> {
    error: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    target: &'a str,
    cause: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    hint: &'a str,
    changed: &'static str,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    logs: &'a [String],
}

pub fn failed(failure: &Failure, logs: &[String], out: Out) -> String {
    let failed = Failed { error: &failure.error, target: &failure.target, cause: &failure.cause, hint: &failure.hint, changed: "nothing", logs };
    out.text(&failed, &[])
}

pub fn answer(ran: &Outcome, preview: bool, out: Out) -> Result<String, String> {
    if let Err(failure) = &ran.result {
        return Err(failed(failure, &ran.logs.lines, out));
    }
    let mut report = kelvin_plugins::reply(ran);
    let object = report.as_object_mut().expect("an outcome is an object");
    object.remove("ok");
    if ran.timing.script + ran.timing.engine < SLOW {
        object.remove("ms");
    }
    if !ran.diff.is_empty() {
        object.insert(if preview { "preview" } else { "applied" }.into(), json!(true));
        object.insert("revision".into(), json!(ran.revision));
    }
    Ok(out.text(&report, &[]))
}

fn said(out: Out) -> impl Fn(Failure) -> String {
    move |failure| failed(&failure, &[], out)
}

fn refused(out: Out, error: AxError) -> String {
    out.error(&error)
}

pub fn listing(registry: &Registry, out: Out) -> String {
    out.text(&kelvin_plugins::listing(registry), &[])
}

pub fn scaffold(project: Option<&Path>, args: &PluginArgs, out: Out) -> Result<String, String> {
    let id = args.id().map_err(|error| refused(out, error))?;
    let scope = args.scope.unwrap_or(if project.is_some() { Where::Project } else { Where::User });
    let root = match (scope, project) {
        (Where::Project, Some(project)) => kelvin_plugins::project_plugins(project),
        (Where::Project, None) => return Err(refused(out, AxError::new(Fault::NoDesign, Some("scope"), "no project is open", "open one first, or pass scope: user"))),
        (Where::User, _) => kelvin_plugins::user_plugins(),
    };
    let runtime = args.runtime.unwrap_or_default();
    let made = kelvin_plugins::scaffold(&root, id, args.name.as_deref(), args.description.as_deref().unwrap_or_default(), runtime).map_err(said(out))?;
    let entry = made.dir.join(made.files[1]);
    let mut next = vec![
        format!("overwrite {} (and kelvin-plugin.toml for a description)", entry.display()),
        format!("plugin {{action: test, id: {id}, params: {{refs: \"R*\"}}}} checks it on a copy of the board"),
        format!("plugin {{action: run, id: {id}, params: {{...}}}} applies it"),
    ];
    if runtime == Runtime::Python && scope_of(&made.dir) == Scope::Project {
        next.insert(1, format!("the user reads it and runs `kelvin plugin trust {}`; until then test and run refuse it", made.dir.display()));
    }
    let content: Map<String, Value> = made.files.iter().take(2).filter_map(|name| Some(((*name).to_string(), json!(std::fs::read_to_string(made.dir.join(name)).ok()?)))).collect();
    Ok(out.text(&json!({ "dir": made.dir.display().to_string(), "files": made.files, "content": content, "next": next }), &[]))
}

pub fn runnable(registry: &Registry, args: &PluginArgs, out: Out) -> Result<Plugin, String> {
    let found = match &args.dir {
        Some(dir) => registry
            .plugins()
            .into_iter()
            .find(|plugin| plugin.dir == *dir)
            .ok_or_else(|| refused(out, AxError::argument("dir", "no installed plugin is in this folder", "the app runs and tests installed plugins; the kelvin command line tests any folder")))?,
        None => registry.get(args.id().map_err(|error| refused(out, error))?).map_err(said(out))?,
    };
    if !found.manifest.mounts.contains(&Mount::Mcp) {
        return Err(refused(out, AxError::new(Fault::Refused, Some(&found.manifest.id), "the plugin does not mount mcp", "add \"mcp\" to mounts in its kelvin-plugin.toml")));
    }
    Ok(found.clone())
}

pub fn callable(registry: &Registry) -> Vec<Plugin> {
    registry.plugins().into_iter().filter(|plugin| plugin.manifest.mounts.contains(&Mount::Mcp)).cloned().collect()
}

pub fn tested(registry: &Registry, args: &PluginArgs, out: Out) -> Result<Plugin, String> {
    match &args.dir {
        Some(dir) => Plugin::load(dir, scope_of(dir)).map_err(said(out)),
        None => Ok(registry.get(args.id().map_err(|error| refused(out, error))?).map_err(said(out))?.clone()),
    }
}

pub fn open_design(engine: Option<&Engine>, out: Out) -> Result<(PathBuf, bool), String> {
    let missing = |cause: &str| refused(out, AxError::new(Fault::NoDesign, Some("board"), cause, "open a design, or pass board"));
    let engine = engine.ok_or_else(|| missing("no design is open"))?;
    let design = engine.design();
    let documents = design.documents();
    let doc = documents.iter().find(|doc| matches!(doc, DocId::Board)).or_else(|| documents.iter().find(|doc| matches!(doc, DocId::Screen(_))));
    let doc = doc.ok_or_else(|| missing("the open design has no board and no schematic"))?;
    Ok((design.file(*doc).to_path_buf(), !engine.modified().is_empty()))
}

pub fn test(runner: &mut Runner, found: &Plugin, board: &Path, unsaved: bool, args: &PluginArgs, out: Out) -> Result<Reply, String> {
    let tested = plugin::test(runner, found, board, &args.params, &args.selection).map_err(said(out))?;
    let mut report = tested.report;
    if unsaved {
        report["note"] = json!("the open design has unsaved changes; the test used the files on disk");
    }
    if tested.png.is_some() {
        report["picture"] = json!("before | after, attached");
    }
    Ok(Reply { text: out.text(&report, &[]), images: tested.png.into_iter().collect() })
}

#[derive(Default)]
pub struct Plugins {
    pub runner: Runner,
    known: Option<(Option<PathBuf>, Registry)>,
}

impl Plugins {
    pub fn refresh(&mut self, project: Option<PathBuf>) -> &Registry {
        if self.known.as_ref().is_none_or(|(known, _)| *known != project) {
            let registry = Registry::new(project.as_deref());
            self.known = Some((project, registry));
        }
        let (_, registry) = self.known.as_mut().expect("the registry was made above");
        registry.refresh();
        self.runner.python.keep_only(registry.plugins().iter().map(|plugin| plugin.dir.as_path()));
        registry
    }
}

fn project_folder(engine: Option<&Engine>) -> Option<PathBuf> {
    engine.map(|engine| engine.design().dir.clone()).filter(|dir| !dir.as_os_str().is_empty())
}

pub fn execute(plugins: &mut Plugins, engine: Option<&mut Engine>, args: Value) -> Result<Reply, String> {
    let (args, out): (ExecuteArgs, Out) = parse("execute", args)?;
    let callable = callable(plugins.refresh(project_folder(engine.as_deref())));
    let engine = engine.ok_or_else(|| refused(out, AxError::new(Fault::NoDesign, None, "no design is open", "pass path in the same call: do {path: \"board.kicad_pro\", code}")))?;
    let mut script = Script::agent(args.code);
    script.callable = callable;
    script.external = true;
    script.limits = Limits::agent();
    let ran = kelvin_plugins::run(engine, script, if args.preview { Mode::Preview } else { Mode::Apply });
    let images = ran.outputs.picture.iter().filter(|_| ran.outputs.asked_to_show).cloned().collect();
    answer(&ran, args.preview, out).map(|text| Reply { text, images })
}

pub fn plugin(plugins: &mut Plugins, mut engine: Option<&mut Engine>, args: Value) -> Result<Reply, String> {
    let (args, out): (PluginArgs, Out) = parse("plugin", args)?;
    let project = project_folder(engine.as_deref());
    let text = |text: String| Reply { text, images: Vec::new() };
    match args.action {
        Action::List | Action::Reload => Ok(text(listing(plugins.refresh(project), out))),
        Action::Scaffold => {
            let made = scaffold(project.as_deref(), &args, out)?;
            plugins.refresh(project);
            Ok(text(made))
        }
        Action::Test => {
            let found = tested(plugins.refresh(project), &args, out)?;
            let (board, unsaved) = match &args.board {
                Some(board) => (board.clone(), false),
                None => open_design(engine.as_deref(), out)?,
            };
            test(&mut plugins.runner, &found, &board, unsaved, &args, out)
        }
        Action::Run => {
            let registry = plugins.refresh(project);
            let (found, callable) = (runnable(registry, &args, out)?, callable(registry));
            let engine = engine.as_deref_mut().ok_or_else(|| refused(out, AxError::new(Fault::NoDesign, None, "no design is open", "pass path in the same call: do {path: \"board.kicad_pro\", code}")))?;
            let invocation = Invocation { params: &args.params, selection: &args.selection, callable, mode: args.mode(Mode::Apply), limits: None, external: kelvin_plugins::asks_to_open(&args.params) };
            let ran = plugins.runner.run(engine, &found, invocation).map_err(said(out))?;
            answer(&ran, args.preview, out).map(text)
        }
    }
}

#[cfg(test)]
mod tests {
    use kelvin_engine::ax::search;
    use kelvin_plugins::{Outcome, REPLY_RESULT_BYTES};
    use serde_json::{Value, json};

    use super::{answer, docs};
    use crate::ax::{Format, Out, Syntax};

    #[test]
    fn an_execute_reply_cuts_a_large_result_to_the_budget_it_names() {
        let refs: Vec<Value> = (0..40_000).map(|n| json!(format!("R{n}"))).collect();
        let result = json!({ "count": 40_000, "refs": refs });
        let bytes = result.to_string().len();
        let ran = Outcome { result: Ok(Some(result)), logs: Default::default(), diff: Default::default(), revision: 0, parked: None, timing: Default::default(), outputs: Default::default() };
        let text = answer(&ran, false, Out { format: Format::Json, syntax: Syntax::Mcp }).unwrap();
        let reply: Value = serde_json::from_str(&text).unwrap();
        assert!(reply["result"].to_string().len() <= REPLY_RESULT_BYTES, "{text}");
        assert_eq!((&reply["result_bytes"], &reply["result"]["count"]), (&json!(bytes), &json!(40_000)));
        assert!(reply.get("result_start").is_none() && reply.get("ok").is_none(), "{text}");
        assert!(super::EXECUTE.contains("over 3 KB"));
    }

    #[test]
    fn search_covers_the_engine_the_script_api_and_the_shell() {
        let docs = docs();
        let first = |words: &str| search(&docs, words, 8).1.iter().map(|doc| doc.name.clone()).collect::<Vec<_>>();
        assert_eq!(first("kelvin.board.stitchPlan")[0], "kelvin.board.stitchPlan");
        assert_eq!(first("stitchPlan")[0], "kelvin.board.stitchPlan");
        assert!(first("export").iter().any(|name| name.starts_with("kelvin.export")), "{:?}", first("export"));
        assert_eq!(first("kelvin pcb export gerbers")[0], "kelvin pcb export gerbers");
        assert_eq!(first("item.move")[0], "item.move");
        for via in ["edit", "query", "execute", "shell"] {
            assert!(docs.iter().any(|doc| doc.via == via), "{via}");
        }
    }
}
