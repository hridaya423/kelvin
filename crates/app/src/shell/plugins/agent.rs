use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use kelvin_engine::core::{DocId, Engine};
use kelvin_plugins::{Failure, Invocation, Mode, Mount, Outcome, Registry, Runner, Runtime, Script};
use serde_json::{Map, Value, json};

use super::super::State;
use super::run::Origin;

pub(super) fn refused(cause: &str, ran: &Outcome) -> String {
    let mut text = format!("{cause}\nNothing changed.");
    if !ran.logs.lines.is_empty() {
        text.push_str("\nlogs:\n");
        text.push_str(&ran.logs.lines.join("\n"));
    }
    text
}

pub(in crate::shell) struct Testing {
    done: Receiver<Result<Value, String>>,
    reply: Sender<Result<Value, String>>,
}

fn open_design(engine: &Engine) -> Result<PathBuf, String> {
    let design = engine.design();
    let documents = design.documents();
    let doc = documents.iter().find(|doc| matches!(doc, DocId::Board)).or_else(|| documents.iter().find(|doc| matches!(doc, DocId::Screen(_))));
    let doc = doc.ok_or("the open design has no board and no schematic; pass board")?;
    Ok(design.file(*doc).to_path_buf())
}

fn tested(dir: PathBuf, board: PathBuf, params: Map<String, Value>, selection: Vec<String>) -> Result<Value, String> {
    let tested = kelvin_cli::plugin::test(&mut Runner::default(), &dir, &board, &params, &selection).map_err(|failure| failure.to_string())?;
    let mut report = tested.report;
    if let Some(png) = tested.png {
        let path = std::env::temp_dir().join(format!("kelvin-plugin-test-{}.png", std::process::id()));
        std::fs::write(&path, png).map_err(|error| format!("{}: {error}", path.display()))?;
        report["strip"] = json!(path.display().to_string());
    }
    Ok(report)
}

impl State {
    pub(in crate::shell) fn plugin_agent_call(&mut self, session: u64, tool: &str, args: &Value, reply: Sender<Result<Value, String>>) {
        let author = self.agents.sessions.iter().find(|s| s.0 == session).map_or_else(|| "Agent".into(), |s| s.1.clone());
        if let Err(message) = self.plugin_agent_tool(session, author, tool, args, &reply) {
            let _ = reply.send(Err(message));
        }
    }

    fn plugin_agent_tool(&mut self, session: u64, author: String, tool: &str, args: &Value, reply: &Sender<Result<Value, String>>) -> Result<(), String> {
        let said = |failure: Failure| failure.to_string();
        let text = |key: &str| args[key].as_str();
        let params: Map<String, Value> = match &args["params"] {
            Value::Null => Map::new(),
            Value::Object(params) => params.clone(),
            _ => return Err("argument `params`: expected an object of name: value".to_string()),
        };
        let mut selection: Vec<String> = args["selection"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        if selection.is_empty() {
            selection = self.selected_references();
        }
        let preview = args["preview"].as_bool().unwrap_or(false);
        let project = self.native.project.clone();
        let current = || -> Registry { Registry::new(project.as_deref()) };
        let action = if tool == "execute" { "execute" } else { text("action").ok_or("argument `action`: expected list, scaffold, test, run or reload")? };
        let id = || text("id").ok_or_else(|| format!("argument `id`: {action} needs the plugin's id"));
        let folder = || -> Result<PathBuf, String> {
            match text("dir") {
                Some(dir) => Ok(PathBuf::from(dir)),
                None => Ok(current().get(id()?).map_err(said)?.dir.clone()),
            }
        };
        let busy = || match (self.native.running(), self.agents.pending.is_some()) {
            (true, _) => Err("another script runs; try again when it ends".to_string()),
            (_, true) => Err("another proposal waits for review".to_string()),
            _ => Ok(()),
        };
        match action {
            "execute" => {
                busy()?;
                let code = text("code").ok_or("argument `code`: expected a string")?;
                let mut script = Script::agent(code);
                script.author = kelvin_engine::core::Author::Agent { name: author.clone() };
                script.callable = self.native.callable();
                script.selection = selection;
                self.finish_edit();
                let engine = self.engine.as_mut().ok_or("the app has no project open")?;
                let run = kelvin_plugins::Session::start(engine, script, if preview { Mode::Preview } else { Mode::Park });
                self.run_session(run, Origin::Agent { session, reply: reply.clone() }, "Agent script".to_string(), author);
            }
            "run" => {
                busy()?;
                let registry = current();
                let plugin = match text("dir") {
                    Some(dir) => registry.plugins().into_iter().find(|plugin| plugin.dir == PathBuf::from(dir)).ok_or("argument `dir`: no installed plugin is in this folder")?,
                    None => registry.get(id()?).map_err(said)?,
                }
                .clone();
                if !plugin.manifest.mounts.contains(&Mount::Mcp) {
                    return Err(format!("{} does not mount mcp; add \"mcp\" to mounts in its manifest", plugin.manifest.id));
                }
                let callable = self.native.callable();
                self.finish_edit();
                let engine = self.engine.as_mut().ok_or("the app has no project open")?;
                let invocation = Invocation { params: &params, selection: &selection, callable, mode: if preview { Mode::Preview } else { Mode::Park }, limits: None };
                let run = self.native.runner.start(engine, &plugin, invocation).map_err(said)?;
                let name = plugin.manifest.name.clone();
                self.run_session(run, Origin::Agent { session, reply: reply.clone() }, name.clone(), name);
            }
            "list" | "reload" => {
                let registry = current();
                let out = kelvin_plugins::listing(&registry);
                self.native.adopt(super::watch::Found::of(&registry, Vec::new(), Vec::new()));
                let _ = reply.send(Ok(out));
            }
            "scaffold" => {
                let scope = text("scope").unwrap_or(if project.is_some() { "project" } else { "user" });
                let root = match (scope, &project) {
                    ("project", Some(project)) => kelvin_plugins::project_plugins(project),
                    ("project", None) => return Err("no project is open; pass scope \"user\"".to_string()),
                    _ => kelvin_plugins::user_plugins(),
                };
                let runtime = if text("runtime") == Some("python") { Runtime::Python } else { Runtime::Js };
                let made = kelvin_plugins::scaffold(&root, id()?, text("name"), text("description").unwrap_or_default(), runtime).map_err(said)?;
                let registry = current();
                self.native.adopt(super::watch::Found::of(&registry, vec![id()?.to_string()], Vec::new()));
                let _ = reply.send(Ok(json!({ "dir": made.dir.display().to_string(), "files": made.files })));
            }
            "test" => {
                let dir = folder()?;
                let engine = self.engine.as_ref().ok_or("the app has no project open")?;
                let board = match text("board") {
                    Some(board) => PathBuf::from(board),
                    None => open_design(engine)?,
                };
                let (send, done) = channel();
                let wake = self.waker.clone();
                std::thread::Builder::new()
                    .name("kelvin-plugin-test".into())
                    .spawn(move || {
                        let _ = send.send(tested(dir, board, params, selection));
                        if let Some(wake) = wake {
                            wake();
                        }
                    })
                    .map_err(|error| error.to_string())?;
                self.native.tests.push(Testing { done, reply: reply.clone() });
            }
            other => return Err(format!("argument `action`: {other:?} is not list, scaffold, test, run or reload")),
        }
        Ok(())
    }

    pub(in crate::shell) fn cancel_agent_run(&mut self, session: u64) {
        if self.native.run.as_ref().is_some_and(|run| matches!(run.origin, Origin::Agent { session: by, .. } if by == session)) {
            self.cancel_plugin_run();
        }
    }

    pub(super) fn take_plugin_tests(&mut self) -> bool {
        let before = self.native.tests.len();
        self.native.tests.retain(|test| match test.done.try_recv() {
            Ok(result) => {
                let _ = test.reply.send(result);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                let _ = test.reply.send(Err("the test stopped without a result".to_string()));
                false
            }
        });
        before != self.native.tests.len()
    }
}
