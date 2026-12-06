use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::mcp::Tool;
use crate::session::{Session, agent_tools};

struct Replay {
    session: Session,
    tools: Vec<Tool<Session>>,
    rows: Vec<(String, usize, usize)>,
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

impl Replay {
    fn on(project: &str, file: &str, test: &str) -> Option<Replay> {
        let dir = match std::env::var("KELVIN_BENCH_RUN") {
            Ok(run) => PathBuf::from(run).join("work"),
            Err(_) => {
                let reference = PathBuf::from(std::env::var("KELVIN_REF").ok()?).join("kicad/demos").join(project);
                let dir = std::env::temp_dir().join(format!("kelvin-replay-{test}-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&dir);
                copy_tree(&reference, &dir);
                dir
            }
        };
        let mut replay = Replay { session: Session::new(None), tools: agent_tools(), rows: Vec::new() };
        replay.call("open", json!({ "path": dir.join(file).to_string_lossy() }));
        Some(replay)
    }

    fn call(&mut self, tool: &str, args: Value) -> String {
        let request = args.to_string().len();
        let tool_def = self.tools.iter().find(|def| def.name == tool).expect("the tool exists");
        let text = match (tool_def.call)(&mut self.session, tool, args) {
            Ok(out) => out.text,
            Err(message) => message,
        };
        self.rows.push((tool.to_owned(), request, text.len()));
        text
    }

    fn report(&self, name: &str) {
        let calls = self.rows.len();
        let reply: usize = self.rows.iter().map(|row| row.2).sum();
        let request: usize = self.rows.iter().map(|row| row.1).sum();
        println!("replay {name}: {calls} calls, {request} B of requests, {reply} B of replies, about {} tokens", (request + reply) / 4);
        for (tool, request, reply) in &self.rows {
            println!("  {tool}: request {request} B, reply {reply} B");
        }
    }
}

#[test]
fn a_part_is_placed_routed_and_checked_in_three_calls() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "t01") else { return };
    let script = r#"
kelvin.apply({command: "board.place_footprint", args: {footprint: "Capacitor_SMD:C_0805_2012Metric", at: [mm(116.52), mm(108.8)], reference: "C50", value: "100nF", nets: {"1": "VCC", "2": "GND"}, side: "back", orientation: 180}});
kelvin.apply({command: "board.route", args: {from: "C50.1", to: "U2.14", net: "VCC"}});
return kelvin.drc.local({parts: ["C50"]});
"#;
    let answer = replay.call("execute", json!({ "code": script }));
    println!("{answer}");
    replay.call("save", json!({}));
    replay.report("t01");
    assert!(answer.contains("errors"), "{answer}");
}

#[test]
fn stitching_vias_are_one_edit_call() {
    let Some(mut replay) = Replay::on("multichannel", "multichannel_mixer.kicad_pro", "t04") else { return };
    let answer = replay.call("edit", json!({ "calls": [{ "command": "board.stitch_vias", "args": { "net": "GND", "spacing": "5mm", "offset": "2.5mm" } }] }));
    println!("{answer}");
    replay.call("save", json!({}));
    replay.report("t04");
    assert!(answer.contains("added: 6") && answer.contains("violations_before"), "{answer}");
    assert!(replay.rows.len() == 3 && replay.rows.iter().map(|row| row.2).sum::<usize>() < 2_000);
}

#[test]
fn a_footprint_is_swapped_and_checked_in_one_script() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "t03") else { return };
    let script = r#"
kelvin.apply([
  {command: "board.exchange_footprints", args: {mode: "change", match: "reference", pattern: "C6", footprint: "Capacitor_THT:C_Disc_D7.5mm_W5.0mm_P5.00mm"}},
  {command: "zone.fill", args: {}},
]);
return kelvin.drc.local({parts: ["C6"]});
"#;
    let answer = replay.call("execute", json!({ "code": script }));
    println!("{answer}");
    replay.report("t03");
}

#[test]
fn a_fabrication_package_is_one_script() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "t07") else { return };
    let answer = replay.call("execute", json!({ "code": "return kelvin.export.fab({house: 'jlcpcb', folder: 'fab'});" }));
    println!("{answer}");
    replay.report("t07");
}

#[test]
fn the_tool_list_and_the_instructions_are_sized() {
    let mut total = 0;
    for tool in agent_tools() {
        let size = serde_json::to_vec(&json!({ "name": tool.name, "description": tool.description, "inputSchema": tool.input_schema })).unwrap().len();
        println!("tool {}: {size} B", tool.name);
        total += size;
    }
    let instructions = kelvin_ax::codemode::INSTRUCTIONS.len();
    println!("tools/list {total} B, instructions {instructions} B, together {} B", total + instructions);
    assert!(total + instructions <= 6_800, "{total} + {instructions}");
}

#[test]
fn a_pair_that_does_not_fit_says_how_to_go_on() {
    let Some(mut replay) = Replay::on("stickhub", "StickHub.kicad_pro", "t06") else { return };
    let answer = replay.call("execute", json!({ "code": "return kelvin.apply('board.route_diff_pair', {from: 'U1.30', to: 'D23.2', layer: 'B.Cu'});" }));
    println!("{answer}");
    replay.report("t06");
    assert!(answer.contains("waypoints") && answer.contains("board.route"), "{answer}");
}

#[test]
fn a_fill_changes_only_the_zones() {
    let Some(mut replay) = Replay::on("multichannel", "multichannel_mixer.kicad_pro", "fill") else { return };
    let answer = replay.call("edit", json!({ "calls": [{ "command": "zone.fill", "args": {} }] }));
    println!("{answer}");
    replay.report("fill");
    assert!(answer.contains("changed: 2") && !answer.contains("footprint"), "{answer}");
}
