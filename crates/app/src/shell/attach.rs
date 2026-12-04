use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};

use kelvin_cli::ax::{Out, Syntax, TOOLS, Views, base64, format_of};
use kelvin_engine::ax::{AxError, Doc, Edited, Fault, engine_docs, named, undone};
use kelvin_engine::core::{Applied, Author, COMMANDS, Call, QUERIES, Transaction, describe};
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

pub struct Pending {
    pub session: u64,
    pub author: String,
    pub change: Change,
    pub changed: HashSet<Kiid>,
    pub bounds: Option<(V2, V2)>,
    pub named: Option<Out>,
    pub reply: Option<Sender<Result<Value, String>>>,
}

#[derive(Default)]
pub struct Agents {
    pub events: Option<Receiver<Event>>,
    pub sessions: Vec<(u64, String, f64)>,
    pub pending: Option<Pending>,
    views: Views,
    docs: Vec<Doc>,
}

pub enum Event {
    Connected { session: u64, name: String },
    Call { session: u64, tool: String, args: Value, reply: Sender<Result<Value, String>> },
    Disconnected { session: u64 },
}

pub const PORT_VAR: &str = "KELVIN_ATTACH_PORT";

pub fn port() -> u16 {
    std::env::var(PORT_VAR).ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT)
}

pub fn listen(port: u16, waker: Waker) -> std::io::Result<Receiver<Event>> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let (send, events) = channel();
    std::thread::Builder::new().name("kelvin-attach".into()).spawn(move || {
        for (n, stream) in listener.incoming().flatten().enumerate() {
            let (send, waker) = (send.clone(), waker.clone());
            let _ = std::thread::Builder::new().name("kelvin-agent".into()).spawn(move || serve(n as u64 + 1, stream, &send, &waker));
        }
    })?;
    Ok(events)
}

fn serve(session: u64, stream: TcpStream, send: &Sender<Event>, waker: &Waker) {
    let Ok(mut writer) = stream.try_clone() else { return };
    let mut connected = false;
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(name) = message["hello"].as_str() {
            connected = send.send(Event::Connected { session, name: name.to_owned() }).is_ok();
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

impl State {
    pub fn agent_events(&mut self) -> bool {
        let Some(events) = &self.agents.events else { return false };
        let events: Vec<Event> = events.try_iter().collect();
        let changed = !events.is_empty();
        for event in events {
            match event {
                Event::Connected { session, name } => self.agents.sessions.push((session, name, self.ui.now)),
                Event::Disconnected { session } => {
                    self.agents.sessions.retain(|s| s.0 != session);
                    self.agent_left(session);
                }
                Event::Call { session, tool, args, reply } => {
                    let activity = tool.replace('_', " ");
                    if let Some(s) = self.agents.sessions.iter().position(|s| s.0 == session) {
                        let entry = self.agents.sessions.remove(s);
                        self.agents.sessions.push(entry);
                    }
                    self.doc.agent.session = None;
                    self.agent_call(session, &tool, &args, reply);
                    self.agent_status(activity);
                }
            }
        }
        if let Some(last) = self.agents.sessions.last() {
            if self.doc.agent.session.is_none() {
                self.doc.agent.session = Some(AgentSession { name: last.1.clone(), activity: "Attached".into(), elapsed_s: 0 });
            }
        } else {
            self.doc.agent.session = None;
        }
        changed
    }

    pub fn agent_status(&mut self, activity: String) {
        if let Some(last) = self.agents.sessions.last() {
            let elapsed_s = (self.ui.now - last.2).max(0.0) as u32;
            self.doc.agent.session = Some(AgentSession { name: last.1.clone(), activity, elapsed_s });
        }
    }

    fn agent_left(&mut self, session: u64) {
        self.cancel_agent_run(session);
        if !self.agents.pending.as_ref().is_some_and(|p| p.session == session) {
            return;
        }
        self.doc.agent.proposal = None;
        match self.agents.pending.take().map(|pending| pending.change) {
            Some(Change::Parked(change)) => self.refresh(BoardChange::Items(change.on_board)),
            _ => self.rebuild_sheet(),
        }
    }

    fn agent_call(&mut self, session: u64, tool: &str, args: &Value, reply: Sender<Result<Value, String>>) {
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
            "undo" | "redo" => {
                let Some(applied) = (if tool == "undo" { engine.undo() } else { engine.redo() }) else {
                    let _ = reply.send(Err(format!("there is nothing to {tool}")));
                    return;
                };
                let board = self.board_change(&applied.diff);
                self.refresh(board);
                Ok(to_value(&applied))
            }
            "save" => {
                let written = engine.save().map(|files| json!({ "written": files })).map_err(|error| error.to_string());
                self.refresh(BoardChange::None);
                written
            }
            _ => match calls_of(tool, args) {
                Ok(Some(calls)) => return self.propose(session, calls, None, reply),
                Ok(None) => Err(format!("unknown tool: {tool}")),
                Err(message) => Err(message),
            },
        };
        let _ = reply.send(answer);
    }

    fn agent_tool(&mut self, session: u64, tool: &str, mut args: Value, reply: Sender<Result<Value, String>>) {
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
                        let calls = serde_json::from_value::<Vec<Call>>(args["calls"].clone()).map_err(|error| AxError::argument("calls", error.to_string(), "pass [{command, args}]"));
                        match calls.and_then(|calls| engine.ax().resolve(&calls)) {
                            Ok(calls) => return self.propose(session, calls, Some(out), reply),
                            Err(error) => Err(out.error(&error)),
                        }
                    }
                    "edit" => {
                        args["format"] = serde_json::to_value(out.format).expect("formats serialize");
                        self.agent_read(tool, args)
                    }
                    _ => {
                        let redo = args["redo"].as_bool() == Some(true);
                        match if redo { engine.redo() } else { engine.undo() } {
                            Some(applied) => {
                                let edited = undone(engine, &applied, redo);
                                let text = out.text(&edited, &edited.next);
                                let board = self.board_change(&applied.diff);
                                self.refresh(board);
                                Ok(json!({ "text": text }))
                            }
                            None => Err(out.error(&AxError::new(Fault::Refused, None, "there is nothing to take back or make again", "edit makes a change that undo can take back"))),
                        }
                    }
                }
            }
            "save" => {
                let saved = self.agent_read(tool, args);
                self.refresh(BoardChange::None);
                saved
            }
            _ => self.agent_read(tool, args),
        };
        let _ = reply.send(answer);
    }

    fn agent_read(&mut self, tool: &str, args: Value) -> Result<Value, String> {
        if self.agents.docs.is_empty() {
            self.agents.docs = engine_docs();
        }
        let reply = kelvin_cli::ax::call(self.engine.as_mut(), &mut self.agents.views, &self.agents.docs, tool, args, Syntax::Mcp)?;
        Ok(json!({ "text": reply.text, "png_base64": reply.images.iter().map(|png| base64(png)).collect::<Vec<_>>() }))
    }

    pub fn propose(&mut self, session: u64, calls: Vec<Call>, named: Option<Out>, reply: Sender<Result<Value, String>>) {
        if self.agents.pending.is_some() {
            let _ = reply.send(Err("another proposal waits for review".into()));
            return;
        }
        if self.native.running() {
            let _ = reply.send(Err("a script runs; try again when it ends".into()));
            return;
        }
        let engine = self.engine.as_mut().expect("calls arrive only with a project open");
        let sheets = self.sheets.as_ref();
        let preview = engine.preview_batch_with(&calls, |design, diff| {
            let changed: HashSet<Kiid> = diff.added.iter().chain(&diff.modified).filter_map(|c| Kiid::parse(&c.id)).collect();
            let sheet = design.schematic.as_ref().zip(sheets).and_then(|(schematic, sheets)| sheets.holding(schematic, &changed));
            (changed, sheet)
        });
        let (diff, (changed, sheet)) = match preview {
            Ok((diff, _)) if diff.is_empty() => {
                let _ = reply.send(Ok(match named {
                    Some(out) => {
                        let unchanged = Edited { revision: engine.revision(), applied: false, description: describe(&calls), added: 0, changed: 0, removed: 0, items: Vec::new(), output: Vec::new(), next: Vec::new() };
                        json!({ "text": out.text(&unchanged, &[]) })
                    }
                    None => json!({ "diff": diff }),
                }));
                return;
            }
            Ok(preview) => preview,
            Err(error) => {
                let _ = reply.send(Err(error.to_string()));
                return;
            }
        };
        let author = self.agents.sessions.iter().find(|s| s.0 == session).map_or_else(|| "Agent".into(), |s| s.1.clone());
        let mut commands: Vec<String> = calls.iter().take(SUMMARY_COMMANDS).map(|c| format!("{} {}", c.command, c.args)).collect();
        if calls.len() > SUMMARY_COMMANDS {
            commands.push(format!("and {} more", calls.len() - SUMMARY_COMMANDS));
        }
        self.doc.agent.proposal = Some(Proposal {
            title: describe(&calls),
            author: author.clone(),
            summary: format!("{} added, {} changed, {} removed.", diff.added.len(), diff.modified.len(), diff.removed.len()),
            commands,
        });
        self.agents.pending = Some(Pending { session, author, change: Change::Calls(calls), changed, bounds: None, named, reply: Some(reply) });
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

    pub fn ghost(&mut self) -> bool {
        let (Some(pending), Some(engine), Some(sheets)) = (self.agents.pending.as_mut(), self.engine.as_mut(), &self.sheets) else { return false };
        let colors = sheet_colors(self.ui.layer_colors, &self.theme.c, self.ui.user_theme.as_deref());
        let eeschema = &self.ui.eeschema;
        let scene = |design: &kelvin_engine::core::Design| design.schematic.as_ref().map(|schematic| sheets.scene_of(schematic, colors, eeschema));
        let built = match &mut pending.change {
            Change::Calls(calls) => engine.preview_batch_with(calls, |design, _| scene(design)).ok().and_then(|(_, built)| built),
            Change::Parked(change) => engine.inspect_parked(&mut change.parked, |design, diff| {
                let drawn = diff.added.iter().chain(&diff.modified).chain(&diff.removed).any(|c| c.document.ends_with(".kicad_sch"));
                drawn.then(|| scene(design)).flatten()
            }).ok().flatten(),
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

    pub fn settle_proposal(&mut self, accept: bool) {
        let Some(pending) = self.agents.pending.take() else { return };
        self.doc.agent.proposal = None;
        let calls = match pending.change {
            Change::Calls(calls) => calls,
            Change::Parked(change) => return self.settle_parked(*change, pending.reply, pending.named, accept),
        };
        let answer = |value: Result<Value, String>| {
            if let Some(reply) = &pending.reply {
                let _ = reply.send(value);
            }
        };
        let title = describe(&calls);
        if !accept {
            let refusal = match &pending.named {
                Some(out) => out.error(&AxError::new(Fault::Refused, None, "the user rejected the proposal", "ask the user what to change, or propose something else")),
                None => "the user rejected the proposal".into(),
            };
            answer(Err(refusal));
            self.toast("Proposal rejected", title, false);
            self.rebuild_sheet();
            return;
        }
        let engine = self.engine.as_mut().expect("a proposal needs a project");
        let tx = Transaction { label: title.clone(), author: Author::Agent { name: pending.author.clone() }, calls };
        let board = match engine.apply(tx) {
            Ok(applied) => {
                let value = match &pending.named {
                    Some(out) => {
                        let edited = named(engine, &applied);
                        json!({ "text": out.text(&edited, &edited.next) })
                    }
                    None => to_value(&applied),
                };
                let board = self.board_change(&applied.diff);
                answer(Ok(value));
                self.toast("Proposal accepted", format!("{title}, by {}.", pending.author), true);
                board
            }
            Err(error) => {
                answer(Err(error.to_string()));
                self.toast("Proposal failed", self.refusal_words(&error), false);
                BoardChange::None
            }
        };
        self.refresh(board);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use super::*;
    use crate::shell::open;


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
        let Event::Connected { session: 7, name } = events.recv().unwrap() else { panic!("expected a connection") };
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
        let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos/pic_programmer");
        let dir = std::env::temp_dir().join(format!("kelvin-attach-{test}"));
        std::fs::create_dir_all(&dir).unwrap();
        for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
        dir.join("pic_programmer.kicad_pro")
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
        let ask = |s: &mut State, tool: &str, args: Value| {
            let (reply, answer) = channel();
            s.agent_call(1, tool, &args, reply);
            answer
        };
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
