pub mod agents;
pub mod run;
pub mod scenes;
pub mod store;
#[cfg(test)]
mod tests;
mod view;

use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;

use rune::TextEdit;
use serde_json::Value;

pub use view::view;

use super::State;
use crate::theme::space;
use agents::{Agent, Ask};
use run::{Ended, Process, Said};
use store::{Conversation, Outcome, Turn};

const STEP_WORDS: usize = 64;
pub const LIFT: f32 = space::CONTROL + 16.0;
const PROPOSAL_CARD_H: f32 = 160.0;
const PROPOSAL_LINE_H: f32 = 18.0;

pub struct Home {
    pub store: PathBuf,
    pub work: PathBuf,
    pub config: PathBuf,
    pub dirs: Vec<PathBuf>,
    pub kelvin: Option<PathBuf>,
}

impl Home {
    pub fn of_this_computer() -> Home {
        let base = kelvin_plugins::config_dir().join("agent");
        let dirs = agents::search_dirs(std::env::var_os("PATH").as_deref(), std::env::var_os("HOME").map(PathBuf::from).as_deref());
        Home { store: base.join("conversations"), work: base.join("work"), config: base.join("agents.json"), kelvin: kelvin_cli(&dirs), dirs }
    }

    pub fn in_folder(base: &Path, dirs: Vec<PathBuf>, kelvin: Option<PathBuf>) -> Home {
        Home { store: base.join("store"), work: base.join("work"), config: base.join("agents.json"), dirs, kelvin }
    }
}

fn kelvin_cli(dirs: &[PathBuf]) -> Option<PathBuf> {
    let name = if cfg!(windows) { "kelvin.exe" } else { "kelvin" };
    let exe = std::env::current_exe().ok();
    let beside = exe.iter().flat_map(|exe| exe.ancestors().skip(1).take(2)).map(|dir| dir.join(name)).find(|path| path.is_file());
    beside.or_else(|| agents::find_program("kelvin", dirs))
}

pub struct Running {
    process: Process,
    pub run: String,
    pub started: f64,
    pub sessions: Vec<u64>,
    reader_done: bool,
}

#[derive(Default)]
pub struct Bar {
    pub open: bool,
    pub card_bottom: Option<f32>,
    pub edit: TextEdit,
    pub home: Option<Home>,
    pub agents: Vec<Agent>,
    pub chosen: usize,
    pub problem: Option<String>,
    pub project: Option<PathBuf>,
    pub conversation: Conversation,
    pub running: Option<Running>,
}

impl Bar {
    fn file(&self) -> Option<PathBuf> {
        Some(store::file_for(&self.home.as_ref()?.store, self.project.as_ref()?))
    }

    fn save(&mut self) {
        if let Some(file) = self.file() {
            if let Err(error) = self.conversation.save(&file) {
                eprintln!("kelvin: the agent conversation was not saved to {}: {error}", file.display());
            }
        }
    }

    pub fn agent(&self) -> Option<&Agent> {
        self.agents.get(self.chosen)
    }

    pub fn turn(&mut self) -> Option<&mut Turn> {
        self.conversation.turns.last_mut().filter(|turn| turn.outcome == Outcome::Running)
    }

    fn scan(&mut self) {
        let home = self.home.get_or_insert_with(Home::of_this_computer);
        let found = agents::detect(&home.dirs);
        self.problem = None;
        let own = match agents::configured(&home.config, &home.dirs, |name| std::env::var(name).ok()) {
            Ok(own) => own,
            Err(problem) => {
                self.problem = Some(problem.to_string());
                Vec::new()
            }
        };
        let (offered, withheld) = agents::offered(agents::listed(found, own));
        self.agents = offered;
        if self.problem.is_none() {
            self.problem = withheld.map(str::to_owned);
        }
        let remembered = self.conversation.agent.as_ref().and_then(|name| self.agents.iter().position(|agent| &agent.name == name));
        self.chosen = remembered.unwrap_or(0);
    }
}

fn project_of(s: &State) -> Option<PathBuf> {
    let engine = s.engine.as_ref()?;
    engine.project.as_ref().map(|project| project.path.clone()).or_else(|| Some(engine.design().dir.clone()).filter(|dir| !dir.as_os_str().is_empty()))
}

fn follow_project(s: &mut State) {
    let project = project_of(s);
    if s.agent_bar.project == project {
        return;
    }
    stop(s);
    let bar = &mut s.agent_bar;
    bar.project = project;
    let (conversation, problem) = match (bar.file(), &bar.project) {
        (Some(file), Some(project)) => Conversation::load(&file, project),
        _ => (Conversation::default(), None),
    };
    bar.conversation = conversation;
    if problem.is_some() {
        bar.problem = problem;
    }
    if let Some(turn) = bar.turn() {
        turn.outcome = Outcome::Stopped;
    }
    let remembered = bar.conversation.agent.as_ref().and_then(|name| bar.agents.iter().position(|agent| &agent.name == name));
    bar.chosen = remembered.unwrap_or(0);
}

pub fn toggle(s: &mut State) {
    if s.agent_bar.open {
        s.agent_bar.open = false;
        return;
    }
    if s.agent_bar.running.is_none() {
        s.agent_bar.scan();
    }
    follow_project(s);
    s.agent_bar.open = true;
    s.agent_bar.edit.focused = true;
}

pub fn close(s: &mut State) {
    s.agent_bar.open = false;
}

pub fn choose_next(s: &mut State) {
    let bar = &mut s.agent_bar;
    if bar.running.is_some() || bar.agents.is_empty() {
        return;
    }
    bar.chosen = (bar.chosen + 1) % bar.agents.len();
    bar.conversation.agent = bar.agent().map(|agent| agent.name.clone());
    bar.save();
}

pub fn new_conversation(s: &mut State) {
    let bar = &mut s.agent_bar;
    if bar.running.is_some() {
        return;
    }
    bar.conversation.turns.clear();
    bar.conversation.sessions.clear();
    bar.save();
}

fn run_id() -> String {
    let half = || std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), std::time::SystemTime::now());
    format!("{:016x}{:016x}", half(), half())
}

pub fn submit(s: &mut State) {
    let prompt = s.agent_bar.edit.text.trim().to_owned();
    if prompt.is_empty() || s.agent_bar.running.is_some() {
        return;
    }
    if s.engine.is_none() {
        s.agent_bar.problem = Some("Open a project before asking an agent.".to_owned());
        return;
    }
    follow_project(s);
    let Some(agent) = s.agent_bar.agent().cloned() else { return };
    let (Some(port), Some(token)) = (s.agents.port, s.agents.token.clone()) else {
        s.agent_bar.problem = Some(format!("Agents cannot reach Kelvin: port {} is taken by another program. Close it and open the project again.", super::attach::port()));
        return;
    };
    let home = s.agent_bar.home.get_or_insert_with(Home::of_this_computer);
    let Some(kelvin) = home.kelvin.clone() else {
        s.agent_bar.problem = Some("The kelvin command is missing beside Kelvin. Reinstall Kelvin so that agents can reach the design.".to_owned());
        return;
    };
    let work_base = home.work.clone();
    let Some(project) = s.agent_bar.project.clone() else { return };
    let vars: Vec<(String, String)> = std::env::vars().collect();
    let run = run_id();
    let work = work_base.join(store::key_of(&project));
    let session = s.agent_bar.conversation.sessions.get(&agent.name).cloned();
    let launch = agent.launch(&Ask { prompt: &prompt, session: session.as_deref(), kelvin: &kelvin, port, token: token.text(), run: &run, work: &work }, vars);
    let started = Process::start(&launch, &work, s.waker.clone());
    let now = s.ui.now;
    let bar = &mut s.agent_bar;
    bar.conversation.agent = Some(agent.name.clone());
    match started {
        Ok(process) => {
            bar.conversation.turns.push(Turn { agent: agent.name.clone(), prompt, steps: Vec::new(), reply: String::new(), outcome: Outcome::Running });
            bar.running = Some(Running { process, run, started: now, sessions: Vec::new(), reader_done: false });
            bar.edit = TextEdit::new("");
            bar.edit.focused = true;
            bar.problem = None;
        }
        Err(error) => bar.problem = Some(format!("{} did not start: {error}. Check {}.", agent.name, agent.program.display())),
    }
    bar.save();
}

pub fn stop(s: &mut State) {
    let Some(mut running) = s.agent_bar.running.take() else { return };
    running.process.stop();
    s.agents.deny(&running.run, &running.sessions);
    s.drop_proposal_in_flight(Some(&running.sessions), "the user stopped the agent");
    if s.agents.pending.as_ref().is_some_and(|pending| running.sessions.contains(&pending.session)) {
        s.settle_proposal(false);
    }
    let bar = &mut s.agent_bar;
    if let Some(turn) = bar.turn() {
        turn.outcome = Outcome::Stopped;
    }
    bar.save();
}

pub fn poll(s: &mut State) -> bool {
    let bar = &mut s.agent_bar;
    let Some(running) = bar.running.as_mut() else { return false };
    let mut heard = Vec::new();
    loop {
        match running.process.said.try_recv() {
            Ok(said) => heard.push(said),
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                running.reader_done = true;
                break;
            }
        }
    }
    let ended = match running.process.ended() {
        Ended::Finished { ok, last_error } if running.reader_done => Some((ok, last_error)),
        _ => None,
    };
    let changed = !heard.is_empty() || ended.is_some();
    let agent = bar.agent().map(|agent| agent.name.clone()).unwrap_or_default();
    for said in heard {
        match said {
            Said::Session(id) => {
                bar.conversation.sessions.insert(agent.clone(), id);
            }
            Said::Reply(text) => {
                if let Some(turn) = bar.turn() {
                    turn.reply = text.trim().to_owned();
                }
            }
            Said::Note(text) => {
                if let Some(turn) = bar.turn() {
                    turn.reply = text.trim().to_owned();
                }
            }
        }
    }
    if let Some((ok, last_error)) = ended {
        let running = bar.running.take().expect("a run is running");
        let codex = bar.agent().is_some_and(|agent| agent.like == agents::Like::Codex);
        if let Some(turn) = bar.turn() {
            turn.outcome = match (ok, turn.reply.is_empty()) {
                (true, _) => Outcome::Answered,
                (false, false) => Outcome::Answered,
                (false, true) => {
                    let cause = last_error.unwrap_or_else(|| format!("{agent} stopped without an answer"));
                    Outcome::Failed(if codex { format!("{cause}. {}.", agents::CODEX_WITHOUT_CONFIG) } else { cause })
                }
            };
        }
        bar.save();
        if s.agents.pending.as_ref().is_some_and(|pending| running.sessions.contains(&pending.session)) {
            s.settle_proposal(false);
        }
    }
    changed
}

pub fn waiting(s: &State) -> bool {
    s.agent_bar.running.as_ref().is_some_and(|run| s.agents.pending.as_ref().is_some_and(|pending| run.sessions.contains(&pending.session)))
}

pub fn covered_below(s: &State) -> f32 {
    if !s.agent_bar.open || !waiting(s) {
        return 0.0;
    }
    let transcript = if s.agent_bar.conversation.turns.is_empty() { 0.0 } else { view::review_transcript_h(s) };
    space::EDGE + LIFT + view::WAITING_H + transcript + space::EDGE
}

pub fn covered_above(s: &State) -> f32 {
    let Some(proposal) = s.doc.agent.proposal.as_ref().filter(|_| s.agent_bar.open && waiting(s)) else { return 0.0 };
    if let Some(bottom) = s.agent_bar.card_bottom {
        return bottom;
    }
    space::EDGE + space::CONTROL + space::BUTTON_GAP + PROPOSAL_CARD_H + PROPOSAL_LINE_H * super::agent::proposal_lines(proposal).min(super::agent::LINES_SHOWN) as f32
}

pub fn joined(s: &mut State, session: u64, run: Option<&str>) {
    if let (Some(running), Some(run)) = (s.agent_bar.running.as_mut(), run) {
        if running.run == run {
            running.sessions.push(session);
        }
    }
}

pub fn called(s: &mut State, session: u64, tool: &str, args: &Value) {
    let bar = &mut s.agent_bar;
    if !bar.running.as_ref().is_some_and(|running| running.sessions.contains(&session)) {
        return;
    }
    let words = step_words(tool, args);
    if let Some(turn) = bar.turn() {
        turn.steps.push(words);
    }
}

pub fn step_words(tool: &str, args: &Value) -> String {
    let short = |value: &Value| match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(|item| item.as_str().map_or_else(|| item.to_string(), str::to_owned)).collect::<Vec<_>>().join(" "),
        other => other.to_string(),
    };
    let detail = match (tool, args) {
        ("edit", _) => args["calls"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|call| {
                let ids = call.pointer("/args/ids").map(short).unwrap_or_default();
                format!("{} {ids}", call["command"].as_str().unwrap_or_default()).trim().to_owned()
            })
            .collect::<Vec<_>>()
            .join(", "),
        ("execute", _) => "a script".to_owned(),
        (_, Value::Object(map)) => map.iter().filter(|(key, _)| key.as_str() != "format").map(|(key, value)| if value == &Value::Bool(true) { key.clone() } else { format!("{key} {}", short(value)) }).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    };
    let mut words = if detail.is_empty() { tool.to_owned() } else { format!("{tool}  {detail}") };
    if let Some((at, _)) = words.char_indices().nth(STEP_WORDS) {
        words.truncate(at);
        words.push('\u{2026}');
    }
    words
}

pub fn shown_path(path: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home.as_deref().and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}
