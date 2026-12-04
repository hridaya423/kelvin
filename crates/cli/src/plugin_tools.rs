use std::path::{Path, PathBuf};

use kelvin_engine::core::{DocId, Engine};
use kelvin_plugins::{Failure, Invocation, Mode, Mount, Outcome, Plugin, Registry, Runner, Runtime, Script};
use serde_json::{Map, Value, json};

use crate::mcp::{Tool, ToolOutput};
use kelvin_cli::plugin;
use crate::session::Session;

#[derive(Default)]
pub struct State {
    runner: Runner,
    registry: Option<(Option<PathBuf>, Registry)>,
}

const EXECUTE: &str = "Runs JavaScript in a sandbox against the open design. The code is the body of an async function: `return` what you want to see, and filter in the script so that only the answer comes back. \
Globals: kelvin.summary(), .footprints(\"R*,C3\"), .footprint(\"U1\"), .symbols(), .nets(), .items({kind:\"via\"}), .properties(id), .board.outline(), .drc(), .erc(), \
.apply([{command, args}], {preview}), .attempt(fn), .commands(\"words\"), .help(name), .query(name, args), .plugins(), .plugin(id, params); mm(v) and toMm(v). \
Lengths are integers in nanometres. All changes of one run are one undo step; a script that throws changes nothing. preview: true returns the changes and keeps none.";

const PLUGIN: &str = "Kelvin plugins: a folder with kelvin-plugin.toml and a script. list: installed plugins. scaffold (id): writes a working plugin to edit, with the API types. \
test (id or dir): runs it on a copy of the board and returns errors, the DRC change and a before/after picture. run (id, params): runs it on the open design. reload: reads changed plugins again (list, test and run do this too).";

pub fn tools() -> Vec<Tool<Session>> {
    vec![
        Tool {
            name: "execute".to_string(),
            description: EXECUTE.to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "code": { "type": "string" },
                    "preview": { "type": "boolean", "description": "Return the changes without keeping them." },
                },
                "required": ["code"],
                "additionalProperties": false,
            }),
            call: execute,
        },
        Tool {
            name: "plugin".to_string(),
            description: PLUGIN.to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "scaffold", "test", "run", "reload"] },
                    "id": { "type": "string" },
                    "dir": { "type": "string", "description": "A plugin folder, instead of an id." },
                    "params": { "type": "object" },
                    "preview": { "type": "boolean" },
                    "board": { "type": "string", "description": "test: the .kicad_pcb or .kicad_sch to copy. Default: the open board." },
                    "selection": { "type": "array", "items": { "type": "string" }, "description": "References that \"@selection\" stands for." },
                    "name": { "type": "string" },
                    "description": { "type": "string" },
                    "runtime": { "type": "string", "enum": ["js", "python"] },
                    "scope": { "type": "string", "enum": ["project", "user"], "description": "scaffold: where. Default: the open project, else the user folder." },
                },
                "required": ["action"],
                "additionalProperties": false,
            }),
            call: plugin_tool,
        },
    ]
}

fn project_folder(engine: Option<&Engine>) -> Option<PathBuf> {
    engine.map(|engine| engine.design().dir.clone()).filter(|dir| !dir.as_os_str().is_empty())
}

fn registry<'s>(state: &'s mut Option<(Option<PathBuf>, Registry)>, project: Option<PathBuf>) -> &'s mut Registry {
    if state.as_ref().is_none_or(|(known, _)| *known != project) {
        *state = None;
    }
    let (_, registry) = state.get_or_insert_with(|| {
        let registry = Registry::new(project.as_deref());
        (project, registry)
    });
    registry
}

fn callable(registry: &Registry) -> Vec<Plugin> {
    registry.plugins().into_iter().filter(|plugin| plugin.manifest.mounts.contains(&Mount::Mcp)).cloned().collect()
}

fn said(failure: Failure) -> String {
    failure.to_string()
}

fn answer(ran: &Outcome, preview: bool) -> Result<ToolOutput, String> {
    if let Err(failure) = &ran.result {
        let mut text = format!("{failure}\nNothing changed.");
        if !ran.logs.lines.is_empty() {
            text.push_str("\nlogs:\n");
            text.push_str(&ran.logs.lines.join("\n"));
        }
        return Err(text);
    }
    let mut out = kelvin_plugins::outcome(ran);
    let object = out.as_object_mut().expect("an outcome is an object");
    object.remove("ok");
    if !ran.diff.is_empty() {
        out[if preview { "preview" } else { "applied" }] = json!(true);
        out["revision"] = json!(ran.revision);
    }
    Ok(ToolOutput::json(out))
}

fn execute(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    let code = args["code"].as_str().ok_or("argument `code`: expected a string")?;
    let preview = args["preview"].as_bool().unwrap_or(false);
    let project = project_folder(session.engine.as_ref());
    let plugins = {
        let registry = registry(&mut session.codemode.registry, project);
        registry.refresh();
        callable(registry)
    };
    let engine = session.engine.as_mut().ok_or("no project is open; call open first")?;
    let mut script = Script::agent(code);
    script.callable = plugins;
    let ran = kelvin_plugins::run(engine, script, if preview { Mode::Preview } else { Mode::Apply });
    answer(&ran, preview)
}

fn plugin_tool(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    let action = args["action"].as_str().ok_or("argument `action`: expected list, scaffold, test, run or reload")?;
    let project = project_folder(session.engine.as_ref());
    let Session { engine, codemode } = session;
    let registry = registry(&mut codemode.registry, project.clone());
    let changes = registry.refresh();
    for gone in &changes.removed {
        if let Ok(plugin) = registry.get(gone) {
            codemode.runner.python.stop(&plugin.dir);
        }
    }
    let text = |key: &str| args[key].as_str();
    let id = || text("id").ok_or_else(|| format!("argument `id`: {action} needs the plugin's id"));
    let folder = |registry: &Registry| -> Result<PathBuf, String> {
        match text("dir") {
            Some(dir) => Ok(Path::new(dir).to_path_buf()),
            None => Ok(registry.get(id()?).map_err(said)?.dir.clone()),
        }
    };
    let params: Map<String, Value> = match &args["params"] {
        Value::Null => Map::new(),
        Value::Object(params) => params.clone(),
        _ => return Err("argument `params`: expected an object of name: value".to_string()),
    };
    let selection: Vec<String> = args["selection"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    match action {
        "list" => Ok(ToolOutput::json(kelvin_plugins::listing(registry))),
        "reload" => {
            let mut out = kelvin_plugins::listing(registry);
            out["loaded"] = json!(changes.loaded);
            out["removed"] = json!(changes.removed);
            Ok(ToolOutput::json(out))
        }
        "scaffold" => {
            let scope = text("scope").unwrap_or(if project.is_some() { "project" } else { "user" });
            let root = match (scope, &project) {
                ("project", Some(project)) => kelvin_plugins::project_plugins(project),
                ("project", None) => return Err("no project is open; call open first, or pass scope \"user\"".to_string()),
                _ => kelvin_plugins::user_plugins(),
            };
            let runtime = if text("runtime") == Some("python") { Runtime::Python } else { Runtime::Js };
            let made = kelvin_plugins::scaffold(&root, id()?, text("name"), text("description").unwrap_or_default(), runtime).map_err(said)?;
            registry.refresh();
            Ok(ToolOutput::json(json!({
                "dir": made.dir.display().to_string(),
                "files": made.files,
                "next": ["edit the entry script and kelvin-plugin.toml", "plugin {action: \"test\", id, params} to check it on a copy of the board", "plugin {action: \"run\", id, params} to apply it"],
            })))
        }
        "test" => {
            let dir = folder(registry)?;
            let board = match text("board") {
                Some(board) => PathBuf::from(board),
                None => open_design(engine.as_ref())?,
            };
            let tested = plugin::test(&mut codemode.runner, &dir, &board, &params, &selection).map_err(said)?;
            let mut report = tested.report;
            if engine.as_ref().is_some_and(|engine| !engine.modified().is_empty()) {
                report["note"] = json!("the open design has unsaved changes; the test used the files on disk");
            }
            Ok(ToolOutput { structured: Some(report), images: tested.png.into_iter().collect() })
        }
        "run" => {
            let found = match text("dir") {
                Some(dir) => registry.plugins().into_iter().find(|plugin| plugin.dir == Path::new(dir)).ok_or("argument `dir`: no installed plugin is in this folder; test takes any folder")?,
                None => registry.get(id()?).map_err(said)?,
            };
            if !found.manifest.mounts.contains(&Mount::Mcp) {
                return Err(format!("{} does not mount mcp; add \"mcp\" to mounts in its manifest", found.manifest.id));
            }
            let found = found.clone();
            let preview = args["preview"].as_bool().unwrap_or(false);
            let plugins = callable(registry);
            let engine = engine.as_mut().ok_or("no project is open; call open first")?;
            let invocation = Invocation { params: &params, selection: &selection, callable: plugins, mode: if preview { Mode::Preview } else { Mode::Apply }, limits: None };
            let ran = codemode.runner.run(engine, &found, invocation).map_err(said)?;
            answer(&ran, preview)
        }
        other => Err(format!("argument `action`: {other:?} is not list, scaffold, test, run or reload")),
    }
}

fn open_design(engine: Option<&Engine>) -> Result<PathBuf, String> {
    let engine = engine.ok_or("no project is open; call open first, or pass board")?;
    let design = engine.design();
    let doc = design.documents().into_iter().find(|doc| matches!(doc, DocId::Board)).or_else(|| design.documents().into_iter().find(|doc| matches!(doc, DocId::Screen(_))));
    let doc = doc.ok_or("the open design has no board and no schematic; pass board")?;
    Ok(design.file(doc).to_path_buf())
}
