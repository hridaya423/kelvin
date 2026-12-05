use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::PathBuf;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use kelvin_cli::ax::{Out, Reply, Started, Syntax, TOOLS, Views, base64, format_of};
use kelvin_engine::ax::{self as facade, AxError, Doc, Edited, Fault, batch_error, engine_docs};
use kelvin_engine::core::{Applied, Author, COMMANDS, Call, DocId, Editor, Engine, QUERIES, Transaction, describe};
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_render::{Emphasis, Handle};
use rune::Waker;
use serde_json::{Value, json};

use super::model::{AgentSession, Proposal};
use super::plugins::Change;
use super::sheets::box_of;
use super::{BoardChange, SHEET, State, View};
use crate::theme::schematic::sheet_colors;

pub const DEFAULT_PORT: u16 = 47913;
const SUMMARY_COMMANDS: usize = 4;
const OTHER_PROJECT: &str = "the user opened another project; the call did not finish on it, so run it again";

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectKey {
    pub dir: std::path::PathBuf,
    pub nonce: u64,
}

pub struct Pending {
    pub project: Option<ProjectKey>,
    pub session: u64,
    pub asked: Vec<Call>,
    pub author: String,
    pub revision: u64,
    pub change: Change,
    pub changed: HashSet<Kiid>,
    pub bounds: Option<(V2, V2)>,
    pub was: Option<Option<(V2, V2)>>,
    pub named: Option<Out>,
    pub reply: Option<Sender<Result<Value, String>>>,
}

#[derive(Default)]
pub struct Agents {
    pub events: Option<Receiver<Event>>,
    pub sessions: Vec<(u64, String, f64)>,
    pub port: Option<u16>,
    pub ghost: Option<super::ghost_diff::Ghost>,
    pub(super) ghost_job: Option<GhostJob>,
    pub(super) proposing: Option<Proposing>,
    ghost_for: Option<u64>,
    pub pending: Option<Pending>,
    views: Views,
    docs: Vec<Doc>,
    running: Option<JoinHandle<Views>>,
    queued: VecDeque<Event>,
    project: Arc<Mutex<u64>>,
    named: Vec<String>,
    pub(super) wake_window: Option<Waker>,
    denied: Vec<u64>,
    stopped_runs: Vec<String>,
}

pub(super) struct Proposing {
    session: u64,
    calls: Vec<Call>,
    asked: Option<Vec<Call>>,
    named: Option<Out>,
    reply: Sender<Result<Value, String>>,
    revision: u64,
    preview: JoinHandle<Result<(kelvin_engine::core::Diff, HashSet<Kiid>), kelvin_engine::core::BatchError>>,
}

pub(super) struct GhostJob {
    revision: u64,
    frame: bool,
    handle: JoinHandle<Option<super::ghost_diff::Ghost>>,
}

pub enum Event {
    Connected { session: u64, name: String, run: Option<String> },
    Call { session: u64, tool: String, args: Value, reply: Sender<Result<Value, String>> },
    Disconnected { session: u64 },
}

impl Event {
    fn session(&self) -> Option<u64> {
        match self {
            Event::Connected { .. } => None,
            Event::Call { session, .. } | Event::Disconnected { session } => Some(*session),
        }
    }
}

impl Agents {
    pub(crate) fn serves(&self, event: &Event) -> bool {
        event.session().is_some_and(|session| self.sessions.iter().any(|known| known.0 == session))
    }

    pub(crate) fn denies(&self, event: &Event) -> bool {
        match event {
            Event::Connected { run: Some(run), .. } => self.stopped_runs.contains(run),
            _ => event.session().is_some_and(|session| self.denied.contains(&session)),
        }
    }

    pub(crate) fn deny(&mut self, run: &str, sessions: &[u64]) {
        self.stopped_runs.push(run.to_owned());
        self.denied.extend(sessions);
        self.sessions.retain(|known| !sessions.contains(&known.0));
    }

    pub(crate) fn turn_away(&mut self, event: Event) {
        match event {
            Event::Connected { session, .. } => self.denied.push(session),
            Event::Call { reply, .. } => {
                let _ = reply.send(Err("the user stopped this agent in Kelvin; it can do nothing more".into()));
            }
            Event::Disconnected { session } => self.denied.retain(|known| *known != session),
        }
    }

    pub(crate) fn queue(&mut self, event: Event) {
        self.queued.push_back(event);
    }

    pub(crate) fn waits_for_review(&self) -> Option<&str> {
        self.pending.as_ref().map(|pending| pending.author.as_str())
    }
}

struct AboutToWrite {
    documents: Vec<(DocId, PathBuf)>,
    rules: Option<PathBuf>,
    project: Option<PathBuf>,
}

fn about_to_write(engine: &Engine) -> AboutToWrite {
    let design = engine.design();
    let mut docs: BTreeSet<DocId> = engine.modified().clone();
    if let Some(schematic) = design.schematic.as_ref().filter(|_| engine.writes_every_sheet(Editor::Board)) {
        docs.extend((0..schematic.screens.len()).map(DocId::Screen));
    }
    let file = |doc: DocId| match doc {
        DocId::Footprint(index) => design.library_footprints[index].file(),
        _ => design.file(doc).to_path_buf(),
    };
    AboutToWrite {
        documents: docs.into_iter().map(|doc| (doc, file(doc))).collect(),
        rules: design.drc_rules_file().filter(|_| engine.drc_rules_modified()),
        project: engine.project.as_ref().filter(|_| engine.project_modified()).map(|project| project.path.clone()),
    }
}

fn written_of(engine: &Engine, writing: AboutToWrite) -> Vec<PathBuf> {
    let documents = writing.documents.into_iter().filter(|(doc, _)| !engine.modified().contains(doc)).map(|(_, file)| file);
    let rules = writing.rules.filter(|_| !engine.drc_rules_modified());
    let project = writing.project.filter(|_| !engine.project_modified());
    documents.chain(rules).chain(project).collect()
}

pub const PORT_VAR: &str = "KELVIN_ATTACH_PORT";

pub fn port() -> u16 {
    std::env::var(PORT_VAR).ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT)
}

pub fn listen(port: u16, waker: Waker) -> std::io::Result<(u16, Receiver<Event>)> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let port = listener.local_addr()?.port();
    let (send, events) = channel();
    std::thread::Builder::new().name("kelvin-attach".into()).spawn(move || {
        for (n, stream) in listener.incoming().flatten().enumerate() {
            let (send, waker) = (send.clone(), waker.clone());
            let _ = std::thread::Builder::new().name("kelvin-agent".into()).spawn(move || serve(n as u64 + 1, stream, &send, &waker));
        }
    })?;
    Ok((port, events))
}

fn serve(session: u64, stream: TcpStream, send: &Sender<Event>, waker: &Waker) {
    let Ok(mut writer) = stream.try_clone() else { return };
    let mut connected = false;
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(name) = message["hello"].as_str() {
            let run = message["run"].as_str().map(str::to_owned);
            connected = send.send(Event::Connected { session, name: name.to_owned(), run }).is_ok();
            waker();
            continue;
        }
        let (reply, answer) = channel();
        let tool = message["tool"].as_str().unwrap_or_default().to_owned();
        if send.send(Event::Call { session, tool, args: message["args"].clone(), reply }).is_err() {
            break;
        }
        waker();
        let response = match answer.recv() {
            Ok(Ok(value)) => json!({ "ok": value }),
            Ok(Err(message)) => json!({ "error": message }),
            Err(_) => json!({ "error": "the app closed" }),
        };
        if writeln!(writer, "{response}").and_then(|()| writer.flush()).is_err() {
            break;
        }
    }
    if connected {
        let _ = send.send(Event::Disconnected { session });
        waker();
    }
}

fn tool_name(name: &str) -> String {
    name.replace('.', "_")
}

fn calls_of(tool: &str, args: &Value) -> Result<Option<Vec<Call>>, String> {
    if tool == "apply_batch" {
        return serde_json::from_value(args["calls"].clone()).map(Some).map_err(|error| format!("argument `calls`: {error}"));
    }
    Ok(COMMANDS.iter().find(|def| tool_name(def.name) == tool).map(|def| vec![Call { command: def.name.to_owned(), args: args.clone() }]))
}

fn to_value(applied: &Applied) -> Value {
    serde_json::to_value(applied).expect("engine results serialize")
}

fn reply_value(reply: Reply) -> Value {
    json!({ "text": reply.text, "png_base64": reply.images.iter().map(|png| base64(png)).collect::<Vec<_>>() })
}

impl State {
    pub(crate) fn owns_agent_event(&self, event: &Event) -> bool {
        match event {
            Event::Connected { run: Some(run), .. } => self.agent_bar.running.as_ref().is_some_and(|running| &running.run == run),
            _ => self.agents.serves(event),
        }
    }

    pub fn agent_events(&mut self) -> bool {
        let mut changed = self.agent_joined(false);
        let fresh: Vec<Event> = self.agents.events.as_ref().map(|events| events.try_iter().collect()).unwrap_or_default();
        changed |= !fresh.is_empty();
        for event in fresh {
            if let Some(event) = super::workspace::route_agent_event(self, event) {
                self.agents.queued.push_back(event);
            }
        }
        while self.agents.running.is_none() {
            let Some(event) = self.agents.queued.pop_front() else { break };
            match event {
                Event::Connected { session, name, run } => {
                    let taken = self.agents.named.iter().filter(|known| **known == name).count();
                    self.agents.named.push(name.clone());
                    let shown = if taken == 0 { name } else { format!("{name} {}", taken + 1) };
                    self.agents.sessions.push((session, shown, self.ui.now));
                    super::agentbar::joined(self, session, run.as_deref());
                }
                Event::Disconnected { session } => self.agent_left(session),
                Event::Call { session, tool, args, reply } => {
                    let activity = tool.replace('_', " ");
                    if let Some(s) = self.agents.sessions.iter().position(|s| s.0 == session) {
                        let entry = self.agents.sessions.remove(s);
                        self.agents.sessions.push(entry);
                    }
                    self.doc.agent.session = None;
                    super::agentbar::called(self, session, &tool, &args);
                    self.agent_call(session, &tool, &args, reply);
                    self.agent_status(activity);
                }
            }
        }
        changed |= self.proposal_tick() | self.ghost_tick();
        if let Some(last) = self.agents.sessions.last() {
            if self.doc.agent.session.is_none() {
                self.doc.agent.session = Some(AgentSession { name: last.1.clone(), activity: "Attached".into(), elapsed_s: 0 });
            }
        } else {
            self.doc.agent.session = None;
        }
        changed
    }

    fn agent_joined(&mut self, wait: bool) -> bool {
        let Some(running) = self.agents.running.take_if(|running| wait || running.is_finished()) else { return false };
        if let Ok(views) = running.join() {
            self.agents.views = views;
        }
        true
    }

    fn agent_left(&mut self, session: u64) {
        self.agents.sessions.retain(|s| s.0 != session);
        self.cancel_agent_run(session);
        self.drop_proposal_in_flight(Some(&[session]), "the agent left");
        if let Some(pending) = self.agents.pending.take_if(|pending| pending.session == session) {
            self.doc.agent.proposal = None;
            self.toast("The agent left", format!("{} disconnected; its proposal was dropped.", pending.author), false);
            match pending.change {
                Change::Parked(change) if !change.on_board.is_empty() => self.rebuild_board(BoardChange::Items(change.on_board)),
                _ => self.rebuild_sheet(),
            }
        }
    }

    pub(crate) fn agents_forget_project(&mut self) {
        super::agentbar::stop(self);
        *self.agents.project.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.agents.running = None;
        self.agents.views = Views::default();
        for event in std::mem::take(&mut self.agents.queued) {
            match event {
                Event::Call { reply, .. } => {
                    let _ = reply.send(Err(OTHER_PROJECT.into()));
                }
                other => self.agents.queued.push_back(other),
            }
        }
        self.drop_proposal_in_flight(None, "the user opened another project; the proposal was dropped");
        if let Some(pending) = self.agents.pending.take() {
            self.doc.agent.proposal = None;
            if let Some(reply) = pending.reply {
                let _ = reply.send(Err(refused(pending.named, "the user opened another project; the proposal was dropped", "summary shows the project that is open now")));
            }
        }
    }

    pub(crate) fn hand_sessions_to(&mut self, other: &mut State) {
        super::agentbar::stop(self);
        other.agents.denied.extend(std::mem::take(&mut self.agents.denied));
        other.agents.stopped_runs.extend(std::mem::take(&mut self.agents.stopped_runs));
        self.agents_forget_project();
        other.agents.sessions.extend(std::mem::take(&mut self.agents.sessions));
        other.agents.named.extend(std::mem::take(&mut self.agents.named));
        other.agents.queued.extend(std::mem::take(&mut self.agents.queued));
    }

    fn agent_name(&self, session: u64) -> String {
        self.agents.sessions.iter().find(|s| s.0 == session).map_or_else(|| "Agent".into(), |s| s.1.clone())
    }

    pub fn agent_status(&mut self, activity: String) {
        if let Some(last) = self.agents.sessions.last() {
            let elapsed_s = (self.ui.now - last.2).max(0.0) as u32;
            self.doc.agent.session = Some(AgentSession { name: last.1.clone(), activity, elapsed_s });
        }
    }

    fn agent_call(&mut self, session: u64, tool: &str, args: &Value, reply: Sender<Result<Value, String>>) {
        self.agent_joined(true);
        let author = Author::Agent { name: self.agent_name(session) };
        let Some(engine) = self.engine.as_mut() else {
            let _ = reply.send(Err("the app has no project open".into()));
            return;
        };
        if matches!(tool, "execute" | "plugin") {
            return self.plugin_agent_call(session, tool, args, reply);
        }
        if TOOLS.iter().any(|def| def.name == tool) {
            return self.agent_tool(session, tool, args.clone(), reply);
        }
        if let Some(def) = QUERIES.iter().find(|def| tool_name(def.name) == tool) {
            let _ = reply.send(engine.query(def.name, args).map_err(|error| error.to_string()));
            return;
        }
        let answer = match tool {
            "open" => Err("the app holds its own project; an attached agent cannot open another one".into()),
            "preview_batch" => match calls_of("apply_batch", args) {
                Ok(Some(calls)) => engine.preview_batch(&calls).map(|diff| json!({ "diff": diff })).map_err(|error| error.to_string()),
                Ok(None) => unreachable!("apply_batch has calls"),
                Err(message) => Err(message),
            },
            "undo" | "redo" => match facade::undo(engine, tool == "redo", Some(&author)) {
                Ok((_, applied)) => {
                    let board = self.board_change(&applied.diff);
                    self.refresh(board);
                    Ok(to_value(&applied))
                }
                Err(error) => Err(error.cause),
            },
            "save" => {
                let saved = engine.save();
                if let Ok(files) = &saved {
                    super::workspace::shared::written(self, files);
                }
                self.refresh(BoardChange::None);
                saved.map(|files| json!({ "written": files })).map_err(|error| error.to_string())
            }
            _ => match calls_of(tool, args) {
                Ok(Some(calls)) => return self.propose(session, calls, None, None, reply),
                Ok(None) => Err(format!("unknown tool: {tool}")),
                Err(message) => Err(message),
            },
        };
        let _ = reply.send(answer);
    }

    fn agent_tool(&mut self, session: u64, tool: &str, mut args: Value, reply: Sender<Result<Value, String>>) {
        let author = Author::Agent { name: self.agent_name(session) };
        let engine = self.engine.as_mut().expect("calls arrive only with a project open");
        let answer = match tool {
            "open" | "edit" | "undo" => {
                let out = match format_of(&mut args) {
                    Ok(format) => Out { format, syntax: Syntax::Mcp },
                    Err(error) => {
                        let _ = reply.send(Err(Out { format: Default::default(), syntax: Syntax::Mcp }.error(&error)));
                        return;
                    }
                };
                match tool {
                    "open" => Err(out.error(&AxError::new(Fault::Refused, None, "the app holds its own project", "open the other project in the app"))),
                    "edit" if args["preview"].as_bool() != Some(true) => {
                        let asked = serde_json::from_value::<Vec<Call>>(args["calls"].clone()).map_err(|error| AxError::argument("calls", error.to_string(), "pass [{command, args}]"));
                        match asked.and_then(|asked| engine.ax().resolve(&asked).map(|calls| (asked, calls))) {
                            Ok((asked, calls)) => return self.propose(session, calls, Some(asked), Some(out), reply),
                            Err(error) => Err(out.error(&error)),
                        }
                    }
                    "edit" => {
                        args["format"] = serde_json::to_value(out.format).expect("formats serialize");
                        return self.agent_start(tool, args, reply);
                    }
                    _ => {
                        let redo = args["redo"].as_bool() == Some(true);
                        match facade::undo(engine, redo, Some(&author)) {
                            Ok((edited, applied)) => {
                                let text = out.text(&edited, &edited.next);
                                let board = self.board_change(&applied.diff);
                                self.refresh(board);
                                Ok(json!({ "text": text }))
                            }
                            Err(error) => Err(out.error(&error)),
                        }
                    }
                }
            }
            "save" => {
                let writing = about_to_write(engine);
                let before = super::workspace::shared::unsaved(self);
                self.agent_start(tool, args, reply);
                let after = super::workspace::shared::unsaved(self);
                let saved: Vec<std::path::PathBuf> = before.into_iter().filter(|file| !after.contains(file)).collect();
                super::workspace::shared::written(self, &saved);
                let written = self.engine.as_ref().map(|engine| written_of(engine, writing)).unwrap_or_default();
                if !written.is_empty() {
                    self.autosave_saved(&written);
                }
                self.refresh(BoardChange::None);
                return;
            }
            _ => return self.agent_start(tool, args, reply),
        };
        let _ = reply.send(answer);
    }

    fn agent_start(&mut self, tool: &str, args: Value, reply: Sender<Result<Value, String>>) {
        if self.agents.docs.is_empty() {
            self.agents.docs = engine_docs();
        }
        let job = match kelvin_cli::ax::start(self.engine.as_mut(), &mut self.agents.views, &self.agents.docs, tool, args, Syntax::Mcp) {
            Started::Done(answer) => {
                let _ = reply.send(answer.map(reply_value));
                return;
            }
            Started::Away(job) => job,
        };
        let mut views = std::mem::take(&mut self.agents.views);
        let waker = self.waker.clone().or_else(|| self.agents.wake_window.clone());
        let project = self.agents.project.clone();
        let started_on = *project.lock().unwrap_or_else(PoisonError::into_inner);
        let running = std::thread::Builder::new()
            .name("kelvin-agent-call".into())
            .spawn(move || {
                let answer = job(&mut views).map(reply_value);
                let open = project.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = reply.send(if *open == started_on { answer } else { Err(OTHER_PROJECT.into()) });
                drop(open);
                if let Some(wake) = waker {
                    wake();
                }
                views
            })
            .expect("the agent call thread starts");
        self.agents.running = Some(running);
    }

    pub fn propose(&mut self, session: u64, calls: Vec<Call>, asked: Option<Vec<Call>>, named: Option<Out>, reply: Sender<Result<Value, String>>) {
        if self.agents.pending.is_some() || self.agents.proposing.is_some() {
            let _ = reply.send(Err("another proposal waits for review".into()));
            return;
        }
        if self.native.running() {
            let _ = reply.send(Err("a script runs; try again when it ends".into()));
            return;
        }
        let engine = self.engine.as_ref().expect("calls arrive only with a project open");
        let (mut aside, revision, previewed) = (engine.aside(), engine.revision(), calls.clone());
        let waker = self.waker.clone().or_else(|| self.agents.wake_window.clone());
        let preview = std::thread::Builder::new()
            .name("kelvin-proposal".into())
            .spawn(move || {
                let preview = aside.preview_batch_with(&previewed, |_, diff| diff.added.iter().chain(&diff.modified).filter_map(|c| Kiid::parse(&c.id)).collect::<HashSet<Kiid>>());
                if let Some(wake) = waker {
                    wake();
                }
                preview
            })
            .expect("the proposal thread starts");
        self.agents.proposing = Some(Proposing { session, calls, asked, named, reply, revision, preview });
    }

    fn proposal_tick(&mut self) -> bool {
        if !self.agents.proposing.as_ref().is_some_and(|proposing| proposing.preview.is_finished()) {
            return false;
        }
        let Proposing { session, calls, asked, named, reply, revision, preview } = self.agents.proposing.take().expect("checked above");
        let Ok(preview) = preview.join() else {
            let _ = reply.send(Err("Kelvin could not preview the proposal".into()));
            return true;
        };
        if self.engine.as_ref().is_none_or(|engine| engine.revision() != revision) {
            self.propose(session, calls, asked, named, reply);
            return true;
        }
        self.proposed(session, calls, asked, named, reply, preview);
        true
    }

    pub(crate) fn drop_proposal_in_flight(&mut self, sessions: Option<&[u64]>, cause: &str) {
        if let Some(proposing) = self.agents.proposing.take_if(|proposing| sessions.is_none_or(|sessions| sessions.contains(&proposing.session))) {
            let _ = proposing.reply.send(Err(refused(proposing.named, cause, "ask the user what to do next")));
        }
    }

    fn proposed(&mut self, session: u64, calls: Vec<Call>, asked: Option<Vec<Call>>, named: Option<Out>, reply: Sender<Result<Value, String>>, preview: Result<(kelvin_engine::core::Diff, HashSet<Kiid>), kelvin_engine::core::BatchError>) {
        let engine = self.engine.as_ref().expect("a proposal is made only with a project open");
        let sheets = self.sheets.as_ref();
        let preview = preview.map(|(diff, changed)| {
            let sheet = engine.design().schematic.as_ref().zip(sheets).and_then(|(schematic, sheets)| sheets.holding(schematic, &changed));
            (diff, (changed, sheet))
        });
        let (diff, (changed, sheet)) = match preview {
            Ok((diff, _)) if diff.is_empty() => {
                let _ = reply.send(Ok(match named {
                    Some(out) => {
                        let unchanged = Edited { revision: engine.revision(), applied: false, description: describe(&calls), warnings: Vec::new(), added: 0, changed: 0, removed: 0, unrouted: None, items: Vec::new(), output: Vec::new(), next: Vec::new() };
                        json!({ "text": out.text(&unchanged, &[]) })
                    }
                    None => json!({ "diff": diff }),
                }));
                return;
            }
            Ok(preview) => preview,
            Err(error) => {
                let _ = reply.send(Err(match named {
                    Some(out) => out.error(&batch_error(error)),
                    None => error.to_string(),
                }));
                return;
            }
        };
        let revision = engine.revision();
        let asked = asked.unwrap_or_else(|| calls.clone());
        let author = self.agent_name(session);
        let mut commands: Vec<String> = asked.iter().take(SUMMARY_COMMANDS).map(shown_call).collect();
        if asked.len() > SUMMARY_COMMANDS {
            commands.push(format!("and {} more", asked.len() - SUMMARY_COMMANDS));
        }
        self.doc.agent.proposal = Some(Proposal {
            title: describe(&calls),
            author: author.clone(),
            summary: format!("{} added, {} changed, {} removed.", diff.added.len(), diff.modified.len(), diff.removed.len()),
            commands,
        });
        self.agents.ghost = None;
        self.agents.ghost_for = None;
        self.agents.pending = Some(Pending { project: self.project_key(), session, author, revision, change: Change::Calls(calls), asked, changed, bounds: None, was: None, named, reply: Some(reply) });
        self.start_ghost(sheet.is_none());
        if sheet.is_some() {
            self.set_view(View::Schematic);
        }
        match sheet {
            Some(k) if self.sheets.as_ref().is_some_and(|s| s.current != k) => self.go_to_sheet(k),
            _ => self.rebuild_sheet(),
        }
        if let (View::Schematic, Some((lo, hi))) = (self.ui.view, self.agents.pending.as_ref().and_then(|p| p.bounds)) {
            self.probe_to(lo, hi, true);
        }
    }

    pub fn project_key(&self) -> Option<ProjectKey> {
        self.engine.as_ref().map(|engine| ProjectKey { dir: engine.design().dir.clone(), nonce: self.engine_nonce })
    }

    fn pending_here(&self) -> bool {
        self.agents.pending.as_ref().is_some_and(|pending| pending.project == self.project_key())
    }

    fn start_ghost(&mut self, frame: bool) {
        let (Some(Pending { change: Change::Calls(calls), asked, .. }), Some(engine)) = (self.agents.pending.as_ref(), self.engine.as_ref()) else { return };
        let (calls, asked, mut aside, revision) = (calls.clone(), asked.clone(), engine.aside(), engine.revision());
        let waker = self.waker.clone().or_else(|| self.agents.wake_window.clone());
        let handle = std::thread::Builder::new()
            .name("kelvin-ghost".into())
            .spawn(move || {
                let ghost = super::ghost_diff::of_calls(&mut aside, &calls, &asked, waker.clone());
                if let Some(wake) = waker {
                    wake();
                }
                ghost
            })
            .expect("the ghost thread starts");
        self.agents.ghost_job = Some(GhostJob { revision, frame, handle });
    }

    fn take_ghost(&mut self, job: GhostJob) {
        let fresh = job.handle.join().unwrap_or(None);
        self.agents.ghost_for = Some(job.revision);
        self.agents.ghost = match (fresh, self.agents.ghost.take()) {
            (Some(mut new), Some(old)) if new.is_empty() && new.stale.is_some() => Some(old.stale_at(new.revision, new.stale.take())),
            (fresh, _) if job.frame => fresh.filter(|ghost| !ghost.is_empty() || ghost.stale.is_some()),
            (fresh, _) => fresh,
        };
        if let (true, Some(area)) = (job.frame, self.agents.ghost.as_ref().and_then(|ghost| ghost.bounds())) {
            if self.ui.view != View::Board {
                self.set_view(View::Board);
            }
            self.go_to(area.origin(), area.end(), true);
        }
    }

    fn ghost_tick(&mut self) -> bool {
        if !self.pending_here() {
            self.agents.ghost_job = None;
            self.agents.ghost_for = None;
            return self.agents.ghost.take().is_some();
        }
        let mut changed = false;
        if self.agents.ghost_job.as_ref().is_some_and(|job| job.handle.is_finished()) {
            let job = self.agents.ghost_job.take().expect("the job is there");
            self.take_ghost(job);
            changed = true;
        }
        let revision = self.engine.as_ref().map_or(0, |engine| engine.revision());
        let computed = self.agents.ghost_job.as_ref().map(|job| job.revision).or(self.agents.ghost_for);
        if computed != Some(revision) && self.agents.pending.as_ref().is_some_and(|pending| matches!(pending.change, Change::Calls(_))) {
            let frame = self.agents.ghost_job.as_ref().is_some_and(|job| job.frame);
            self.start_ghost(frame);
        }
        changed | self.agents.ghost.as_mut().is_some_and(|ghost| ghost.take_drc())
    }

    pub fn ghost(&mut self) -> bool {
        if !self.pending_here() {
            return false;
        }
        if self.agents.pending.as_ref().is_some_and(|pending| pending.was.is_none() && matches!(pending.change, Change::Calls(_))) {
            let was = self.sheet_box_now();
            if let Some(pending) = self.agents.pending.as_mut() {
                pending.was = Some(was);
            }
        }
        let (Some(pending), Some(engine), Some(sheets)) = (self.agents.pending.as_mut(), self.engine.as_mut(), &self.sheets) else { return false };
        let colors = sheet_colors(self.ui.layer_colors, &self.theme.c, self.ui.user_theme.as_deref());
        let eeschema = &self.ui.eeschema;
        let scene = |design: &kelvin_engine::core::Design| design.schematic.as_ref().map(|schematic| sheets.scene_of(schematic, colors, eeschema));
        let built = match &mut pending.change {
            Change::Calls(calls) => engine.preview_batch_with(calls, |design, _| scene(design)).ok().and_then(|(_, built)| built),
            Change::Parked(change) => engine
                .inspect_parked(&mut change.parked, |design, diff| {
                    let drawn = diff.added.iter().chain(&diff.modified).chain(&diff.removed).any(|c| c.document.ends_with(".kicad_sch"));
                    drawn.then(|| scene(design)).flatten()
                })
                .ok()
                .flatten(),
        };
        let Some(mut built) = built else { return false };
        built.scene.dim_normal = true;
        let changed: Vec<Handle> = built.items.iter().filter(|item| pending.changed.contains(&item.uuid)).flat_map(|item| item.handles.iter().copied()).collect();
        for &h in changed.iter().filter(|h| !built.backgrounds.contains(h)) {
            built.scene.set_emphasis(h, Emphasis::Highlight);
        }
        let bounds = box_of(&built.scene, &changed);
        if let Some(pending) = self.agents.pending.as_mut() {
            pending.bounds = bounds;
        }
        if let Some(sheets) = self.sheets.as_mut() {
            sheets.page_size = built.page_size;
        }
        self.canvases[SHEET].scene = built.scene;
        true
    }

    fn sheet_box_now(&self) -> Option<(V2, V2)> {
        let (Some(pending), Some(engine), Some(sheets)) = (self.agents.pending.as_ref(), self.engine.as_ref(), &self.sheets) else { return None };
        let schematic = engine.design().schematic.as_ref()?;
        let built = sheets.scene_of(schematic, sheet_colors(self.ui.layer_colors, &self.theme.c, self.ui.user_theme.as_deref()), &self.ui.eeschema);
        let handles: Vec<Handle> = built.items.iter().filter(|item| pending.changed.contains(&item.uuid)).flat_map(|item| item.handles.iter().copied()).collect();
        box_of(&built.scene, &handles)
    }

    pub fn settle_proposal(&mut self, accept: bool) {
        let Some(pending) = self.agents.pending.take() else { return };
        self.doc.agent.proposal = None;
        if pending.project != self.project_key() {
            if let Some(reply) = pending.reply {
                let _ = reply.send(Err(refused(pending.named, "the proposal was made on a project that is no longer in front; it was dropped", "summary shows the project that is open now")));
            }
            self.toast("Proposal dropped", format!("{}'s proposal was for another project.", pending.author), false);
            return;
        }
        let Pending { session, author, revision, change, asked, named, reply, .. } = pending;
        let calls = match change {
            Change::Calls(calls) => calls,
            Change::Parked(change) => return self.settle_parked(*change, reply, named, accept),
        };
        let reply = reply.expect("an agent's calls carry its reply");
        let title = describe(&calls);
        if !accept {
            let _ = reply.send(Err(refused(named, "the user rejected the proposal", "ask the user what to change, or propose something else")));
            self.toast("Proposal rejected", title, false);
            self.rebuild_sheet();
            return;
        }
        let engine = self.engine.as_mut().expect("a proposal needs a project");
        if engine.revision() != revision {
            self.toast("The design changed", "The proposal now shows what it does to the current design. Review it again.", false);
            return self.propose(session, calls, Some(asked), named, reply);
        }
        let agent = Author::Agent { name: author.clone() };
        let applied = match named {
            Some(out) => facade::apply_resolved(engine, calls, agent).map(|(edited, applied)| (json!({ "text": out.text(&edited, &edited.next) }), applied)).map_err(|error| (out.error(&error), error.cause)),
            None => engine.apply(Transaction { label: title.clone(), author: agent, calls }).map(|applied| (to_value(&applied), applied)).map_err(|error| (error.to_string(), error.to_string())),
        };
        let board = match applied {
            Ok((answer, applied)) => {
                let board = self.board_change(&applied.diff);
                let _ = reply.send(Ok(answer));
                self.toast("Proposal accepted", format!("{title}, by {author}."), true);
                board
            }
            Err((answer, cause)) => {
                let _ = reply.send(Err(answer));
                let words = self.refusal_words(cause);
                self.toast("Proposal failed", words, false);
                BoardChange::None
            }
        };
        self.refresh(board);
    }
}

fn shown_call(call: &Call) -> String {
    let value = |value: &Value| match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(|item| item.as_str().map_or_else(|| item.to_string(), str::to_owned)).collect::<Vec<_>>().join(" "),
        other => other.to_string(),
    };
    match &call.args {
        Value::Object(map) if !map.is_empty() => format!("{}  {}", call.command, map.iter().map(|(key, given)| format!("{key} {}", value(given))).collect::<Vec<_>>().join(", ")),
        _ => call.command.clone(),
    }
}

fn refused(named: Option<Out>, cause: &str, hint: &str) -> String {
    match named {
        Some(out) => out.error(&AxError::new(Fault::Refused, None, cause, hint)),
        None => cause.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use super::*;
    use crate::shell::open;


    #[test]
    fn a_listener_asked_for_port_0_serves_on_the_port_that_it_reports() {
        let (port, events) = listen(0, Arc::new(|| {})).unwrap();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        writeln!(client, "{}", json!({ "hello": "Probe" })).unwrap();
        let Event::Connected { name, .. } = events.recv_timeout(std::time::Duration::from_secs(10)).unwrap() else { panic!("expected a connection") };
        assert_eq!(name, "Probe");
    }

    #[test]
    fn a_connection_sends_hello_then_one_line_per_call() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        let (send, events) = channel();
        let waker: Waker = Arc::new(|| {});
        let thread = std::thread::spawn(move || serve(7, server, &send, &waker));
        writeln!(client, "{}", json!({ "hello": "Probe" })).unwrap();
        writeln!(client, "{}", json!({ "tool": "summary", "args": {} })).unwrap();
        let Event::Connected { session: 7, name, .. } = events.recv().unwrap() else { panic!("expected a connection") };
        assert_eq!(name, "Probe");
        let Event::Call { session: 7, tool, reply, .. } = events.recv().unwrap() else { panic!("expected a call") };
        assert_eq!(tool, "summary");
        reply.send(Ok(json!({ "sheets": 5 }))).unwrap();
        let mut line = String::new();
        BufReader::new(client.try_clone().unwrap()).read_line(&mut line).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&line).unwrap(), json!({ "ok": { "sheets": 5 } }));
        drop(client);
        thread.join().unwrap();
        assert!(matches!(events.recv().unwrap(), Event::Disconnected { session: 7 }));
    }

    fn pic_programmer(test: &str) -> PathBuf {
        demo("pic_programmer", test)
    }

    fn demo(name: &str, test: &str) -> PathBuf {
        let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos").join(name);
        let dir = std::env::temp_dir().join(format!("kelvin-attach-{test}-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
        dir.join(format!("{name}.kicad_pro"))
    }

    fn ask(s: &mut State, tool: &str, args: Value) -> Receiver<Result<Value, String>> {
        let (reply, answer) = channel();
        s.agent_call(1, tool, &args, reply);
        previewed(s);
        answer
    }

    fn previewed(s: &mut State) {
        let started = std::time::Instant::now();
        while s.agents.proposing.is_some() {
            assert!(started.elapsed() < std::time::Duration::from_secs(60), "the proposal's preview did not end");
            s.agent_events();
            std::thread::yield_now();
        }
    }

    fn text(answer: &Receiver<Result<Value, String>>) -> String {
        match answer.recv().unwrap() {
            Ok(value) => value["text"].as_str().unwrap_or_default().to_owned(),
            Err(error) => error,
        }
    }

    fn u1_x(s: &State) -> i32 {
        let engine = s.engine.as_ref().unwrap();
        let index = engine.ax().names().part("U1").unwrap() as usize;
        engine.design().board.as_ref().unwrap().1.footprints[index].pos.x
    }

    #[test]
    fn a_save_by_an_agent_is_a_saved_state_and_not_a_change_from_outside() {
        let project = pic_programmer(&format!("agent-save-{}", std::process::id()));
        let directory = project.parent().unwrap().to_path_buf();
        let _ = std::fs::remove_dir_all(directory.join(".history"));
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        let history = kelvin_engine::vcs::HistoryConfig::load();
        let retitle = |s: &mut State, title: &str| {
            s.engine.as_mut().unwrap().apply_batch(&[Call { command: "schematic.set_page_settings".into(), args: json!({ "title": title }) }]).unwrap();
        };
        retitle(&mut s, "First edit");
        assert!(s.run_autosave(&history));
        text(&ask(&mut s, "save", json!({})));
        s.finish_autosave_for_test();
        retitle(&mut s, "Edited after the agent's save");
        assert!(s.run_autosave(&history));
        std::mem::forget(s);
        let mut s = State::blank();
        s.check_autosave(&directory, |_, _| {});
        let shown = crate::shell::confirm::shown_texts(&s).expect("the edit is offered");
        assert_eq!(shown.buttons, ["Restore", "Discard"], "{:?}", shown.extra);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn an_agent_takes_back_only_its_own_change_and_a_stale_proposal_is_shown_again() {
        let project = pic_programmer("own-undo");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        let start = u1_x(&s);
        let answer = ask(&mut s, "edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } }] }));
        let engine = s.engine.as_mut().unwrap();
        let uuid = engine.design().board.as_ref().unwrap().1.footprints[engine.ax().names().part("U1").unwrap() as usize].uuid;
        engine.apply(Transaction { label: "user move".into(), author: Author::Human, calls: vec![Call { command: "item.move".into(), args: json!({ "ids": [uuid.to_string()], "dx": 5_000_000 }) }] }).unwrap();
        s.settle_proposal(true);
        previewed(&mut s);
        assert!(answer.try_recv().is_err(), "a proposal made before the user's change is not applied on the first accept");
        assert!(s.agents.pending.as_ref().is_some_and(|pending| pending.revision == s.engine.as_ref().unwrap().revision()) && s.doc.agent.proposal.is_some());
        assert!(s.ui.toasts.iter().any(|toast| toast.title == "The design changed"));
        assert_eq!(u1_x(&s), start + 5_000_000);
        s.settle_proposal(true);
        assert!(text(&answer).contains("applied: true"));
        assert_eq!(u1_x(&s), start + 6_000_000);
        assert!(text(&ask(&mut s, "undo", json!({}))).contains("description: Undo Move items"));
        assert_eq!(u1_x(&s), start + 5_000_000);
        let refused = text(&ask(&mut s, "undo", json!({})));
        assert!(refused.contains("user move") && refused.contains("is by the user, not by this agent"), "{refused}");
        assert_eq!(u1_x(&s), start + 5_000_000);
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_project_switch_forgets_the_agents_check_and_its_proposal() {
        let (first, second) = (pic_programmer("switch"), demo("complex_hierarchy", "switch"));
        let mut s = State::blank();
        s.install(open::open(&first, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        assert!(text(&ask(&mut s, "check", json!({}))).contains("warnings:"));
        assert!(text(&ask(&mut s, "render", json!({ "violation": 1 }))).contains("view: board"));
        let waiting = ask(&mut s, "edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } }] }));
        assert!(s.agents.pending.is_some());
        s.install(open::open(&second, s.look(), None).unwrap());
        assert!(s.agents.pending.is_none() && s.doc.agent.proposal.is_none());
        assert!(text(&waiting).contains("the user opened another project"));
        let stale = text(&ask(&mut s, "render", json!({ "violation": 1 })));
        assert!(stale.contains("no check ran on revision 0"), "{stale}");
        for project in [first, second] {
            std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn a_project_switch_answers_the_running_check_and_the_queued_calls() {
        let (first, second) = (pic_programmer("switch-running"), demo("complex_hierarchy", "switch-running"));
        let mut s = State::blank();
        s.install(open::open(&first, s.look(), None).unwrap());
        let (send, events) = channel();
        s.agents.events = Some(events);
        send.send(Event::Connected { session: 1, name: "Probe".into(), run: None }).unwrap();
        let (reply, checked) = channel();
        send.send(Event::Call { session: 1, tool: "check".into(), args: json!({}), reply }).unwrap();
        let (reply, summed) = channel();
        send.send(Event::Call { session: 1, tool: "summary".into(), args: json!({}), reply }).unwrap();
        s.agent_events();
        assert!(s.agents.running.is_some() && s.agents.queued.len() == 1);
        let mut switched = s.agents.project.lock().unwrap();
        *switched += 1;
        drop(switched);
        s.install(open::open(&second, s.look(), None).unwrap());
        assert_eq!(summed.recv().unwrap(), Err(OTHER_PROJECT.to_string()));
        assert_eq!(checked.recv().unwrap(), Err(OTHER_PROJECT.to_string()));
        for project in [first, second] {
            std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn two_agents_with_one_name_cannot_undo_each_others_changes() {
        let (mut s, symbol) = opened("twins");
        s.agents.sessions.clear();
        let (send, events) = channel();
        s.agents.events = Some(events);
        send.send(Event::Connected { session: 1, name: "Agent".into(), run: None }).unwrap();
        send.send(Event::Connected { session: 2, name: "Agent".into(), run: None }).unwrap();
        s.agent_events();
        assert_eq!(s.agents.sessions.iter().map(|session| session.1.as_str()).collect::<Vec<_>>(), ["Agent", "Agent 2"]);
        let answer = move_call(&mut s, symbol);
        s.settle_proposal(true);
        assert_eq!(answer.recv().unwrap().unwrap()["revision"], 1);
        let (reply, undone) = channel();
        s.agent_call(2, "undo", &json!({}), reply);
        assert!(undone.recv().unwrap().is_err());
        assert_eq!(s.engine.as_ref().unwrap().query("history", &json!({})).unwrap()["revision"], 1);
    }

    #[test]
    fn a_disconnect_drops_the_proposal_card() {
        let project = pic_programmer("leave");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        let (send, events) = channel();
        s.agents.events = Some(events);
        send.send(Event::Connected { session: 1, name: "Probe".into(), run: None }).unwrap();
        let (reply, _answer) = channel();
        send.send(Event::Call { session: 1, tool: "edit".into(), args: json!({ "calls": [{ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } }] }), reply }).unwrap();
        s.agent_events();
        previewed(&mut s);
        assert!(s.agents.pending.is_some() && s.doc.agent.proposal.is_some());
        send.send(Event::Disconnected { session: 1 }).unwrap();
        s.agent_events();
        assert!(s.agents.pending.is_none() && s.doc.agent.proposal.is_none());
        assert!(s.ui.toasts.iter().any(|toast| toast.title == "The agent left"));
        drop(s);
        let _ = std::fs::remove_dir_all(project.parent().unwrap());
    }

    #[test]
    fn a_check_runs_beside_the_frame_and_later_calls_wait_their_turn() {
        let project = pic_programmer("worker");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        let (send, events) = channel();
        s.agents.events = Some(events);
        send.send(Event::Connected { session: 1, name: "Probe".into(), run: None }).unwrap();
        let (reply, checked) = channel();
        send.send(Event::Call { session: 1, tool: "check".into(), args: json!({}), reply }).unwrap();
        let (reply, summed) = channel();
        send.send(Event::Call { session: 1, tool: "summary".into(), args: json!({}), reply }).unwrap();
        s.agent_events();
        assert!(s.agents.running.is_some(), "the check runs on its own thread");
        assert_eq!(s.agents.queued.len(), 1, "the summary waits for the check");
        assert!(checked.recv().unwrap().unwrap()["text"].as_str().unwrap().contains("check: drc"));
        while s.agents.running.as_ref().is_some_and(|running| !running.is_finished()) {
            std::thread::yield_now();
        }
        s.agent_events();
        assert!(s.agents.running.is_none() && s.agents.queued.is_empty());
        assert!(summed.recv().unwrap().unwrap()["text"].as_str().unwrap().contains("parts: 63"));
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

    fn opened(test: &str) -> (State, Kiid) {
        let mut s = State::blank();
        s.install(open::open(&pic_programmer(test), s.look(), None).unwrap());
        let current = s.sheets.as_ref().unwrap().current;
        let symbol = s.doc.components.iter().flat_map(|c| &c.symbols).find(|r| r.sheet == current).unwrap().id;
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        (s, symbol)
    }

    fn move_call(s: &mut State, symbol: Kiid) -> Receiver<Result<Value, String>> {
        let (reply, answer) = channel();
        s.agent_call(1, "item_move", &json!({ "ids": [symbol.to_string()], "dx": 2_540_000 }), reply);
        previewed(s);
        answer
    }

    #[test]
    fn an_agent_edit_waits_for_the_user_and_applies_as_the_agent() {
        let (mut s, symbol) = opened("applies");
        let answer = move_call(&mut s, symbol);
        assert!(s.agents.pending.as_ref().is_some_and(|p| p.changed.contains(&symbol)));
        assert!(s.doc.agent.proposal.is_some());
        assert!(answer.try_recv().is_err());
        let (second, refused) = channel();
        s.agent_call(1, "item_delete", &json!({ "ids": [symbol.to_string()] }), second);
        assert_eq!(refused.recv().unwrap(), Err("another proposal waits for review".to_string()));
        s.settle_proposal(true);
        assert_eq!(answer.recv().unwrap().unwrap()["revision"], 1);
        assert!(s.agents.pending.is_none() && s.doc.agent.proposal.is_none());
        let history = s.engine.as_ref().unwrap().query("history", &json!({})).unwrap();
        assert_eq!(history["entries"][0]["author"], json!({ "kind": "agent", "name": "Probe" }));
    }

    #[test]
    fn a_rejected_edit_changes_nothing() {
        let (mut s, symbol) = opened("rejected");
        let answer = move_call(&mut s, symbol);
        s.settle_proposal(false);
        assert_eq!(answer.recv().unwrap(), Err("the user rejected the proposal".to_string()));
        assert_eq!(s.engine.as_ref().unwrap().query("history", &json!({})).unwrap()["revision"], 0);
    }

    #[test]
    fn an_attached_agent_reads_renders_and_proposes_with_names() {
        let project = pic_programmer("names");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        let summary = ask(&mut s, "summary", json!({})).recv().unwrap().unwrap();
        assert!(summary["text"].as_str().unwrap().contains("parts: 63"), "{summary}");
        let picture = ask(&mut s, "render", json!({ "focus": "U1" })).recv().unwrap().unwrap();
        assert!(picture["png_base64"][0].as_str().unwrap().starts_with("iVBORw0KGgo"), "{}", picture["text"]);
        let answer = ask(&mut s, "edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } }] }));
        assert!(s.agents.pending.is_some());
        s.settle_proposal(true);
        let edited = answer.recv().unwrap().unwrap();
        let text = edited["text"].as_str().unwrap();
        assert!(text.contains("applied: true") && text.contains("U1"), "{text}");
        let undone = ask(&mut s, "undo", json!({})).recv().unwrap().unwrap();
        assert!(undone["text"].as_str().unwrap().contains("revision"), "{undone}");
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }
}
