use std::path::PathBuf;
use std::sync::mpsc::{TryRecvError, channel};
use std::time::{Duration, Instant};

use kelvin_ax::do_tool::{self, Answer};
use serde_json::{Value, json};

use crate::shell::model::Proposal;
use crate::shell::{State, open};

const MOVE: &str = "const r = kelvin.footprint('U1'); kelvin.apply('item.move', {ids: [r.id], dx: mm(1)}); return r.reference";

struct Driven {
    s: State,
    accept: bool,
    cards: Vec<Proposal>,
    tools: Vec<String>,
    dir: PathBuf,
}

fn driven(test: &str, accept: bool) -> Driven {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos/pic_programmer");
    let dir = std::env::temp_dir().join(format!("kelvin-do-{test}-{}", std::process::id())).join("project");
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
        std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&dir.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.agents.sessions.push((1, "Probe".into(), 0.0));
    Driven { s, accept, cards: Vec::new(), tools: Vec::new(), dir }
}

fn through(driven: &mut Driven, tool: &str, args: Value) -> Result<Answer, String> {
    driven.tools.push(tool.to_owned());
    let (reply, answer) = channel();
    driven.s.agent_call(1, tool, &args, reply);
    let started = Instant::now();
    loop {
        driven.s.agent_events();
        driven.s.plugins_poll();
        driven.s.take_plugin_run();
        if let Some(card) = driven.s.doc.agent.proposal.clone() {
            driven.cards.push(card);
            driven.s.settle_proposal(driven.accept);
        }
        match answer.try_recv() {
            Ok(Ok(value)) => return Ok(Answer { text: value["text"].as_str().map_or_else(|| value.to_string(), str::to_owned), png_base64: Vec::new() }),
            Ok(Err(refusal)) => return Err(refusal),
            Err(TryRecvError::Disconnected) => panic!("{tool} dropped its reply"),
            Err(TryRecvError::Empty) => {}
        }
        assert!(started.elapsed() < Duration::from_secs(300), "{tool} did not answer");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn board(driven: &Driven) -> Vec<u8> {
    std::fs::read(driven.dir.join("pic_programmer.kicad_pcb")).unwrap()
}

fn placeless(text: &str, driven: &Driven) -> String {
    text.replace(&*driven.dir.parent().unwrap().file_name().unwrap().to_string_lossy(), "<test>")
}

fn both(test: &str, code: &str) -> (Driven, Driven, String) {
    let (mut legacy, mut new) = (driven(&format!("{test}-legacy"), false), driven(&format!("{test}-do"), false));
    let as_tool = through(&mut legacy, "execute", json!({ "code": code, "preview": false, "format": "json" })).expect_err("the legacy tool refuses");
    let as_do = do_tool::run(&mut new, through, json!({ "code": code, "save": true })).expect_err("do refuses");
    assert_eq!(placeless(&as_tool, &legacy), placeless(&as_do, &new));
    assert_eq!(legacy.cards, new.cards);
    assert!(!new.tools.iter().any(|tool| tool == "save"), "{:?}", new.tools);
    assert_eq!(board(&legacy), board(&new));
    (legacy, new, as_do)
}

#[test]
fn a_change_through_do_waits_on_the_same_card_and_is_refused_in_the_same_words() {
    let (_, new, refusal) = both("reject", MOVE);
    assert_eq!(new.cards.len(), 1);
    assert!(refusal.contains("rejected the proposal"), "{refusal}");
}

#[test]
fn a_file_written_after_a_change_is_refused_through_do_as_through_execute() {
    let code = MOVE.replace("return r.reference", "kelvin.export.fab({house: 'jlcpcb', folder: 'fab'}); return r.reference");
    let (legacy, new, refusal) = both("export", &code);
    assert!(refusal.contains("not accepted"), "{refusal}");
    assert!(new.cards.is_empty() && !legacy.dir.join("fab").exists() && !new.dir.join("fab").exists());
}

#[test]
fn a_write_outside_the_project_is_refused_through_do_as_through_execute() {
    let (_, new, _) = both("outside", "return kelvin.export.fab({house: 'jlcpcb', folder: '../outside'})");
    assert!(!new.dir.parent().unwrap().join("outside").exists());
}

#[test]
fn a_save_through_do_is_the_save_tool() {
    let (mut legacy, mut new) = (driven("save-legacy", false), driven("save-do", false));
    let as_tool = through(&mut legacy, "save", json!({ "format": "json" })).unwrap();
    let as_do = do_tool::run(&mut new, through, json!({ "save": true })).unwrap();
    assert_eq!(new.tools, ["summary", "save"]);
    let saved: Value = serde_json::from_str(&as_tool.text).unwrap();
    assert_eq!(kelvin_engine::ax::toon::to_string(&json!({ "saved": saved })), as_do.text);
    assert_eq!(board(&legacy), board(&new));
}

#[test]
fn an_accepted_change_through_do_has_the_card_of_execute_and_is_saved_after_the_user_said_yes() {
    let (mut legacy, mut new) = (driven("accept-legacy", true), driven("accept-do", true));
    let untouched = board(&new);
    through(&mut legacy, "execute", json!({ "code": MOVE, "preview": false, "format": "json" })).unwrap();
    let reply = do_tool::run(&mut new, through, json!({ "code": MOVE, "save": true, "verify": "none" })).unwrap().text;
    assert_eq!(legacy.cards, new.cards);
    assert_eq!(new.tools, ["execute", "save"], "{reply}");
    assert_ne!(board(&new), untouched);
}

const SHORT: &str = "const rows = kelvin.find({kind: 'pad', ref: 'U2', limit: 60}).pads; const a = rows.find(r => r.pad === 'U2.14'), b = rows.find(r => r.pad === 'U2.13'); kelvin.apply({command: 'board.add_track', args: {layer: 'F.Cu', start: [mm(a.x), mm(a.y)], end: [mm(b.x), mm(b.y)]}}); return 1;";

#[test]
fn an_accepted_change_that_adds_an_error_is_not_saved_by_that_call_or_the_next() {
    let mut new = driven("held-do", true);
    let untouched = board(&new);
    let first = do_tool::run(&mut new, through, json!({ "code": SHORT, "save": true })).unwrap().text;
    assert!(first.contains("an error is new"), "{first}");
    let second = do_tool::run(&mut new, through, json!({ "save": true })).unwrap().text;
    assert!(second.contains("an error is new"), "{second}");
    assert!(!new.tools.iter().any(|tool| tool == "save"), "{:?}", new.tools);
    assert_eq!(board(&new), untouched);
}

#[test]
fn a_preview_of_a_redo_is_refused_and_reaches_no_tool() {
    let mut new = driven("redo-preview", true);
    let untouched = board(&new);
    let refused = do_tool::run(&mut new, through, json!({ "undo": "redo", "preview": true, "save": true })).expect_err("do refuses");
    assert!(refused.contains("no preview") && new.tools.is_empty(), "{refused} {:?}", new.tools);
    assert_eq!(board(&new), untouched);
}

fn user_draws_over_the_edge(driven: &mut Driven) {
    let call = kelvin_engine::core::Call { command: "board.add_track".into(), args: json!({ "layer": "F.Cu", "start": [80_000_000, 43_000_000], "end": [80_000_000, 39_000_000] }) };
    driven.s.engine.as_mut().unwrap().apply_batch(&[call]).unwrap();
}

fn tracks(bytes: &[u8]) -> usize {
    String::from_utf8_lossy(bytes).matches("(segment").count()
}

const TITLE: &str = "kelvin.apply({command: 'board.set_page_settings', args: {title: 'agent'}}); return 1;";

fn the_user_draws_between_check_and_save(driven: &mut Driven, tool: &str, args: Value) -> Result<Answer, String> {
    if tool == "save" {
        user_draws_over_the_edge(driven);
    }
    through(driven, tool, args)
}

#[test]
fn attack3_an_edit_of_the_user_between_check_and_save_is_not_written() {
    let mut new = driven("c3-between", true);
    let clean = tracks(&board(&new));
    let reply = do_tool::run(&mut new, the_user_draws_between_check_and_save, json!({ "code": TITLE, "save": true }));
    println!("{reply:?}\ntools: {:?}", new.tools);
    assert_eq!(tracks(&board(&new)), clean, "a track with an edge error, drawn after the check, is on disk: {reply:?}");
}

fn the_user_opens_another_project_before_the_save(driven: &mut Driven, tool: &str, args: Value) -> Result<Answer, String> {
    if tool == "save" {
        let other = driven.dir.parent().unwrap().join("other");
        std::fs::create_dir_all(&other).unwrap();
        for entry in std::fs::read_dir(&driven.dir).unwrap().flatten().filter(|entry| entry.path().is_file()) {
            std::fs::copy(entry.path(), other.join(entry.file_name())).unwrap();
        }
        let opened = open::open(&other.join("pic_programmer.kicad_pro"), driven.s.look(), None).unwrap();
        driven.s.install(opened);
        user_draws_over_the_edge(driven);
    }
    through(driven, tool, args)
}

#[test]
fn attack3_the_save_of_a_do_does_not_write_a_project_it_never_checked() {
    let mut new = driven("c3-switch", true);
    let clean = tracks(&board(&new));
    let reply = do_tool::run(&mut new, the_user_opens_another_project_before_the_save, json!({ "code": TITLE, "save": true }));
    println!("{reply:?}\ntools: {:?}", new.tools);
    let other = std::fs::read(new.dir.parent().unwrap().join("other/pic_programmer.kicad_pcb")).unwrap();
    assert_eq!(tracks(&other), clean, "project B, never checked, was written with the user's unsaved error: {reply:?}");
}
