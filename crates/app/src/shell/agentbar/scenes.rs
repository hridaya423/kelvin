use std::path::PathBuf;

use kelvin_engine::core::Call;
use serde_json::json;

use super::super::{State, View};
use super::agents::{Agent, Like};
use super::store::{Outcome, Turn};
use super::{Home, toggle};

fn agent(like: Like, name: &str) -> Agent {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    Agent { name: name.to_owned(), like, program: home.join(".local/bin").join(name.to_lowercase()), env: Vec::new(), configured: false }
}

fn opened(s: &mut State, agents: Vec<Agent>) {
    let store = std::env::temp_dir().join(format!("kelvin-agent-scene-{}", std::process::id()));
    s.agent_bar.home = Some(Home { store, dirs: Vec::new(), ..Home::of_this_computer() });
    s.agent_bar.agents = agents;
    toggle(s);
}

fn turn(prompt: &str, steps: &[&str], reply: &str, outcome: Outcome) -> Turn {
    Turn { agent: "Claude".into(), prompt: prompt.into(), steps: steps.iter().map(|step| (*step).to_owned()).collect(), reply: reply.into(), outcome }
}

pub fn empty(s: &mut State) {
    s.set_view(View::Board);
    opened(s, Vec::new());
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

pub fn ghost(s: &mut State) {
    s.set_view(View::Board);
    let Some(engine) = s.engine.as_ref() else { return };
    let Some((_, board)) = engine.design().board.as_ref() else { return };
    let part = |name: &str| engine.ax().names().part(name).ok().map(|index| board.footprints[index as usize].uuid.to_string());
    let Some(moved) = part("U2").or_else(|| board.footprints.first().map(|fp| fp.uuid.to_string())) else { return };
    s.agents.sessions.push((1, "Claude".into(), 0.0));
    let (reply, _) = std::sync::mpsc::channel();
    let asked = Call { command: "item.move".into(), args: json!({ "ids": ["U2"], "dx": 3 }) };
    s.propose(1, vec![Call { command: "item.move".into(), args: json!({ "ids": [moved], "dx": 3_000_000 }) }], Some(vec![asked]), None, reply);
    s.agent_status("edit".into());
}
