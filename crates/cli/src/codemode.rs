use std::path::{Path, PathBuf};

use kelvin_engine::ax::{AxError, Doc, Fault};
use kelvin_engine::core::{DocId, Engine};
use kelvin_plugins::{Failure, Invocation, Limits, Mode, Mount, Outcome, Plugin, Registry, Runner, Runtime, Scope, Script, scope_of};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::ax::{Format, Out, Reply, Syntax, format_of};
use crate::plugin;

pub const TESTS_AT_ONCE: usize = 2;

pub const EXECUTE: &str = "Runs JavaScript on the open design and returns what the script returns. \
Do a whole task in one script: read, apply, check (.drc.local), return a short answer. \
API (`search` finds more): kelvin.find({kind, ref, value, net, layer, near, radius, box, fields}), .summary(of?), .drc.local({near | box | parts}), \
.drc(), .erc(), .footprints(\"R*\"), .footprint(ref), .pads(refs), .symbols(), .layers(), .items({kind, box}), .properties(id), .board.outline(), .board.zonesAt(points), \
.apply(calls, {preview}), .query(name, args), .commands(words), .help(name); mm, toMm; a failure throws {error, cause, hint}. \
find, summary and drc take mm or \"87.63mm\" (toMm(x) for a read). apply and query take names (U1, U1.3, id:<uuid>) and lengths as whole nm, mm(1.27) or \"1.27mm\". Reads give nm and ids. All changes of a run are one undo step; a throw changes nothing. \
Limits: 5 s of script, 30 s in all. A result over 3 KB comes back with long lists cut.";

pub const PLUGIN: &str = "Plugins: a folder with kelvin-plugin.toml and a JS or Python script. list: plugins and their params. scaffold {id}: writes a working plugin. \
test {id or dir, params}: runs it on a copy; gives errors, the DRC change and a before/after picture. run: on the open design, one undo step. reload: rereads changed plugins. \
Python has no sandbox, also in test; a project's Python plugin runs only after the user runs `kelvin plugin trust DIR`.";

pub fn execute_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "code": { "type": "string", "description": "The body of an async function; `return` the answer." },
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

pub fn docs() -> Vec<Doc> {
    kelvin_plugins::reference::docs()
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

const REPLY_RESULT_BYTES: usize = 3000;
const LONGEST_TEXT: usize = 160;

fn cut(value: &Value, keep: usize) -> Value {
    match value {
        Value::Array(items) if items.len() <= 4 && items.iter().all(Value::is_number) => value.clone(),
        Value::Array(items) if items.len() > keep => {
            let mut kept: Vec<Value> = items[..keep].iter().map(|item| cut(item, keep)).collect();
            kept.push(json!(format!("+{} more of {}", items.len() - keep, items.len())));
            Value::Array(kept)
        }
        Value::Array(items) => Value::Array(items.iter().map(|item| cut(item, keep)).collect()),
        Value::Object(fields) => Value::Object(fields.iter().map(|(key, field)| (key.clone(), cut(field, keep))).collect()),
        Value::String(text) if text.len() > LONGEST_TEXT => {
            let mut end = LONGEST_TEXT;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            json!(format!("{}... (+{} chars)", &text[..end], text.len() - end))
        }
        other => other.clone(),
    }
}

fn shortened(object: &mut Map<String, Value>, result: &Value) {
    let bytes = result.to_string().len();
    if bytes <= REPLY_RESULT_BYTES {
        return;
    }
    let fits = |value: &Value| value.to_string().len() <= REPLY_RESULT_BYTES;
    let compacted = [20, 10, 5, 3, 1].into_iter().map(|keep| cut(result, keep)).find(fits);
    object.remove("result_start");
    object.insert("result_bytes".into(), json!(bytes));
    match compacted {
        Some(compacted) => {
            object.insert("result".into(), compacted);
            object.insert("hint".into(), json!("long lists and texts are cut; filter or count in the script for the rest"));
        }
        None => {
            object.remove("result");
            object.insert("hint".into(), json!("the result is too large to show; filter, slice or count it in the script and return less"));
        }
    }
}

pub fn answer(ran: &Outcome, preview: bool, out: Out) -> Result<String, String> {
    if let Err(failure) = &ran.result {
        return Err(failed(failure, &ran.logs.lines, out));
    }
    let mut report = kelvin_plugins::outcome(ran);
    let object = report.as_object_mut().expect("an outcome is an object");
    object.remove("ok");
    if let Ok(Some(result)) = &ran.result {
        shortened(object, result);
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
        format!("edit {} and kelvin-plugin.toml", entry.display()),
        format!("plugin {{action: test, id: {id}, params: {{refs: \"R*\", grid_mm: 1.27}}}} checks it on a copy of the board"),
        format!("plugin {{action: run, id: {id}, params: {{...}}}} applies it"),
    ];
    if runtime == Runtime::Python && scope_of(&made.dir) == Scope::Project {
        next.insert(1, format!("the user reads it and runs `kelvin plugin trust {}`; until then test and run refuse it", made.dir.display()));
    }
    Ok(out.text(&json!({ "dir": made.dir.display().to_string(), "files": made.files, "next": next }), &[]))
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
    let engine = engine.ok_or_else(|| refused(out, AxError::new(Fault::NoDesign, None, "no design is open", "open {path: \"board.kicad_pro\"} opens one")))?;
    let mut script = Script::agent(args.code);
    script.callable = callable;
    script.external = true;
    script.limits = Limits::agent();
    let ran = kelvin_plugins::run(engine, script, if args.preview { Mode::Preview } else { Mode::Apply });
    answer(&ran, args.preview, out).map(|text| Reply { text, images: Vec::new() })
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
            let engine = engine.as_deref_mut().ok_or_else(|| refused(out, AxError::new(Fault::NoDesign, None, "no design is open", "open {path: \"board.kicad_pro\"} opens one")))?;
            let invocation = Invocation { params: &args.params, selection: &args.selection, callable, mode: args.mode(Mode::Apply), limits: None, external: kelvin_plugins::asks_to_open(&args.params) };
            let ran = plugins.runner.run(engine, &found, invocation).map_err(said(out))?;
            answer(&ran, args.preview, out).map(text)
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, json};

    use super::{REPLY_RESULT_BYTES, shortened};

    #[test]
    fn a_large_result_comes_back_compacted_in_the_reply() {
        let parts: Vec<_> = (0..400).map(|n| json!({ "ref": format!("R{n}"), "at": [n as f64 * 1.27, 2.54] })).collect();
        let result = json!({ "count": 400, "parts": parts });
        let mut object = Map::new();
        object.insert("result".into(), result.clone());
        shortened(&mut object, &result);
        assert!(serde_json::to_string(&object).unwrap().len() <= REPLY_RESULT_BYTES + 200, "{object:?}");
        assert_eq!(object["result_bytes"], json!(result.to_string().len()));
        assert_eq!(object["result"]["count"], json!(400));
        let shown = object["result"]["parts"].as_array().unwrap();
        assert_eq!(shown[0], json!({ "ref": "R0", "at": [0.0, 2.54] }));
        assert_eq!(shown.last().unwrap(), &json!(format!("+{} more of 400", 400 - (shown.len() - 1))));
        let small = json!({ "count": 3, "refs": ["R1", "R2", "R3"] });
        let mut kept = Map::new();
        kept.insert("result".into(), small.clone());
        shortened(&mut kept, &small);
        assert_eq!(kept.get("result"), Some(&small));
        assert!(kept.get("hint").is_none());
    }

    #[test]
    fn a_compacted_result_keeps_its_points_and_boxes_whole() {
        let zones: Vec<_> = (0..200).map(|n| json!({ "net": format!("N{n}"), "box": [n, n + 1, n + 2, n + 3], "at": [n, n] })).collect();
        let result = json!({ "zones": zones });
        let mut object = Map::new();
        object.insert("result".into(), result.clone());
        shortened(&mut object, &result);
        let shown = object["result"]["zones"].as_array().unwrap();
        assert!(shown.len() < 200, "{object:?}");
        assert_eq!(shown[0], json!({ "net": "N0", "box": [0, 1, 2, 3], "at": [0, 0] }));
    }
}
