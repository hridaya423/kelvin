use std::path::PathBuf;

use kelvin_engine::core::{Author, Call, DocId, Transaction};
use serde_json::json;

use super::super::{State, View};
use super::agents::{Agent, Launch, Like, passed_env};
use super::run::Process;
use super::store::{Outcome, Turn};
use super::{Home, Running, toggle};

fn agent(like: Like, name: &str) -> Agent {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    Agent { name: name.to_owned(), like, program: home.join(".local/bin").join(name.to_lowercase()), env: Vec::new(), configured: false }
}

fn opened(s: &mut State, agents: Vec<Agent>) {
    let store = std::env::temp_dir().join(format!("kelvin-agent-scene-{}", std::process::id()));
    s.agent_bar.home = Some(Home { store, dirs: Vec::new(), config: std::env::temp_dir().join("kelvin-agent-scene-none.json"), ..Home::of_this_computer() });
    toggle(s);
    s.agent_bar.agents = agents;
    s.agent_bar.chosen = 0;
}

fn turn(prompt: &str, steps: &[&str], reply: &str, outcome: Outcome) -> Turn {
    Turn { agent: "Claude".into(), prompt: prompt.into(), steps: steps.iter().map(|step| (*step).to_owned()).collect(), reply: reply.into(), outcome }
}

pub fn empty(s: &mut State) {
    s.set_view(View::Board);
    opened(s, Vec::new());
}

pub fn no_project(s: &mut State) {
    opened(s, vec![agent(Like::Claude, "Claude"), agent(Like::Codex, "Codex")]);
}

pub fn bar(s: &mut State) {
    s.set_view(View::Board);
    opened(s, vec![agent(Like::Claude, "Claude"), agent(Like::Codex, "Codex")]);
    s.agent_bar.conversation.turns = vec![
        turn(
            "Review the power and decoupling",
            &["summary", "check  review"],
            "Only C1 (100 µF) bridges VCC to GND, 33 mm from U2. Every chip lacks a local 100 nF capacitor; I would add one beside pin 14 of U2 and pin 4 of U1.",
            Outcome::Answered,
        ),
        turn("Move U2 3 mm right so its capacitor fits", &["find  kind part, ref U2", "edit  item.move U2"], "You rejected the move: it put 6 new clearance violations near U2.", Outcome::Answered),
    ];
    s.agent_bar.edit = rune::TextEdit::new("Add a 100 nF capacitor beside pin 14 of U2");
}

fn part(s: &State, name: &str) -> Option<String> {
    let engine = s.engine.as_ref()?;
    let (_, board) = engine.design().board.as_ref()?;
    let index = engine.ax().names().part(name).ok()?;
    Some(board.footprints[index as usize].uuid.to_string())
}

fn proposed(s: &mut State, calls: Vec<Call>, asked: Vec<Call>) {
    s.set_view(View::Board);
    s.agents.sessions.push((1, "Claude".into(), 0.0));
    let (reply, _) = std::sync::mpsc::channel();
    s.propose(1, calls, Some(asked), None, reply);
    s.agent_status("edit".into());
}

fn move_u2(s: &mut State) -> Option<(Vec<Call>, Vec<Call>)> {
    let moved = part(s, "U2")?;
    Some((vec![Call { command: "item.move".into(), args: json!({ "ids": [moved], "dx": 3_000_000 }) }], vec![Call { command: "item.move".into(), args: json!({ "ids": ["U2"], "dx": 3 }) }]))
}

pub fn ghost(s: &mut State) {
    let Some((calls, asked)) = move_u2(s) else { return };
    proposed(s, calls, asked);
}

pub fn waiting(s: &mut State) {
    s.set_view(View::Board);
    opened(s, vec![agent(Like::Claude, "Claude"), agent(Like::Codex, "Codex")]);
    let waiter = if cfg!(windows) { Launch { program: "powershell".into(), args: vec!["-NoProfile".into(), "-Command".into(), "Start-Sleep 600".into()], env: passed_env(Like::Claude, std::env::vars()), stdin: String::new(), files: Vec::new() } } else { Launch { program: "sleep".into(), args: vec!["600".into()], env: passed_env(Like::Claude, std::env::vars()), stdin: String::new(), files: Vec::new() } };
    let Ok(process) = Process::start(&waiter, &std::env::temp_dir(), None) else { return };
    s.agent_bar.conversation.turns = vec![
        turn(
            "Review the power and decoupling",
            &["summary", "check  review"],
            "Only C1 (100 \u{b5}F) bridges VCC to GND, 33 mm from U2. Every chip lacks a local 100 nF capacitor; I would add one beside pin 14 of U2 and pin 4 of U1.",
            Outcome::Answered,
        ),
        turn("Move U2 3 mm right so its capacitor fits", &["summary", "find  kind part, ref U2", "edit  item.move U2"], "", Outcome::Running),
    ];
    s.agent_bar.running = Some(Running { process, run: "scene".into(), started: s.ui.now, sessions: vec![1], reader_done: false });
    let Some((calls, asked)) = move_u2(s) else { return };
    proposed(s, calls, asked);
}

pub fn waiting_stale(s: &mut State) {
    waiting(s);
    tick_until(s, |s| s.agents.ghost.is_some());
    user_deletes_u2(s);
    tick_until(s, |s| s.agents.ghost.as_ref().is_some_and(|ghost| ghost.stale.is_some()));
}

pub fn added(s: &mut State) {
    let Some(engine) = s.engine.as_ref() else { return };
    let design = engine.design();
    let Some(file) = design.file(DocId::Board).file_name().map(|name| name.to_string_lossy().into_owned()) else { return };
    let Some(at) = design.board.as_ref().and_then(|(_, board)| engine.ax().names().part("U2").ok().map(|index| board.footprints[index as usize].pos)) else { return };
    let (x, y) = (f64::from(at.x) / 1e6, f64::from(at.y) / 1e6 + 8.0);
    let track = format!("(segment (start {x} {y}) (end {} {y}) (width 0.5) (layer \"F.Cu\") (net \"VCC\") (uuid \"eeeeeeee-0000-4000-8000-000000000001\"))", x + 12.0);
    let call = Call { command: "item.add".into(), args: json!({ "document": file, "text": track }) };
    proposed(s, vec![call.clone()], vec![call]);
}

pub fn removed(s: &mut State) {
    let Some(engine) = s.engine.as_ref() else { return };
    let Some((_, board)) = engine.design().board.as_ref() else { return };
    let Some(track) = board.tracks.iter().find_map(|track| match track {
        kelvin_engine::pcb::track::BoardTrack::Track(track) if kelvin_engine::ax::mm(i64::from((track.end.x - track.start.x).abs() + (track.end.y - track.start.y).abs())) > 10.0 => Some(track.uuid.to_string()),
        _ => None,
    }) else {
        return;
    };
    proposed(s, vec![Call { command: "item.delete".into(), args: json!({ "ids": [track.clone()] }) }], vec![Call { command: "item.delete".into(), args: json!({ "ids": [track] }) }]);
}

fn user_deletes_u2(s: &mut State) {
    let Some(u2) = part(s, "U2") else { return };
    if let Some(engine) = s.engine.as_mut() {
        engine.apply(Transaction { label: "user delete".into(), author: Author::Human, calls: vec![Call { command: "item.delete".into(), args: json!({ "ids": [u2] }) }] }).expect("scene agentbar user_deletes_u2: item.delete");
    }
}

fn tick_until(s: &mut State, done: impl Fn(&State) -> bool) {
    let started = std::time::Instant::now();
    while !done(s) && started.elapsed().as_secs() < 30 {
        s.agent_events();
        std::thread::yield_now();
    }
}

pub fn stale(s: &mut State) {
    let Some((calls, asked)) = move_u2(s) else { return };
    proposed(s, calls, asked);
    tick_until(s, |s| s.agents.ghost.is_some());
    user_deletes_u2(s);
    tick_until(s, |s| s.agents.ghost.as_ref().is_some_and(|ghost| ghost.stale.is_some()));
}

pub fn stale_before_the_ghost(s: &mut State) {
    let Some((calls, asked)) = move_u2(s) else { return };
    proposed(s, calls, asked);
    tick_until(s, |s| s.agents.proposing.is_none());
    user_deletes_u2(s);
    s.agents.ghost = None;
    s.agents.ghost_job = None;
    tick_until(s, |s| s.agents.ghost.is_some());
}
