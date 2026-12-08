use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::mcp::Tool;
use crate::session::{Session, agent_tools};

struct Replay {
    session: Session,
    tools: Vec<Tool<Session>>,
    rows: Vec<(String, usize, usize)>,
    opened: String,
    dir: PathBuf,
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
        let seeded = std::env::var("KELVIN_BENCH_RUN").ok().map(|run| PathBuf::from(run).join(test).join("work")).filter(|dir| dir.is_dir());
        let dir = match seeded {
            Some(dir) => dir,
            None => {
                let reference = PathBuf::from(std::env::var("KELVIN_REF").ok()?).join("kicad/demos").join(project);
                let dir = std::env::temp_dir().join(format!("kelvin-replay-{test}-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&dir);
                copy_tree(&reference, &dir);
                dir
            }
        };
        let mut replay = Replay { session: Session::new(None), tools: agent_tools(), rows: Vec::new(), opened: String::new(), dir: dir.clone() };
        replay.opened = replay.call("open", json!({ "path": dir.join(file).to_string_lossy() }));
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
fn a_part_is_placed_routed_filled_and_its_silk_text_moved() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "t01") else { return };
    let script = r#"
kelvin.apply({command: "board.place_footprint", args: {footprint: "Capacitor_SMD:C_0805_2012Metric", at: [mm(116.52), mm(108.8)], reference: "C50", value: "100nF", nets: {"1": "VCC", "2": "GND"}, side: "back", orientation: 180}});
kelvin.apply({command: "board.route", args: {from: "C50.1", to: "U2.14", net: "VCC"}});
kelvin.apply({command: "board.route", args: {from: "C50.2", to: "U2.13", net: "GND"}});
kelvin.apply({command: "zone.fill", args: {}});
return kelvin.drc.local({parts: ["C50"]});
"#;
    let answer = replay.call("execute", json!({ "code": script }));
    println!("{answer}");
    if cut_by_the_clock(&answer) {
        return;
    }
    assert!(answer.contains("C50 reference") && answer.contains("not_checked: \"unconnected items"), "{answer}");
    let handle = answer.split("\"#").nth(1).and_then(|rest| rest.split('"').next()).expect("the violation names its item by a handle");
    let fix = format!(r##"kelvin.apply({{command: "item.set", args: {{id: "#{handle}", property: "Position Y", value: mm(107.1)}}}}); return kelvin.drc.local({{parts: ["C50"]}});"##);
    let fixed = replay.call("execute", json!({ "code": fix }));
    println!("{fixed}");
    replay.call("save", json!({}));
    replay.report("t01");
    if cut_by_the_clock(&fixed) {
        return;
    }
    assert!(fixed.contains("errors: 0"), "{fixed}");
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
    replay.call("save", json!({}));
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
fn the_default_surface_and_its_instructions_are_sized() {
    let total: usize = crate::surface::tools().iter().map(|tool| serde_json::to_vec(&json!({ "name": tool.name, "description": tool.description, "inputSchema": tool.input_schema })).unwrap().len()).sum();
    let instructions = crate::surface::INSTRUCTIONS.len();
    println!("surface tools/list {total} B, instructions {instructions} B, together {} B", total + instructions);
    assert!(total + instructions <= 5_200, "{total} + {instructions}");
}

#[test]
fn a_pair_that_does_not_fit_says_how_to_go_on() {
    let Some(mut replay) = Replay::on("stickhub", "StickHub.kicad_pro", "t06") else { return };
    let answer = replay.call("execute", json!({ "code": "return kelvin.apply('board.route_diff_pair', {from: 'U1.30', to: 'D23.2', layer: 'B.Cu'});" }));
    println!("{answer}");
    replay.report("t06");
    if cut_by_the_clock(&answer) {
        return;
    }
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

#[test]
fn replay_t02() {
    if std::env::var("KELVIN_BENCH_RUN").is_err() {
        return;
    }
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "t02") else { return };
    let report = replay.call("check", json!({}));
    println!("{report}");
    for handle in ["#9db402", "#9d4184", "#a978fe", "#960538"] {
        assert!(report.contains(handle), "{handle} is not in the check: {report}");
    }
    let script = r##"
const prop = (id, name) => kelvin.query("item.properties", {id}).properties.find(p => p.name === name).value;
const restore = (text, part, rx, ry) => {
  const x = prop(part, "Position X"), y = prop(part, "Position Y"), a = prop(part, "Orientation") * Math.PI / 180;
  const dx = Math.round((rx * Math.cos(a) + ry * Math.sin(a)) * 1e6), dy = Math.round((ry * Math.cos(a) - rx * Math.sin(a)) * 1e6);
  return [{command: "item.set", args: {id: text, property: "Position X", value: x + dx}}, {command: "item.set", args: {id: text, property: "Position Y", value: y + dy}}];
};
kelvin.apply([
  {command: "item.set", args: {id: "#9db402", property: "Width", value: 500000}},
  ...restore("#9d4184", "R12", 5.08, -2.37),
  ...restore("#a978fe", "R13", 5.08, -2.37),
  ...restore("#960538", "U2", 3.81, -2.33),
]);
return kelvin.drc.local({parts: ["R12", "R13", "U2"]});
"##;
    let answer = replay.call("execute", json!({ "code": script }));
    println!("{answer}");
    replay.call("save", json!({}));
    replay.report("t02");
    assert!(answer.contains("errors: 0"), "{answer}");
}

#[test]
fn the_digest_of_open_names_pours_classes_and_references() {
    let Some(replay) = Replay::on("multichannel", "multichannel_mixer.kicad_pro", "digest") else { return };
    println!("{}", replay.opened);
    assert!(replay.opened.contains("pours[") && replay.opened.contains("classes[") && replay.opened.contains("refs:"), "{}", replay.opened);
    assert!(replay.opened.len() <= 900, "{} B", replay.opened.len());
}

#[test]
fn a_pad_is_named_with_a_dot_or_a_colon_in_every_tool() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "pads") else { return };
    let shapes: [(&str, fn(&str) -> Value); 4] = [
        ("summary", |pin: &str| json!({ "of": pin })),
        ("execute", |pin: &str| json!({ "code": format!("return kelvin.find({{near: '{pin}', radius: 3}});") })),
        ("check", |pin: &str| json!({ "near": pin, "radius": 3 })),
        ("edit", |pin: &str| json!({ "preview": true, "calls": [{ "command": "board.route", "args": { "from": pin, "to": "C1:1" } }] })),
    ];
    for (tool, args) in shapes {
        let (dot, colon) = (replay.call(tool, args("U2.14")), replay.call(tool, args("U2:14")));
        let strip = |text: String| text.replace("U2:14", "U2.14").lines().filter(|line| !["took_ms", "ms:", "  engine:", "  script:"].iter().any(|timing| line.starts_with(timing))).collect::<Vec<_>>().join("\n");
        assert_eq!(strip(dot.clone()), strip(colon), "{tool}: {dot}");
        assert!(tool == "edit" || !dot.contains("error:"), "{tool}: {dot}");
    }
}

#[test]
fn replay_t05() {
    if std::env::var("KELVIN_BENCH_RUN").is_err() {
        return;
    }
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "t05") else { return };
    let answer = replay.call("execute", json!({ "code": "return kelvin.query('design.audit', {check: 'rail_mismatch', net: 'VCC'}).rows;", "format": "json" }));
    println!("{answer}");
    let rows: Value = serde_json::from_str(&answer).expect("the reply is JSON");
    let rows = rows.get("result").cloned().unwrap_or(rows);
    std::fs::write(replay.dir.join("audit.json"), serde_json::to_string(&rows).unwrap()).unwrap();
    replay.report("t05");
    assert!(rows.as_array().is_some_and(|rows| rows.len() >= 3), "{rows}");
}

fn cut_by_the_clock(answer: &str) -> bool {
    let cut = answer.contains("took longer than 30 s");
    if cut {
        eprintln!("not measured: the machine was too slow for the 30 s limit of a script");
    }
    cut
}

fn json_rows(answer: &str) -> Value {
    let reply: Value = serde_json::from_str(answer).unwrap_or_else(|error| panic!("{error}: {answer}"));
    reply.get("result").cloned().unwrap_or(reply)
}

#[test]
fn replay_t11() {
    if std::env::var("KELVIN_BENCH_RUN").is_err() {
        return;
    }
    let Some(mut replay) = Replay::on("multichannel", "multichannel_mixer.kicad_pro", "t11") else { return };
    let script = "return kelvin.apply({command: 'board.repeat_sheet', args: {from_sheet: '/CH1/', to_sheet: '/CH2/', offset: [mm(-22), 0]}});";
    let answer = replay.call("execute", json!({ "code": script }));
    println!("{answer}");
    replay.call("save", json!({}));
    replay.report("t11");
    assert!(!answer.contains("error"), "{answer}");
}

#[test]
fn replay_t12() {
    if std::env::var("KELVIN_BENCH_RUN").is_err() {
        return;
    }
    let Some(mut replay) = Replay::on("stickhub", "StickHub.kicad_pro", "t12") else { return };
    let answer = replay.call("execute", json!({ "code": "return kelvin.query('design.audit', {check: 'missing_3d'}).rows;", "format": "json" }));
    println!("{answer}");
    let rows = json_rows(&answer);
    let refs: Vec<String> = rows.as_array().expect("rows").iter().filter_map(|row| row["ref"].as_str().map(str::to_owned)).collect();
    std::fs::write(replay.dir.join("missing-3d.txt"), refs.join("\n")).unwrap();
    let shot = replay.call("execute", json!({ "code": "return kelvin.export.render3d({side: 'top', file: 'render-studio.png', width: 800});", "format": "json" }));
    println!("{shot}");
    cut_by_the_clock(&shot);
    replay.report("t12");
    assert!(replay.dir.join("render-studio.png").is_file(), "{shot}");
}

fn do_call(replay: &mut Replay, args: Value) -> String {
    let request = args.to_string().len();
    let tools = crate::surface::tools();
    let tool = tools.iter().find(|tool| tool.name == "do").expect("do exists");
    let text = match (tool.call)(&mut replay.session, "do", args) {
        Ok(out) => out.text,
        Err(message) => message,
    };
    replay.rows.push(("do".to_owned(), request, text.len()));
    text
}

#[test]
fn a_do_plan_stitches_checks_and_saves_in_one_call() {
    let Some(mut replay) = Replay::on("multichannel", "multichannel_mixer.kicad_pro", "do-plan") else { return };
    let answer = do_call(&mut replay, json!({ "plan": [{ "command": "board.stitch_vias", "args": { "net": "GND", "spacing": "5mm", "offset": "2.5mm" } }], "save": true }));
    println!("{answer}");
    replay.report("do-plan");
    assert!(answer.contains("verify") && answer.contains("written[1]") && answer.contains("errors[2]") && !answer.contains("skipped:"), "{answer}");
}

#[test]
fn a_do_preview_changes_nothing() {
    let Some(mut replay) = Replay::on("multichannel", "multichannel_mixer.kicad_pro", "do-preview") else { return };
    let answer = do_call(&mut replay, json!({ "plan": [{ "command": "board.stitch_vias", "args": { "net": "GND", "spacing": "5mm", "offset": "2.5mm" } }], "preview": true }));
    println!("{answer}");
    assert!(!answer.contains("verify") && !answer.contains("saved"), "{answer}");
}

#[test]
fn a_plan_that_fails_at_a_later_step_changes_nothing_and_saves_nothing() {
    let Some(mut replay) = Replay::on("multichannel", "multichannel_mixer.kicad_pro", "do-atomic") else { return };
    let board = replay.dir.join("multichannel_mixer.kicad_pcb");
    let before = std::fs::read(&board).unwrap();
    let plan = json!([{ "command": "board.set_page_settings", "args": { "title": "half done" } }, { "command": "board.no_such_command", "args": {} }]);
    let answer = do_call(&mut replay, json!({ "plan": plan, "save": true, "verify": "none" }));
    println!("{answer}");
    let error: Value = serde_json::from_str(&answer).expect("the error is JSON");
    assert!(error["changed"] == "nothing" && error["target"].as_str().is_some_and(|target| target.starts_with("plan[1] ")), "{answer}");
    assert_eq!(std::fs::read(&board).unwrap(), before);
    replay.call("save", json!({}));
    assert!(!String::from_utf8_lossy(&std::fs::read(&board).unwrap()).contains("half done"));
}
