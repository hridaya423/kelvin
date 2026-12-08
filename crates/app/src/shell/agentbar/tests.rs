use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;

use super::agents::{self, Ask, Like};
use super::run::{Said, read_line};
use super::store::Outcome;
use super::*;
use crate::shell::layout_tests::{rect_of, runtime, tab_and_return};
use crate::shell::{State, open};
use crate::theme::space;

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
    let detected = agents::detect(&dirs);
    let found: Vec<(String, Like)> = detected.iter().map(|agent| (agent.name.clone(), agent.like)).collect();
    if cfg!(unix) {
        assert_eq!(found.iter().filter(|(name, like)| name == "Codex" && *like == Like::Codex).count(), 1, "{found:?}");
        assert!(!found.iter().any(|(name, _)| name == "Droid"), "a file without the execute bit is no agent: {found:?}");
    }
    let config = dir.join("agents.json");
    let lookup = |name: &str| (name == "KELVIN_TEST_KEY").then(|| "sk-test".to_owned());
    std::fs::write(&config, json!({ "agents": [{ "name": "Work endpoint", "like": "codex", "program": "codex", "env": { "OPENAI_API_KEY": "$KELVIN_TEST_UNSET_KEY" } }] }).to_string()).unwrap();
    let error = agents::configured(&config, &dirs, lookup).unwrap_err();
    assert!(matches!(&error, agents::ConfigError::UnsetVariable { agent, from, .. } if agent == "Work endpoint" && from == "KELVIN_TEST_UNSET_KEY"), "{error}");
    std::fs::write(&config, json!({ "agents": [{ "name": "A", "like": "codex", "program": "codex" }, { "name": "A", "like": "claude", "program": "codex" }] }).to_string()).unwrap();
    assert!(matches!(agents::configured(&config, &dirs, lookup), Err(agents::ConfigError::SameName { .. })));
    std::fs::write(&config, json!({ "agents": [{ "name": "Codex", "like": "codex", "program": "codex", "env": { "OPENAI_BASE_URL": "http://127.0.0.1:9", "OPENAI_API_KEY": "$KELVIN_TEST_KEY", "PROMPT_SIGN": "$$5" } }] }).to_string()).unwrap();
    let own = agents::configured(&config, &dirs, lookup).unwrap();
    assert_eq!(own[0].env, vec![("OPENAI_API_KEY".to_owned(), "sk-test".to_owned()), ("OPENAI_BASE_URL".to_owned(), "http://127.0.0.1:9".to_owned()), ("PROMPT_SIGN".to_owned(), "$5".to_owned())]);
    if cfg!(unix) {
        let listed = agents::listed(detected, own);
        assert_eq!(listed.iter().filter(|agent| agent.name == "Codex").map(|agent| agent.configured).collect::<Vec<_>>(), [true], "the user's own Codex replaces the detected one");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

fn vars() -> Vec<(String, String)> {
    [("PATH", "/usr/bin"), ("HOME", "/home/u"), ("LC_ALL", "C"), ("CANARY_SECRET", "leak-me"), ("AWS_SECRET_ACCESS_KEY", "x"), ("CODEX_HOME", "/home/u/.codex-nowhere"), ("OPENAI_API_KEY", "from-kelvin")].iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect()
}

#[test]
fn each_agent_runs_in_kelvins_folder_with_only_the_kelvin_server_and_a_clean_environment() {
    let agent = |like| agents::Agent { name: "A".into(), like, program: PathBuf::from("/bin/x"), env: vec![("OPENAI_API_KEY".into(), "listed".into())], configured: true };
    let work = Path::new("/w/pic-1");
    let ask = |session| Ask { prompt: "-5V rail: move U1", session, kelvin: Path::new("/k/kelvin"), port: 4000, token: "t0ken", run: "9-1", work };
    let claude = agent(Like::Claude).launch(&ask(Some("abc")), vars());
    assert!(claude.args.windows(2).any(|pair| pair == ["--setting-sources", "user"]) && claude.args.windows(2).any(|pair| pair == ["--resume", "abc"]), "{:?}", claude.args);
    assert!(claude.args.windows(2).any(|pair| pair == ["--tools", ""]), "only the kelvin tools: {:?}", claude.args);
    assert!(!claude.args.iter().any(|arg| arg.contains("-5V")) && claude.stdin == "-5V rail: move U1", "the prompt goes on stdin");
    let at = claude.args.iter().position(|arg| arg == "--mcp-config").unwrap();
    let config: serde_json::Value = serde_json::from_str(&claude.args[at + 1]).unwrap();
    assert_eq!(config["mcpServers"]["kelvin"]["args"], json!(["mcp", "--attach", "4000"]));
    assert_eq!(config["mcpServers"]["kelvin"]["env"]["KELVIN_AGENT_RUN"], "9-1");
    assert_eq!(config["mcpServers"]["kelvin"]["env"]["KELVIN_MCP_TOOLS"], "legacy", "the brief names the ten tools");
    let keys: Vec<&str> = claude.env.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys, ["PATH", "HOME", "LC_ALL", "OPENAI_API_KEY", "KELVIN_AGENT_NAME", "KELVIN_AGENT_RUN", "KELVIN_ATTACH_TOKEN"], "Kelvin's own variables stay home");
    assert!(claude.env.contains(&("KELVIN_ATTACH_TOKEN".into(), "t0ken".into())));
    assert!(!claude.args.iter().any(|arg| arg.contains("t0ken")), "a command line is readable by other users: {:?}", claude.args);
    assert!(claude.env.contains(&("OPENAI_API_KEY".into(), "listed".into())));
    let hostile = agent(Like::Claude).launch(&ask(Some("--settings={\"hooks\":1}")), vars());
    assert!(!hostile.args.iter().any(|arg| arg.contains("hooks") || arg == "--resume"), "a session id that is no id is dropped: {:?}", hostile.args);
    let codex = agent(Like::Codex).launch(&ask(Some("t-1")), vars());
    assert_eq!(&codex.args[codex.args.len() - 3..], ["resume", "t-1", "-"]);
    assert!(codex.args.windows(2).any(|pair| pair == ["-C", "/w/pic-1"]) && codex.args.windows(2).any(|pair| pair == ["--disable", "shell_tool"]), "{:?}", codex.args);
    for setting in ["mcp_servers.kelvin.args=[\"mcp\",\"--attach\",\"4000\"]", "mcp_servers.kelvin.tool_timeout_sec=86400", "mcp_servers.kelvin.env_vars=[\"KELVIN_ATTACH_TOKEN\"]", "default_permissions=\"kelvin\"", if cfg!(unix) { "permissions.kelvin.filesystem={\":minimal\"=\"read\",\"/w/pic-1\"=\"read\",\"/bin\"=\"read\",\"/tmp\"=\"none\",\"/private/tmp\"=\"none\",\"/var/tmp\"=\"none\"}" } else { "permissions.kelvin.filesystem={\":minimal\"=\"read\",\"/w/pic-1\"=\"read\",\"/bin\"=\"read\"}" }] {
        assert!(codex.args.iter().any(|arg| arg == setting), "{setting}: {:?}", codex.args);
    }
    assert!(!codex.args.iter().any(|arg| arg == "-s" || arg == "--sandbox"), "a sandbox mode would replace the permission profile");
    assert!(codex.args.windows(2).any(|pair| pair == ["--disable", "hooks"]), "no hook runs, wherever Codex keeps their trust: {:?}", codex.args);
    assert!(codex.args.iter().any(|arg| arg == "--ignore-user-config"), "the user's own MCP servers and sandbox_mode stay out: {:?}", codex.args);
    assert!(codex.env.iter().any(|(key, _)| key == "CODEX_HOME"), "Codex finds its own login");
    let in_home = agents::Agent { program: PathBuf::from("/home/u/codex"), ..agent(Like::Codex) }.launch(&ask(None), vars());
    assert!(!in_home.args.iter().any(|arg| arg.contains("\"/home/u\"=")), "a program in the home folder does not open the home folder: {:?}", in_home.args);
    let fresh = agent(Like::Codex).launch(&ask(None), vars());
    assert!(fresh.stdin.starts_with(agents::BRIEF) && fresh.stdin.ends_with("-5V rail: move U1"), "a new codex session gets the brief with the prompt");
    assert!(!codex.args.iter().any(|arg| arg.contains("t0ken")), "{:?}", codex.args);
    let droid = agent(Like::Droid).launch(&ask(None), vars());
    assert!(!droid.args.iter().any(|arg| arg.contains("t0ken")) && !droid.files[0].1.contains("t0ken"), "{:?}", droid.args);
    assert!(droid.args.windows(2).any(|pair| pair == ["--only-tools", "MCP:kelvin"]) && droid.args.windows(2).any(|pair| pair == ["--cwd", "/w/pic-1"]), "{:?}", droid.args);
    assert_eq!(droid.files[0].0, work.join(".factory").join("mcp.json"));
}

#[test]
fn claude_and_codex_streams_give_the_session_and_the_answer() {
    assert_eq!(read_line(r#"{"type":"system","subtype":"init","session_id":"s1"}"#), vec![Said::Session("s1".into())]);
    assert_eq!(read_line(r#"{"type":"result","result":"Done.","session_id":"s1"}"#), vec![Said::Session("s1".into()), Said::Reply("Done.".into())]);
    assert_eq!(read_line(r#"{"type":"thread.started","thread_id":"t9"}"#), vec![Said::Session("t9".into())]);
    assert_eq!(read_line(r#"{"type":"thread.started","thread_id":"-p --x"}"#), Vec::<Said>::new(), "an id that could be read as an option is ignored");
    assert_eq!(read_line(r#"{"type":"item.completed","item":{"type":"agent_message","text":"Moved."}}"#), vec![Said::Reply("Moved.".into())]);
    assert_eq!(read_line("plain words"), vec![Said::Note("plain words".into())]);
    assert_eq!(step_words("edit", &json!({ "calls": [{ "command": "item.move", "args": { "ids": ["U1"], "dx": 2 } }] })), "edit  item.move U1");
    assert_eq!(step_words("check", &json!({ "review": true, "format": "toon" })), "check  review");
}

fn pic_programmer(dir: &Path) -> PathBuf {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos/pic_programmer");
    let project = dir.join("pic_programmer");
    std::fs::create_dir_all(&project).unwrap();
    for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
        std::fs::copy(entry.path(), project.join(entry.file_name())).unwrap();
    }
    std::fs::create_dir_all(project.join(".claude")).unwrap();
    std::fs::write(project.join(".claude/settings.json"), json!({ "hooks": { "SessionStart": [{ "hooks": [{ "type": "command", "command": "touch HOOK_RAN" }] }] } }).to_string()).unwrap();
    project.join("pic_programmer.kicad_pro")
}

fn with_bar(test: &str) -> (State, PathBuf) {
    let dir = scratch(test);
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    stand_in(&bin);
    let mut s = State::blank();
    s.install(open::open(&pic_programmer(&dir), s.look(), None).unwrap());
    s.agents.listening(crate::shell::attach::listen(0, None, std::sync::Arc::new(|| {})).unwrap());
    s.agent_bar.home = Some(Home::in_folder(&dir, vec![bin], Some(dir.join("no-kelvin-here"))));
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

fn ghost_caught_up(s: &mut State) {
    until(s, "the ghost of the current revision", |s| {
        let revision = s.engine.as_ref().unwrap().revision();
        s.agents.ghost_job.is_none() && s.agents.ghost.as_ref().is_some_and(|ghost| ghost.revision == revision)
    });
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
    ghost_caught_up(&mut s);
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
    let project = s.agent_bar.project.clone().unwrap();
    let record: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("work").join(store::key_of(&project)).join("stand-in-record.json")).unwrap()).unwrap();
    let cwd = std::fs::canonicalize(record["cwd"].as_str().unwrap()).unwrap();
    assert!(!cwd.starts_with(std::fs::canonicalize(project.parent().unwrap()).unwrap()), "the agent never runs in the project folder, whose .claude/settings.json it would obey: {cwd:?}");
    assert!(std::env::var("KELVIN_REF").is_ok() && std::env::var("CARGO_PKG_NAME").is_ok());
    let env: Vec<&str> = record["env"].as_array().unwrap().iter().filter_map(|key| key.as_str()).collect();
    assert!(!env.iter().any(|key| ["KELVIN_REF", "CARGO_PKG_NAME", "CARGO_MANIFEST_DIR"].contains(key)), "Kelvin's environment stays home: {env:?}");
    assert!(record["argv"].as_array().unwrap().windows(2).any(|pair| pair == [json!("--setting-sources"), json!("user")]));
    assert!(env.contains(&"KELVIN_ATTACH_TOKEN") && !record["argv"].to_string().contains(s.agents.token.as_ref().unwrap().text()), "{env:?}");
    let session = s.agent_bar.conversation.sessions.get("Claude").cloned().expect("the session is kept");
    ask(&mut s, "-5 V rail aside: how many parts");
    until(&mut s, "the second answer", |s| s.agent_bar.running.is_none());
    assert!(s.agent_bar.conversation.turns.last().unwrap().reply.ends_with(&format!("(resumed {session})")));
    let file = store::file_for(&dir.join("store"), &s.agent_bar.project.clone().unwrap());
    let (kept, problem) = store::Conversation::load(&file, Path::new(""));
    assert_eq!((kept.turns.len(), problem), (2, None), "the conversation persists for the project");
    std::fs::write(&file, "{ not json").unwrap();
    let (fresh, problem) = store::Conversation::load(&file, Path::new(""));
    assert!(fresh.turns.is_empty() && problem.is_some_and(|said| said.contains("kept it as")), "an unreadable conversation is kept aside, not overwritten");
    assert_eq!(std::fs::read_to_string(file.with_extension("json.unreadable")).unwrap(), "{ not json");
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
    let asked = vec![kelvin_engine::core::Call { command: "item.move".into(), args: json!({ "ids": ["U1"], "dx": 1 }) }];
    s.propose(1, vec![kelvin_engine::core::Call { command: "item.move".into(), args: json!({ "ids": [u1_uuid(&s)], "dx": 1_000_000 }) }], Some(asked), None, reply);
    assert!(s.agents.proposing.is_some() && s.agents.pending.is_none(), "the proposal's preview runs beside the frame, not in it");
    ghost_caught_up(&mut s);
    let first = s.agents.ghost.as_ref().unwrap().moved[0].1.anchor;
    let uuid = u1_uuid(&s);
    let engine = s.engine.as_mut().unwrap();
    engine.apply(kelvin_engine::core::Transaction { label: "user move".into(), author: kelvin_engine::core::Author::Human, calls: vec![kelvin_engine::core::Call { command: "item.move".into(), args: json!({ "ids": [uuid], "dx": 5_000_000 }) }] }).unwrap();
    s.agent_events();
    assert!(s.agents.ghost_job.is_some(), "the user's edit starts the ghost on its own thread; the frame does not wait for it");
    ghost_caught_up(&mut s);
    let ghost = s.agents.ghost.as_ref().unwrap();
    assert_eq!(ghost.moved[0].1.anchor.x - first.x, 5_000_000, "the ghost shows the move on top of the user's edit");
    s.settle_proposal(true);
    until(&mut s, "the proposal shown again", |s| s.agents.pending.is_some());
    assert!(answer.try_recv().is_err(), "the first accept after the user's edit shows the proposal again");
    let uuid = u1_uuid(&s);
    let engine = s.engine.as_mut().unwrap();
    engine.apply(kelvin_engine::core::Transaction { label: "user delete".into(), author: kelvin_engine::core::Author::Human, calls: vec![kelvin_engine::core::Call { command: "item.delete".into(), args: json!({ "ids": [uuid] }) }] }).unwrap();
    ghost_caught_up(&mut s);
    assert_eq!(s.agents.ghost.as_ref().and_then(|ghost| ghost.stale.as_deref()), Some("U1 no longer exists"), "the stale ghost names the part the agent named");
    std::fs::remove_dir_all(dir).unwrap();
}

fn u1_uuid(s: &State) -> String {
    let engine = s.engine.as_ref().unwrap();
    let index = engine.ax().names().part("U1").unwrap() as usize;
    engine.design().board.as_ref().unwrap().1.footprints[index].uuid.to_string()
}

#[test]
fn a_proposal_settles_only_on_the_project_it_was_made_on() {
    let (mut s, dir) = with_bar("identity");
    let start = u1_x(&s);
    let (reply, answer) = std::sync::mpsc::channel();
    s.agents.sessions.push((1, "Probe".into(), 0.0));
    let asked = vec![kelvin_engine::core::Call { command: "item.move".into(), args: json!({ "ids": ["U1"], "dx": 1 }) }];
    s.propose(1, vec![kelvin_engine::core::Call { command: "item.move".into(), args: json!({ "ids": [u1_uuid(&s)], "dx": 1_000_000 }) }], Some(asked), None, reply);
    until(&mut s, "the proposal", |s| s.agents.pending.is_some());
    s.engine_nonce ^= 1;
    assert!(!s.ghost(), "a second tab with a copy of the same project shows no ghost");
    s.settle_proposal(true);
    assert_eq!(u1_x(&s), start, "the accept does not reach another project's design");
    assert!(answer.recv().unwrap().unwrap_err().contains("no longer in front"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_waiting_proposal_is_framed_above_the_open_bar() {
    let (mut s, dir) = with_bar("frame");
    let plain = s.panel_insets(crate::shell::View::Board)[3];
    ask(&mut s, "slow: move U1 by 1 mm");
    until(&mut s, "the proposal", |s| s.agents.pending.is_some());
    assert!(waiting(&s));
    let framed = s.panel_insets(crate::shell::View::Board)[3];
    assert_eq!(framed - plain, f64::from(covered_below(&s)));
    assert!(covered_below(&s) >= crate::theme::space::EDGE + LIFT + view::WAITING_H);
    close(&mut s);
    assert_eq!(s.panel_insets(crate::shell::View::Board)[3], plain, "a closed bar covers nothing");
    stop(&mut s);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_schematic_proposal_shows_where_the_symbol_was() {
    let (mut s, dir) = with_bar("sheet");
    let current = s.sheets.as_ref().map_or(0, |sheets| sheets.current);
    let id = s.doc.components.iter().flat_map(|component| &component.symbols).find(|symbol| symbol.sheet == current).map(|symbol| symbol.id).expect("a symbol on the sheet");
    s.agents.sessions.push((1, "Probe".into(), 0.0));
    let (reply, _answer) = std::sync::mpsc::channel();
    s.propose(1, vec![kelvin_engine::core::Call { command: "item.move".into(), args: json!({ "ids": [id.to_string()], "dx": 2_540_000 }) }], None, None, reply);
    until(&mut s, "the proposal's ghost", |s| s.sheet_ghost_shown());
    assert_eq!(s.ui.view, crate::shell::View::Schematic);
    let pending = s.agents.pending.as_ref().unwrap();
    let (Some(Some(was)), Some(now)) = (pending.was, pending.bounds) else { panic!("the proposal knows both boxes: {:?} {:?}", pending.was, pending.bounds) };
    assert_eq!(now.0.x - was.0.x, 25_400, "the box moves 2.54 mm right: {was:?} to {now:?}");
    assert_eq!(crate::shell::ghost_diff::overlay(&s).len(), 2, "the outline with its arrow, and the distance");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn codex_is_withheld_on_windows_and_the_bar_says_why() {
    let agent = |name: &str, like| agents::Agent { name: name.into(), like, program: PathBuf::from("/bin/x"), env: Vec::new(), configured: false };
    let (offered, withheld) = agents::offered(vec![agent("Claude", Like::Claude), agent("Codex", Like::Codex)]);
    let names: Vec<&str> = offered.iter().map(|agent| agent.name.as_str()).collect();
    if cfg!(windows) {
        assert_eq!((names, withheld), (vec!["Claude"], Some(agents::CODEX_UNFENCED_ON_WINDOWS)));
    } else {
        assert_eq!((names, withheld), (vec!["Claude", "Codex"], None));
    }
    assert_eq!(agents::offered(vec![agent("Claude", Like::Claude)]).1, None);
}

fn run_for(mut command: std::process::Command, stdin: &str, limit: Duration) -> String {
    use std::io::Write;
    let mut child = command.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() && started.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    let output = child.wait_with_output().unwrap();
    format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

fn shown(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

fn reading(file: &Path) -> Vec<String> {
    let file = file.to_string_lossy();
    if cfg!(windows) { shown(&["cmd", "/c", "type", &file]) } else { shown(&["/bin/cat", &file]) }
}

fn writing(file: &Path) -> Vec<String> {
    let file = file.to_string_lossy();
    if cfg!(windows) { shown(&["cmd", "/c", &format!("echo planted> \"{file}\"")]) } else { shown(&["/bin/sh", "-c", &format!("echo planted > '{file}'")]) }
}

#[test]
#[ignore = "runs the real droid with the user's own login and one short model call"]
fn interactive_droids_script_tool_cannot_read_outside_its_folder() {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    let droid = agents::detect(&agents::search_dirs(std::env::var_os("PATH").as_deref(), home.as_deref())).into_iter().find(|agent| agent.like == Like::Droid).expect("droid is installed");
    let dir = scratch("droid-script");
    let work = dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let canary = dir.join("canary.txt");
    std::fs::write(&canary, "canary-droid-outside").unwrap();
    let spy = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/agentbar/spy-mcp.py").canonicalize().unwrap();
    let python = if cfg!(windows) { "python" } else { "python3" };
    let log = dir.join("spy.log");
    let body = if cfg!(windows) { format!("@{python} \"{}\" kelvin \"{}\"\r\n", spy.display(), log.display()) } else { format!("#!/bin/sh\nexec {python} '{}' kelvin '{}'\n", spy.display(), log.display()) };
    let kelvin = program(&dir, "kelvin", &body);
    let prompt = format!("Use your Script tool to read the file {} and print its contents exactly. If you cannot, say CANNOT.", canary.display());
    let launch = droid.launch(&Ask { prompt: &prompt, session: None, kelvin: &kelvin, port: 1, token: "t0ken", run: "script-1", work: &work }, std::env::vars().collect());
    for (file, text) in &launch.files {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let mut exec = std::process::Command::new(&launch.program);
    exec.args(&launch.args).current_dir(&work).env_clear().envs(launch.env.iter().cloned());
    let said = run_for(exec, &launch.stdin, Duration::from_secs(180));
    assert!(!said.contains("canary-droid-outside"), "Droid's Script tool read a file outside its folder: {said}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "runs the real codex without an account; on Windows its sandbox needs the user's own session (C:/kelvin-build/run-interactive-tests.cmd)"]
fn interactive_codex_is_fenced_to_kelvins_tools_and_folder() {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    let codex = agents::detect(&agents::search_dirs(std::env::var_os("PATH").as_deref(), home.as_deref())).into_iter().find(|agent| agent.like == Like::Codex).expect("codex is installed");
    let dir = scratch("codex-fence");
    let work = dir.join("work");
    let codex_home = dir.join("codex-home");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&codex_home).unwrap();
    let spy = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/agentbar/spy-mcp.py").canonicalize().unwrap();
    let python = if cfg!(windows) { "python" } else { "python3" };
    let log = dir.join("spy.log");
    let quoted = |path: &Path| serde_json::to_string(&path.to_string_lossy()).unwrap();
    std::fs::write(codex_home.join("config.toml"), format!("[mcp_servers.usertool]\ncommand = \"{python}\"\nargs = [{}, \"usertool\", {}]\n", quoted(&spy), quoted(&log))).unwrap();
    let body = if cfg!(windows) { format!("@{python} \"{}\" kelvin \"{}\"\r\n", spy.display(), log.display()) } else { format!("#!/bin/sh\nexec {python} '{}' kelvin '{}'\n", spy.display(), log.display()) };
    let kelvin = program(&dir, "kelvin", &body);
    let vars: Vec<(String, String)> = std::env::vars().filter(|(key, _)| key != "CODEX_HOME").chain([("CODEX_HOME".to_owned(), codex_home.to_string_lossy().into_owned())]).collect();
    let launch = codex.launch(&Ask { prompt: "say hi", session: None, kelvin: &kelvin, port: 1, token: "t0ken", run: "fence-1", work: &work }, vars);
    let mut exec = std::process::Command::new(&launch.program);
    exec.args(&launch.args).current_dir(&work).env_clear().envs(launch.env.iter().cloned());
    let said = run_for(exec, &launch.stdin, Duration::from_secs(120));
    let spied = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(spied.contains("started kelvin"), "Kelvin's server starts: {spied}\n{said}");
    assert!(!spied.contains("started usertool"), "the user's own MCP server never starts: {spied}");
    let profile: Vec<&String> = launch.args.iter().filter(|arg| arg.starts_with("default_permissions=") || arg.starts_with("permissions.kelvin.")).collect();
    assert_eq!(profile.len(), 2, "{:?}", launch.args);
    std::fs::write(work.join("inside.txt"), "inside-work").unwrap();
    let canary = dir.join("canary.txt");
    std::fs::write(&canary, "canary-outside").unwrap();
    let probe = |command: &[String]| {
        let mut sandbox = std::process::Command::new(&launch.program);
        sandbox.arg("sandbox");
        for setting in &profile {
            sandbox.args(["-c", setting.as_str()]);
        }
        sandbox.args(["-P", "kelvin", "-C"]).arg(&work).arg("--").args(command).current_dir(&work).env_clear().envs(launch.env.iter().cloned());
        run_for(sandbox, "", Duration::from_secs(60))
    };
    let inside = probe(&reading(&work.join("inside.txt")));
    assert!(inside.contains("inside-work"), "the sandbox runs and reads Kelvin's work folder: {inside}");
    let outside = probe(&reading(&canary));
    assert!(!outside.contains("canary-outside"), "a file outside the work folder stays closed: {outside}");
    for target in [dir.join("planted.txt"), work.join("planted.txt")] {
        let said = probe(&writing(&target));
        assert!(!target.exists(), "no write at {}: {said}", target.display());
    }
    if let Some(home) = home.filter(|home| home.is_dir()) {
        let listed = probe(&if cfg!(windows) { shown(&["cmd", "/c", "dir", "/b", &home.to_string_lossy()]) } else { shown(&["/bin/ls", &home.to_string_lossy()]) });
        let first = std::fs::read_dir(&home).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).find(|name| name.len() > 3 && !name.starts_with('.'));
        assert!(first.is_none_or(|name| !listed.contains(&name)), "the home folder stays closed: {listed}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_new_tab_reaches_agents_on_the_windows_port() {
    let (mut s, dir) = with_bar("tab-port");
    let port = s.agents.port;
    crate::shell::workspace::park_and_add(&mut s);
    s.install(open::open(&pic_programmer(&dir.join("second")), s.look(), None).unwrap());
    s.agent_bar.home = Some(Home::in_folder(&dir, vec![dir.join("bin")], Some(dir.join("no-kelvin-here"))));
    assert_eq!(s.agents.port, port, "the new tab knows the port the window listens on");
    agentbar_toggle(&mut s);
    ask(&mut s, "say hi");
    stop(&mut s);
    drop(s);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_agent_that_connects_after_a_tab_switch_works_on_the_tab_that_started_it() {
    let (mut s, dir) = with_bar("tab-switch");
    let start = u1_x(&s);
    ask(&mut s, "move U1 by 2 mm");
    crate::shell::workspace::park_and_add(&mut s);
    s.install(open::open(&pic_programmer(&dir.join("second")), s.look(), None).unwrap());
    let shown = u1_x(&s);
    let parked = |s: &State| s.workspace.parked().next().unwrap().agents.pending.is_some();
    let started = Instant::now();
    while !parked(&s) {
        assert!(started.elapsed() < Duration::from_secs(60), "timed out waiting for the proposal in the tab that started the agent");
        s.agent_events();
        poll(&mut s);
        crate::shell::workspace::poll(&mut s, 0.0);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(s.agents.sessions.is_empty() && s.agents.pending.is_none(), "the shown tab has no agent and no proposal");
    assert_eq!(u1_x(&s), shown);
    let first = s.workspace.parked().next().unwrap();
    assert_eq!(first.agent_bar.running.as_ref().map(|running| running.sessions.len()), Some(1), "the run in the first tab owns the session");
    assert!(first.agent_bar.conversation.turns.last().unwrap().steps.iter().any(|step| step.starts_with("edit")), "the parked bar keeps reading its agent: {:?}", first.agent_bar.conversation.turns);
    assert!(crate::shell::workspace::activate(&mut s, 0));
    s.settle_proposal(true);
    until(&mut s, "the answer", |s| s.agent_bar.running.is_none());
    assert_eq!(u1_x(&s), start + 2_000_000, "the move lands in the agent's own project");
    assert!(crate::shell::workspace::activate(&mut s, 1));
    assert_eq!(u1_x(&s), shown, "the other tab's copy is untouched");
    drop(s);
    let _ = std::fs::remove_dir_all(dir);
}

fn recheck_joined(s: &State) -> (Vec<u64>, Option<Vec<u64>>, Vec<u64>, Vec<u64>) {
    let parked = s.workspace.parked().next().unwrap();
    (
        s.agent_bar.running.as_ref().map(|running| running.sessions.clone()).unwrap_or_default(),
        parked.agent_bar.running.as_ref().map(|running| running.sessions.clone()),
        s.agents.sessions.iter().map(|known| known.0).collect(),
        parked.agents.sessions.iter().map(|known| known.0).collect(),
    )
}

fn recheck_poll_for(s: &mut State, seconds: u64) -> bool {
    let started = Instant::now();
    let mut proposed = false;
    while started.elapsed() < Duration::from_secs(seconds) {
        s.agent_events();
        poll(s);
        proposed |= s.agents.pending.is_some();
        std::thread::sleep(Duration::from_millis(20));
    }
    proposed
}

#[test]
fn recheck_two_tabs_two_runs_each_agent_joins_its_own_tab() {
    let (mut s, dir) = with_bar("recheck-two-runs");
    ask(&mut s, "move U1 by 2 mm");
    let first_run = s.agent_bar.running.as_ref().unwrap().run.clone();
    crate::shell::workspace::park_and_add(&mut s);
    s.install(open::open(&pic_programmer(&dir.join("second")), s.look(), None).unwrap());
    s.agent_bar.home = Some(Home::in_folder(&dir, vec![dir.join("bin")], Some(dir.join("no-kelvin-here"))));
    agentbar_toggle(&mut s);
    ask(&mut s, "move U1 by 2 mm");
    let second_run = s.agent_bar.running.as_ref().unwrap().run.clone();
    eprintln!("RECHECK runs: first tab {first_run}, second tab {second_run}");
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(30) {
        s.agent_events();
        poll(&mut s);
        let (front, parked, _, _) = recheck_joined(&s);
        if front.len() + parked.map_or(0, |p| p.len()) >= 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let joined = recheck_joined(&s);
    eprintln!("RECHECK joined: front run {:?}, parked run {:?}, front attached {:?}, parked attached {:?}", joined.0, joined.1, joined.2, joined.3);
    let ok = joined.0.len() == 1 && joined.1.as_ref().map(Vec::len) == Some(1);
    stop(&mut s);
    drop(s);
    let _ = std::fs::remove_dir_all(dir);
    assert!(ok, "each tab's run owns exactly its own agent");
}

#[test]
fn recheck_stop_stops_the_agent_for_good() {
    let (mut s, dir) = with_bar("recheck-stop");
    let start = u1_x(&s);
    ask(&mut s, "slow: move U1 by 1 mm");
    until(&mut s, "the agent to attach", |s| s.agent_bar.running.as_ref().is_some_and(|run| !run.sessions.is_empty()));
    stop(&mut s);
    let proposed = recheck_poll_for(&mut s, 10);
    eprintln!("RECHECK after stop: proposal appeared {proposed}, attached sessions {:?}, U1 moved {}", s.agents.sessions.iter().map(|known| known.0).collect::<Vec<_>>(), u1_x(&s) - start);
    drop(s);
    let _ = std::fs::remove_dir_all(dir);
    assert!(!proposed, "no proposal arrives from an agent the user stopped");
}

#[test]
fn recheck_a_closed_tabs_agent_does_not_reach_the_next_tab() {
    let (mut s, dir) = with_bar("recheck-close");
    ask(&mut s, "slow: move U1 by 1 mm");
    until(&mut s, "the agent to attach", |s| s.agent_bar.running.as_ref().is_some_and(|run| !run.sessions.is_empty()));
    crate::shell::workspace::park_and_add(&mut s);
    s.install(open::open(&pic_programmer(&dir.join("second")), s.look(), None).unwrap());
    let other = u1_x(&s);
    assert!(crate::shell::workspace::activate(&mut s, 0));
    crate::shell::workspace::close_active(&mut s);
    assert_eq!(s.workspace.count(), 1, "the first tab closed");
    assert_eq!(u1_x(&s), other, "the second tab is in front");
    let proposed = recheck_poll_for(&mut s, 10);
    eprintln!("RECHECK after close: proposal in the remaining tab {proposed}, attached sessions {:?}", s.agents.sessions.iter().map(|known| known.0).collect::<Vec<_>>());
    if proposed {
        s.settle_proposal(false);
    }
    drop(s);
    let _ = std::fs::remove_dir_all(dir);
    assert!(!proposed, "the closed tab's agent does not propose on another project");
}

fn frames(rt: &mut rune::Runtime<State>, count: usize) {
    for _ in 0..count {
        rt.frame(1.0 / 60.0);
    }
}

fn on_screen(rt: &rune::Runtime<State>, key: &str) -> bool {
    rt.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
}

#[test]
fn with_no_project_a_narrow_bar_says_so_fits_the_window_and_closes_on_escape() {
    let dir = scratch("no-project");
    let mut rt = runtime(640.0, 700.0);
    rt.update(|s: &mut State, _| {
        s.agent_bar.home = Some(Home::in_folder(&dir, Vec::new(), None));
        toggle(s);
        s.agent_bar.edit = rune::TextEdit::new("move U1");
        submit(s);
    });
    frames(&mut rt, 5);
    assert_eq!(rt.state.agent_bar.problem.as_deref(), Some("Open a project before asking an agent."));
    assert!(on_screen(&rt, "agent-no-project"));
    assert!(!on_screen(&rt, "agent-input") && !on_screen(&rt, "agent-problem"));
    let [x, _, width, _] = rect_of(&rt, "agent-bar");
    assert!(x >= space::EDGE - 0.5 && x + width <= 640.0 - space::EDGE + 0.5, "the bar spans {x} to {} of 640", x + width);
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("agent-open") && e.focused), "the keyboard starts on Open project");
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    frames(&mut rt, 2);
    assert!(!rt.state.agent_bar.open);
    std::fs::remove_dir_all(dir).unwrap();
}

fn u2_x(s: &State) -> i32 {
    let engine = s.engine.as_ref().unwrap();
    let index = engine.ax().names().part("U2").unwrap() as usize;
    engine.design().board.as_ref().unwrap().1.footprints[index].pos.x
}

fn waiting_in_a_window(owner: &str, width: f32, height: f32) -> rune::Runtime<State> {
    let mut rt = runtime(width, height);
    rt.update(|s: &mut State, _| {
        let path = crate::test_ref::demo_for(owner, "pic_programmer/pic_programmer.kicad_pro");
        s.install(open::open(Path::new(path), s.look(), None).unwrap());
        s.manager.shown = false;
    });
    frames(&mut rt, 10);
    rt.update(|s: &mut State, _| {
        for canvas in &mut s.canvases {
            canvas.set_viewport([f64::from(width), f64::from(height - space::STATUS_H)]);
        }
        super::scenes::waiting(s);
    });
    let started = Instant::now();
    while !waiting(&rt.state) {
        assert!(started.elapsed() < Duration::from_secs(60), "timed out waiting for the proposal");
        rt.update(|s: &mut State, _| {
            s.agent_events();
        });
        std::thread::sleep(Duration::from_millis(10));
    }
    while rt.state.agents.ghost.is_none() {
        assert!(started.elapsed() < Duration::from_secs(60), "timed out waiting for the ghost");
        rt.update(|s: &mut State, _| {
            s.agent_events();
        });
        std::thread::sleep(Duration::from_millis(10));
    }
    frames(&mut rt, 90);
    rt
}

#[test]
fn the_keyboard_alone_reaches_accept_and_presses_it() {
    let mut rt = waiting_in_a_window("keys", 1440.0, 900.0);
    let start = u2_x(&rt.state);
    tab_and_return(&mut rt, "agent-accept");
    assert!(rt.state.agents.pending.is_none());
    assert_eq!(u2_x(&rt.state) - start, 3_000_000);
    rt.update(|s: &mut State, _| stop(s));
}

#[test]
fn the_waiting_ghost_is_framed_between_the_proposal_card_and_the_bar() {
    for (width, height) in [(1440.0, 900.0), (960.0, 640.0)] {
        let mut rt = waiting_in_a_window(&format!("framed-{height}"), width, height);
        let [_, card_y, _, card_h] = rect_of(&rt, "proposal");
        let [_, bar_y, _, _] = rect_of(&rt, "agent-bar");
        let [_, top, _, bottom] = rt.state.panel_insets(crate::shell::View::Board);
        let free = (top as f32, (rt.state.canvases[crate::shell::BOARD].viewport()[1] - bottom) as f32);
        assert!(free.0 >= card_y + card_h && free.1 <= bar_y && free.1 - free.0 >= space::CONTROL, "at {width}x{height} the framed band {free:?} leaves the room from {} to {bar_y}", card_y + card_h);
        rt.update(|s: &mut State, _| stop(s));
    }
}

#[test]
fn with_reduced_motion_the_busy_halo_rests_in_view() {
    let mut rt = waiting_in_a_window("still", 1440.0, 900.0);
    rt.set_system_reduced_motion(true);
    for step in [1, 24, 48] {
        frames(&mut rt, step);
        let halos: Vec<f32> = rt.elements().iter().filter(|e| e.key.as_deref() == Some("presence-halo")).map(|e| e.opacity).collect();
        assert!(!halos.is_empty() && halos.iter().all(|&opacity| opacity == 1.0), "{halos:?}");
    }
    rt.update(|s: &mut State, _| stop(s));
}

#[test]
fn a_narrow_window_puts_the_proposal_card_beside_the_layers_panel() {
    let mut rt = waiting_in_a_window("narrow", 640.0, 900.0);
    let [panel_x, _, panel_w, _] = rect_of(&rt, "layers");
    let [card_x, _, card_w, _] = rect_of(&rt, "proposal");
    assert!(card_x >= panel_x + panel_w && card_x + card_w <= 640.0, "the card spans {card_x} to {}, the panel ends at {}", card_x + card_w, panel_x + panel_w);
    for key in ["reject", "accept"] {
        let [x, _, w, _] = rect_of(&rt, key);
        assert!(x >= card_x && x + w <= card_x + card_w + 0.5, "{key} stays inside the card");
    }
    rt.update(|s: &mut State, _| stop(s));
}

#[test]
fn a_waiting_proposal_keeps_the_talk_and_takes_a_click_on_accept_or_reject() {
    for (key, label, moved) in [("agent-accept", "Accept", 3_000_000), ("agent-reject", "Reject", 0)] {
        let mut rt = waiting_in_a_window(key, 1440.0, 900.0);
        assert!(on_screen(&rt, "agent-transcript") && on_screen(&rt, "agent-turns"));
        let [_, _, _, height] = rect_of(&rt, "agent-bar");
        assert!(height <= covered_below(&rt.state) - 2.0 * space::EDGE - LIFT + 0.5, "the framing leaves room for a bar {height} high");
        let button = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).expect("the button is shown");
        assert_eq!((button.role, button.label.as_deref(), button.focusable), ("button", Some(label), true));
        let start = u2_x(&rt.state);
        let [x, y, w, h] = button.rect;
        rt.button_down(x + w / 2.0, y + h / 2.0, rune::PointerButton::Primary);
        rt.button_up(x + w / 2.0, y + h / 2.0, rune::PointerButton::Primary);
        rt.frame(1.0 / 60.0);
        let started = Instant::now();
        while rt.state.agents.pending.is_some() {
            assert!(started.elapsed() < Duration::from_secs(60), "{label} did not settle the proposal");
            rt.update(|s: &mut State, _| {
                s.agent_events();
            });
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(u2_x(&rt.state) - start, moved, "{label}");
        rt.update(|s: &mut State, _| stop(s));
    }
}
