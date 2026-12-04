use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;

use super::agents::{self, Ask, Like};
use super::run::{Said, read_line};
use super::store::Outcome;
use super::*;
use crate::shell::{State, open};

fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-agentbar-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn program(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(if cfg!(windows) { format!("{name}.cmd") } else { name.to_owned() });
    std::fs::write(&path, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn stand_in(dir: &Path) -> PathBuf {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/agentbar/stand-in-agent.py");
    let body = if cfg!(windows) { format!("@python \"{}\" %*\r\n", script.display()) } else { format!("#!/bin/sh\nexec python3 '{}' \"$@\"\n", script.display()) };
    program(dir, "claude", &body)
}

#[test]
fn only_agents_on_the_given_folders_are_found_and_a_listed_key_comes_from_the_environment() {
    let dir = scratch("detect");
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    program(&bin, "codex", "#!/bin/sh\n");
    std::fs::write(bin.join("droid"), "not executable").unwrap();
    let dirs = agents::search_dirs(Some(bin.as_os_str()), Some(&dir.join("home")));
    let found: Vec<(String, Like)> = agents::detect(&dirs).into_iter().map(|agent| (agent.name, agent.like)).collect();
    if cfg!(unix) {
        assert_eq!(found.iter().filter(|(name, like)| name == "Codex" && *like == Like::Codex).count(), 1, "{found:?}");
        assert!(!found.iter().any(|(name, _)| name == "Droid"), "a file without the execute bit is no agent: {found:?}");
    }
    let config = dir.join("agents.json");
    std::fs::write(&config, json!({ "agents": [{ "name": "Work endpoint", "like": "codex", "program": "codex", "env": { "OPENAI_BASE_URL": "http://127.0.0.1:9", "OPENAI_API_KEY": "$KELVIN_TEST_UNSET_KEY" } }] }).to_string()).unwrap();
    let error = agents::configured(&config, &dirs).unwrap_err();
    assert!(error.contains("Work endpoint") && error.contains("$KELVIN_TEST_UNSET_KEY"), "{error}");
    std::fs::write(&config, json!({ "agents": [{ "name": "Work endpoint", "like": "codex", "program": "codex", "env": { "OPENAI_BASE_URL": "http://127.0.0.1:9" } }] }).to_string()).unwrap();
    let listed = agents::configured(&config, &dirs).unwrap();
    assert_eq!(listed[0].env, vec![("OPENAI_BASE_URL".to_owned(), "http://127.0.0.1:9".to_owned())]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn each_agent_gets_the_kelvin_server_and_resumes_its_own_session() {
    let agent = |like| agents::Agent { name: "A".into(), like, program: PathBuf::from("/bin/x"), env: Vec::new(), configured: false };
    let ask = |session| Ask { prompt: "move U1", session, kelvin: Path::new("/k/kelvin"), port: 4000, run: "9-1", mcp_file: Path::new("/s/mcp.json") };
    let claude = agent(Like::Claude).launch(&ask(Some("abc")));
    assert!(claude.args.windows(2).any(|pair| pair == ["--mcp-config", "/s/mcp.json"]) && claude.args.windows(2).any(|pair| pair == ["--resume", "abc"]), "{:?}", claude.args);
    assert!(claude.args.windows(2).any(|pair| pair == ["--tools", ""]), "only the kelvin tools: {:?}", claude.args);
    let config: serde_json::Value = serde_json::from_str(&claude.mcp_config).unwrap();
    assert_eq!(config["mcpServers"]["kelvin"]["args"], json!(["mcp", "--attach", "4000"]));
    assert_eq!(config["mcpServers"]["kelvin"]["env"]["KELVIN_AGENT_RUN"], "9-1");
    let codex = agent(Like::Codex).launch(&ask(Some("t-1")));
    assert_eq!(&codex.args[..3], ["exec", "resume", "t-1"]);
    assert!(codex.args.iter().any(|arg| arg == "mcp_servers.kelvin.args=[\"mcp\",\"--attach\",\"4000\"]"), "{:?}", codex.args);
    assert_eq!(codex.args.last().unwrap(), "move U1");
    let fresh = agent(Like::Codex).launch(&ask(None));
    assert!(fresh.args.last().unwrap().starts_with(agents::BRIEF), "a new codex session gets the brief with the prompt");
}

#[test]
fn claude_and_codex_streams_give_the_session_and_the_answer() {
    assert_eq!(read_line(r#"{"type":"system","subtype":"init","session_id":"s1"}"#), vec![Said::Session("s1".into())]);
    assert_eq!(read_line(r#"{"type":"result","result":"Done.","session_id":"s1"}"#), vec![Said::Session("s1".into()), Said::Reply("Done.".into())]);
    assert_eq!(read_line(r#"{"type":"thread.started","thread_id":"t9"}"#), vec![Said::Session("t9".into())]);
    assert_eq!(read_line(r#"{"type":"item.completed","item":{"type":"agent_message","text":"Moved."}}"#), vec![Said::Reply("Moved.".into())]);
    assert_eq!(read_line("plain words"), vec![Said::Note("plain words".into())]);
    assert_eq!(step_words("edit", &json!({ "calls": [{ "command": "item.move", "args": { "ids": ["U1"], "dx": 2 } }] })), "edit  item.move U1");
    assert_eq!(step_words("check", &json!({ "review": true, "format": "toon" })), "check  review");
}

fn free_port() -> u16 {
    std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port()
}

fn pic_programmer(dir: &Path) -> PathBuf {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos/pic_programmer");
    let project = dir.join("pic_programmer");
    std::fs::create_dir_all(&project).unwrap();
    for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
        std::fs::copy(entry.path(), project.join(entry.file_name())).unwrap();
    }
    project.join("pic_programmer.kicad_pro")
}

fn with_bar(test: &str) -> (State, PathBuf) {
    let dir = scratch(test);
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    stand_in(&bin);
    let mut s = State::blank();
    s.install(open::open(&pic_programmer(&dir), s.look(), None).unwrap());
    let port = free_port();
    s.agents.events = Some(crate::shell::attach::listen(port, std::sync::Arc::new(|| {})).unwrap());
    s.agents.port = Some(port);
    s.agent_bar.home = Some(Home { store: dir.join("store"), config: dir.join("agents.json"), dirs: vec![bin], kelvin: Some(dir.join("no-kelvin-here")) });
    agentbar_toggle(&mut s);
    (s, dir)
}

fn agentbar_toggle(s: &mut State) {
    s.agent_bar.scan();
    toggle(s);
}

fn until(s: &mut State, what: &str, done: impl Fn(&State) -> bool) {
    let started = Instant::now();
    while !done(s) {
        assert!(started.elapsed() < Duration::from_secs(60), "timed out waiting for {what}; turns: {:?}", s.agent_bar.conversation.turns);
        s.agent_events();
        poll(s);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn u1_x(s: &State) -> i32 {
    let engine = s.engine.as_ref().unwrap();
    let index = engine.ax().names().part("U1").unwrap() as usize;
    engine.design().board.as_ref().unwrap().1.footprints[index].pos.x
}

fn ask(s: &mut State, prompt: &str) {
    s.agent_bar.edit = rune::TextEdit::new(prompt);
    submit(s);
    assert!(s.agent_bar.running.is_some(), "the run starts: {:?}", s.agent_bar.problem);
}

#[test]
fn a_stand_in_agent_proposes_through_the_bar_and_the_accepted_move_undoes_in_one_step() {
    let (mut s, dir) = with_bar("flow");
    assert_eq!(s.agent_bar.agent().map(|agent| agent.name.as_str()), Some("Claude"));
    let start = u1_x(&s);
    ask(&mut s, "move U1 by 2 mm");
    until(&mut s, "the proposal", |s| s.agents.pending.is_some());
    let ghost = s.agents.ghost.as_ref().expect("the proposal has a canvas ghost");
    assert_eq!(ghost.moved.len(), 1, "U1 moves");
    assert_eq!(ghost.moved[0].1.anchor.x - ghost.moved[0].0.anchor.x, 2_000_000);
    assert_eq!(u1_x(&s), start, "nothing changes before the user accepts");
    until(&mut s, "the DRC delta", |s| s.agents.ghost.as_ref().is_some_and(|ghost| matches!(ghost.drc, crate::shell::ghost_diff::Drc::Delta { .. })));
    s.settle_proposal(true);
    until(&mut s, "the answer", |s| s.agent_bar.running.is_none());
    let turn = s.agent_bar.conversation.turns.last().unwrap().clone();
    assert_eq!(turn.outcome, Outcome::Answered);
    assert!(turn.reply.starts_with("Moved U1 by 2 mm"), "{turn:?}");
    assert_eq!(turn.steps, vec!["summary", "find  kind part, ref U1", "edit  item.move U1"]);
    assert_eq!(u1_x(&s), start + 2_000_000);
    s.run(crate::shell::keymap::Action::Undo);
    assert_eq!(u1_x(&s), start, "one undo takes the agent's whole change back");
    let session = s.agent_bar.conversation.sessions.get("Claude").cloned().expect("the session is kept");
    ask(&mut s, "how many parts");
    until(&mut s, "the second answer", |s| s.agent_bar.running.is_none());
    assert!(s.agent_bar.conversation.turns.last().unwrap().reply.ends_with(&format!("(resumed {session})")));
    let file = store::file_for(&dir.join("store"), &s.agent_bar.project.clone().unwrap());
    let kept = store::Conversation::load(&file, Path::new(""));
    assert_eq!(kept.turns.len(), 2, "the conversation persists for the project");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn stop_ends_the_run_and_drops_its_proposal() {
    let (mut s, dir) = with_bar("stop");
    let start = u1_x(&s);
    ask(&mut s, "slow: move U1 by 1 mm");
    until(&mut s, "the agent to attach", |s| s.agent_bar.running.as_ref().is_some_and(|run| !run.sessions.is_empty()));
    until(&mut s, "the proposal", |s| s.agents.pending.is_some());
    stop(&mut s);
    assert!(s.agents.pending.is_none() && s.agent_bar.running.is_none());
    assert_eq!(s.agent_bar.conversation.turns.last().unwrap().outcome, Outcome::Stopped);
    assert_eq!(u1_x(&s), start);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_ghost_follows_the_users_edit_and_the_stale_proposal_waits_for_a_second_accept() {
    let (mut s, dir) = with_bar("stale");
    let (reply, answer) = std::sync::mpsc::channel();
    s.agents.sessions.push((1, "Probe".into(), 0.0));
    s.propose(1, vec![kelvin_engine::core::Call { command: "item.move".into(), args: json!({ "ids": [u1_uuid(&s)], "dx": 1_000_000 }) }], None, reply);
    let first = s.agents.ghost.as_ref().unwrap().moved[0].1.anchor;
    let uuid = u1_uuid(&s);
    let engine = s.engine.as_mut().unwrap();
    engine.apply(kelvin_engine::core::Transaction { label: "user move".into(), author: kelvin_engine::core::Author::Human, calls: vec![kelvin_engine::core::Call { command: "item.move".into(), args: json!({ "ids": [uuid], "dx": 5_000_000 }) }] }).unwrap();
    s.agent_events();
    let ghost = s.agents.ghost.as_ref().unwrap();
    assert_eq!(ghost.revision, s.engine.as_ref().unwrap().revision());
    assert_eq!(ghost.moved[0].1.anchor.x - first.x, 5_000_000, "the ghost shows the move on top of the user's edit");
    s.settle_proposal(true);
    assert!(answer.try_recv().is_err() && s.agents.pending.is_some(), "the first accept after the user's edit shows the proposal again");
    std::fs::remove_dir_all(dir).unwrap();
}

fn u1_uuid(s: &State) -> String {
    let engine = s.engine.as_ref().unwrap();
    let index = engine.ax().names().part("U1").unwrap() as usize;
    engine.design().board.as_ref().unwrap().1.footprints[index].uuid.to_string()
}
