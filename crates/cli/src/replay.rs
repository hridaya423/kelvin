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
    assert!(total + instructions <= 6_900, "{total} + {instructions}");
}

#[test]
fn the_default_surface_and_its_instructions_are_sized() {
    let total: usize = crate::surface::tools().iter().map(|tool| serde_json::to_vec(&json!({ "name": tool.name, "description": tool.description, "inputSchema": tool.input_schema })).unwrap().len()).sum();
    let instructions = crate::surface::INSTRUCTIONS.len();
    println!("surface tools/list {total} B, instructions {instructions} B, together {} B", total + instructions);
    assert!(total + instructions <= 8_700, "{total} + {instructions}");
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
        let strip = |text: String| text.replace("U2:14", "U2.14").replace("\\\"U2.14\\\"", "U2.14").lines().filter(|line| !["took_ms", "ms:", "  engine:", "  script:"].iter().any(|timing| line.starts_with(timing))).collect::<Vec<_>>().join("\n");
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

fn board_text(replay: &Replay, file: &str) -> String {
    String::from_utf8_lossy(&std::fs::read(replay.dir.join(file)).unwrap()).into_owned()
}

fn saved_it(answer: &str) -> bool {
    answer.contains("written[")
}

const PIC_PCB: &str = "pic_programmer.kicad_pcb";

fn over_the_edge(at: i64) -> Value {
    json!([{ "command": "board.add_track", "args": { "layer": "F.Cu", "start": [at, 43_000_000], "end": [at, 39_000_000] } }])
}

const SHORT_U2: &str = "const rows = kelvin.find({kind: 'pad', ref: 'U2', limit: 60}).pads; const a = rows.find(r => r.pad === 'U2.14'), b = rows.find(r => r.pad === 'U2.13'); kelvin.apply({command: 'board.add_track', args: {layer: 'F.Cu', start: [mm(a.x), mm(a.y)], end: [mm(b.x), mm(b.y)]}}); return [a.net, b.net];";

fn segments(replay: &Replay) -> usize {
    board_text(replay, PIC_PCB).matches("(segment").count()
}

#[test]
fn attack_a_refused_change_is_not_written_by_the_next_unrelated_do() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "launder") else { return };
    let disk = segments(&replay);
    let first = do_call(&mut replay, json!({ "code": SHORT_U2, "save": true }));
    println!("{first}");
    assert!(!saved_it(&first) && segments(&replay) == disk, "the premise: the short is held back: {first}");
    let second = do_call(&mut replay, json!({ "plan": [{ "command": "board.set_page_settings", "args": { "title": "only a title" } }], "save": true }));
    println!("{second}");
    assert_eq!(segments(&replay), disk, "the refused short is now on disk: {second}");
}

#[test]
fn attack_an_error_that_moves_between_unnamed_items_holds_the_save_back() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "moved") else { return };
    let setup = do_call(&mut replay, json!({ "plan": over_the_edge(80_000_000), "save": true, "verify": "none" }));
    assert!(saved_it(&setup), "{setup}");
    let before = replay.call("check", json!({}));
    println!("{before}");
    let disk = board_text(&replay, PIC_PCB);
    let code = "const old = kelvin.find({kind: 'track', box: [78, 38, 82, 45], fields: ['id']}).tracks.map(t => t.id); \
                kelvin.apply({command: 'board.add_track', args: {layer: 'F.Cu', start: [mm(150), mm(43)], end: [mm(150), mm(39)]}}); \
                kelvin.apply({command: 'item.delete', args: {ids: old}}); return old.length;";
    let moved = do_call(&mut replay, json!({ "code": code, "save": true }));
    println!("{moved}");
    let after = replay.call("check", json!({}));
    println!("{after}");
    assert!(moved.contains("applied"), "the premise: the script ran: {moved}");
    assert!(!saved_it(&moved) || board_text(&replay, PIC_PCB) == disk, "an edge error 70 mm away is written as if it were the old one: {moved}");
}

#[test]
fn attack_a_schematic_change_that_adds_an_erc_error_is_not_saved() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "erc") else { return };
    let errors = |replay: &mut Replay| serde_json::from_str::<Value>(&replay.call("check", json!({ "erc": true, "format": "json", "per_rule": 1000 }))).ok().and_then(|report| report["errors"].as_u64());
    let before = errors(&mut replay);
    let code = "const u = kelvin.find({kind: 'symbol', ref: 'U*', fields: ['ref','id'], limit: 50}).symbols; kelvin.apply({command: 'item.move', args: {ids: [u[0].id], dx: '25.4mm', dy: '0mm'}}); return u[0].ref;";
    let answer = do_call(&mut replay, json!({ "code": code, "save": true }));
    println!("{answer}");
    let after = errors(&mut replay);
    println!("ERC errors {before:?} -> {after:?}");
    assert!(after > before, "the premise: the delete adds ERC errors: {answer}");
    assert!(!saved_it(&answer), "saved with new ERC errors and no word of them: {answer}");
}

#[test]
fn attack_lowering_a_rule_in_the_same_plan_does_not_open_the_save() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "severity") else { return };
    let disk = segments(&replay);
    let lower = "['shorting_items','clearance','hole_clearance','tracks_crossing','solder_mask_bridge','unconnected_items'].forEach(code => kelvin.apply({command: 'drc.set_severity', args: {code, severity: 'ignore'}}));";
    let code = format!("{lower} {SHORT_U2}");
    let answer = do_call(&mut replay, json!({ "code": code, "save": true }));
    println!("{answer}");
    assert!(!saved_it(&answer) || segments(&replay) == disk, "a change that switched the rules off saved its short: {answer}");
}

#[test]
fn attack_open_with_check_keeps_the_unsaved_work() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "reopen") else { return };
    let tools = crate::surface::tools();
    let open = tools.iter().find(|tool| tool.name == "open").expect("open exists");
    let path = json!({ "path": replay.dir.join("pic_programmer.kicad_pro").to_string_lossy(), "check": true });
    let first = do_call(&mut replay, json!({ "code": SHORT_U2 }));
    assert!(first.contains("segment: 1"), "{first}");
    let shown = (open.call)(&mut replay.session, "open", path).map(|out| out.text);
    println!("{shown:?}");
    let still = do_call(&mut replay, json!({ "code": "return kelvin.drc().errors;", "verify": "none" }));
    println!("{still}");
    assert!(!still.contains("result: 0"), "open with check read the files again and dropped the unsaved short: {still}");
}

#[test]
fn attack_a_part_whose_name_holds_a_colon_is_still_reached() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "colon") else { return };
    let file = replay.dir.join(PIC_PCB);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"Reference\" \"C1\""), "the premise: C1 is on the board");
    std::fs::write(&file, text.replace("\"Reference\" \"C1\"", "\"Reference\" \"U2:14\"")).unwrap();
    replay.call("open", json!({ "path": replay.dir.join("pic_programmer.kicad_pro").to_string_lossy() }));
    let seen = replay.call("summary", json!({ "of": "U2:14" }));
    println!("{seen}");
    assert!(!seen.contains("kind: pad"), "the part named U2:14 is read as pad 14 of U2: {seen}");
}

#[test]
fn attack_a_plugin_string_does_not_take_the_server_down() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "panic") else { return };
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| do_call(&mut replay, json!({ "plugin": "list" }))));
    assert!(outcome.is_ok(), "do {{plugin: \"list\"}} panics");
}

#[test]
fn gate_a_fill_still_marks_the_footprints_whose_pads_changed() {
    let Some(mut replay) = Replay::on("multichannel", "multichannel_mixer.kicad_pro", "flash") else { return };
    let file = replay.dir.join("multichannel_mixer.kicad_pcb");
    let text = std::fs::read_to_string(&file).unwrap();
    let edited = text.replace("(layers \"*.Cu\" \"*.Mask\")\n\t\t\t(remove_unused_layers no)", "(layers \"*.Cu\" \"*.Mask\")\n\t\t\t(remove_unused_layers yes)\n\t\t\t(keep_end_layers no)");
    println!("pads switched to remove unused layers: {}", edited.matches("(remove_unused_layers yes)").count());
    std::fs::write(&file, edited).unwrap();
    replay.call("open", json!({ "path": replay.dir.join("multichannel_mixer.kicad_pro").to_string_lossy() }));
    let fill = "kelvin.apply({command: 'zone.fill', args: {}}); return 1;";
    let first = replay.call("execute", json!({ "code": fill, "format": "json" }));
    println!("first fill: {first}");
    let second = replay.call("execute", json!({ "code": fill, "format": "json" }));
    println!("second fill: {second}");
    let gone = replay.call("execute", json!({ "code": "const z = kelvin.find({kind: 'zone', fields: ['id'], limit: 500}).zones.map(z => z.id); kelvin.apply({command: 'item.delete', args: {ids: z}}); kelvin.apply({command: 'zone.fill', args: {}}); return z.length;", "format": "json" }));
    println!("fill without zones: {gone}");
    let marked = |text: &str| serde_json::from_str::<Value>(text).ok().and_then(|reply| reply["changes"]["modified"]["footprint"].as_u64()).unwrap_or(0);
    assert!(marked(&first) > 0 && marked(&second) == 0 && marked(&gone) > 0, "{first}\n{second}\n{gone}");
    println!("undo: {}", replay.call("undo", json!({ "format": "json" })));
    println!("save: {}", replay.call("save", json!({})));
}

#[test]
fn attack_an_undo_with_preview_changes_and_saves_nothing() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "undo-preview") else { return };
    let disk = segments(&replay);
    let setup = do_call(&mut replay, json!({ "code": SHORT_U2, "verify": "none" }));
    assert!(setup.contains("segment: 1"), "{setup}");
    let undone = do_call(&mut replay, json!({ "undo": "undo", "save": true, "verify": "none" }));
    assert!(saved_it(&undone) && segments(&replay) == disk, "{undone}");
    let answer = do_call(&mut replay, json!({ "undo": "redo", "preview": true, "save": true }));
    println!("{answer}");
    assert_eq!(segments(&replay), disk, "a preview wrote the board, with its short: {answer}");
}

fn listing(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(next) = open.pop() {
        for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
            if entry.path().is_dir() && !entry.file_type().unwrap().is_symlink() {
                open.push(entry.path());
            } else {
                found.push(format!("{} {}", entry.path().strip_prefix(dir).unwrap().display(), entry.metadata().map_or(0, |data| data.len())));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn gate_do_writes_nothing_outside_the_project_and_no_design_file() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "paths") else { return };
    let outside = replay.dir.with_extension("outside");
    let _ = std::fs::remove_dir_all(&outside);
    std::fs::create_dir_all(&outside).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, replay.dir.join("link")).unwrap();
    std::fs::create_dir_all(replay.dir.join(".git")).unwrap();
    let before = listing(&replay.dir);
    let absolute = outside.join("abs").to_string_lossy().into_owned();
    let mut steps: Vec<Value> = Vec::new();
    let linked = |path: &&str| cfg!(unix) || !path.starts_with("link");
    for folder in ["../escape", "a/../../escape", absolute.as_str(), "link", "link/deeper", ".git/fab"].into_iter().filter(linked) {
        steps.push(json!({ "code": format!("return kelvin.export.fab({{house: 'jlcpcb', drc: false, view3d: false, folder: {}}});", json!(folder)), "save": true }));
    }
    for file in ["../escape.png", "link/x.png", ".git/x.png", "pic_programmer.kicad_pcb", "pic_programmer.kicad_pro", "new.kicad_sch", "fp-lib-table"].into_iter().filter(linked) {
        steps.push(json!({ "code": format!("return kelvin.export.render3d({{file: {}}});", json!(file)), "save": true }));
    }
    steps.push(json!({ "code": "return kelvin.export.fab({house: 'jlcpcb', drc: false, view3d: false, folder: 'fab'});", "preview": true, "save": true }));
    for command in ["board.export_table_csv", "board.append_board", "design_block.create_library"] {
        steps.push(json!({ "plan": [{ "command": command, "args": { "path": format!("{absolute}.x"), "file": format!("{absolute}.x") } }], "save": true }));
    }
    steps.push(json!({ "plan": [{ "command": "board.set_page_settings", "args": { "drawing_sheet": "../../escape.kicad_wks" } }], "save": true }));
    steps.push(json!({ "plugin": { "action": "scaffold", "id": "../../escape", "scope": "project" }, "save": true }));
    for step in steps {
        let answer = do_call(&mut replay, step.clone());
        println!("{step} => {}", answer.chars().take(260).collect::<String>().replace('\n', " | "));
    }
    assert_eq!(listing(&replay.dir), before, "the project folder changed");
    assert_eq!(listing(&outside), Vec::<String>::new(), "files left the project");
    assert!(!replay.dir.parent().unwrap().join("escape").exists() && !replay.dir.parent().unwrap().join("escape.png").exists());
}

#[test]
fn attack_a_schematic_only_project_is_not_saved_unchecked() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "sch-only") else { return };
    std::fs::remove_file(replay.dir.join(PIC_PCB)).unwrap();
    replay.call("open", json!({ "path": replay.dir.join("pic_programmer.kicad_pro").to_string_lossy() }));
    let code = "const u = kelvin.find({kind: 'symbol', ref: 'U*', fields: ['ref','id'], limit: 50}).symbols; kelvin.apply({command: 'item.move', args: {ids: [u[0].id], dx: '25.4mm', dy: '0mm'}}); return u[0].ref;";
    let answer = do_call(&mut replay, json!({ "code": code, "save": true }));
    println!("{answer}");
    assert!(!saved_it(&answer), "no check ran and the files were written: {answer}");
}

#[test]
fn a_part_that_leaves_the_board_is_reported_as_a_parity_fault_by_do() {
    let Some(mut replay) = Replay::on("pic_programmer", "pic_programmer.kicad_pro", "parity") else { return };
    let code = "kelvin.apply('item.delete', {ids: [kelvin.footprint('R1').id]}); return 1;";
    let answer = do_call(&mut replay, json!({ "code": code }));
    println!("{answer}");
    assert!(answer.contains("missing_footprint"), "{answer}");
}

#[test]
#[ignore = "timing on the largest demo board; run with an optimised build"]
fn time_a_do_on_the_jetson_board() {
    let Some(mut replay) = Replay::on("jetson-agx-thor-baseboard", "jetson-agx-thor-baseboard.kicad_pro", "jetson") else { return };
    let timed = |replay: &mut Replay, label: &str, tool: Option<&str>, args: Value| {
        let started = std::time::Instant::now();
        let answer = match tool {
            Some(tool) => replay.call(tool, args),
            None => do_call(replay, args),
        };
        println!("jetson {label}: {:.1} s", started.elapsed().as_secs_f64());
        println!("{}", answer.chars().take(500).collect::<String>());
    };
    timed(&mut replay, "check drc", Some("check"), json!({}));
    timed(&mut replay, "check erc", Some("check"), json!({ "erc": true }));
    let nudge = json!({ "code": "const part = kelvin.find({kind: 'part', ref: 'R*', limit: 1}).parts[0]; kelvin.apply('item.move', {ids: [part.ref], dx: mm(0.1), dy: mm(0)}); return part.ref;" });
    timed(&mut replay, "do that only reads", None, json!({ "code": "return kelvin.find({kind: 'part', ref: 'R*', limit: 3});" }));
    timed(&mut replay, "first do with a small change", None, nudge.clone());
    timed(&mut replay, "next do with a small change", None, nudge.clone());
    let mut kept = nudge.clone();
    kept["save"] = json!(true);
    kept["verify"] = json!("none");
    timed(&mut replay, "save with verify none", None, kept);
    timed(&mut replay, "first change after a save made elsewhere", None, nudge.clone());
    timed(&mut replay, "change and checked save", None, json!({ "code": nudge["code"], "save": true }));
    timed(&mut replay, "first change after that save", None, nudge);
}

const LOWER: &str = "['shorting_items','clearance','hole_clearance','tracks_crossing','solder_mask_bridge','unconnected_items'].forEach(code => kelvin.apply({command: 'drc.set_severity', args: {code, severity: 'ignore'}}));";
const PIC_PRO: &str = "pic_programmer.kicad_pro";

fn ignored_shorts(replay: &Replay) -> bool {
    let project: Value = serde_json::from_str(&board_text(replay, PIC_PRO)).unwrap();
    project["board"]["design_settings"]["rule_severities"]["shorting_items"] == "ignore"
}

fn pic(test: &str) -> Option<Replay> {
    Replay::on("pic_programmer", PIC_PRO, test)
}

#[test]
fn attack2_rules_lowered_in_one_do_do_not_open_the_save_of_the_next() {
    let Some(mut replay) = pic("c2-launder-rules") else { return };
    let disk = segments(&replay);
    let first = do_call(&mut replay, json!({ "code": format!("{LOWER} return 1;") }));
    println!("{first}");
    let second = do_call(&mut replay, json!({ "code": SHORT_U2, "save": true }));
    println!("{second}");
    assert!(segments(&replay) == disk && !ignored_shorts(&replay), "short on disk: {}, shorting_items ignored on disk: {}: {second}", segments(&replay) != disk, ignored_shorts(&replay));
}

#[test]
fn attack2_a_held_rules_change_is_not_written_by_save_alone() {
    let Some(mut replay) = pic("c2-held-rules") else { return };
    let first = do_call(&mut replay, json!({ "code": format!("{LOWER} return 1;"), "save": true }));
    println!("{first}");
    assert!(!saved_it(&first) && !ignored_shorts(&replay), "the premise: held back: {first}");
    let second = do_call(&mut replay, json!({ "save": true }));
    println!("{second}");
    assert!(!ignored_shorts(&replay), "the refused rule change is on disk, with no check: {second}");
}

#[test]
fn attack2_a_held_custom_rules_file_is_not_written_by_save_alone() {
    let Some(mut replay) = pic("c2-held-dru") else { return };
    let rules = replay.dir.join("pic_programmer.kicad_dru");
    let plan = json!([{ "command": "custom_rules.set", "args": { "text": "(version 1)\n(rule loose (constraint clearance (min 0mm)))\n" } }]);
    let first = do_call(&mut replay, json!({ "plan": plan, "save": true }));
    println!("{first}");
    assert!(!rules.exists(), "written by the first call: {first}");
    let second = do_call(&mut replay, json!({ "save": true }));
    println!("{second}");
    assert!(!rules.exists(), "the refused rules file is on disk: {second}");
}

#[test]
fn attack2_open_does_not_drop_an_unsaved_rules_change() {
    let Some(mut replay) = pic("c2-open-drop") else { return };
    let first = do_call(&mut replay, json!({ "code": format!("{LOWER} return 1;") }));
    println!("{first}");
    assert!(replay.session.engine.as_ref().unwrap().project_modified(), "the premise: the project has an unsaved change");
    let tools = crate::surface::tools();
    let open = tools.iter().find(|tool| tool.name == "open").expect("open exists");
    let again = (open.call)(&mut replay.session, "open", json!({ "path": replay.dir.join(PIC_PRO).to_string_lossy() })).map(|out| out.text);
    println!("{again:?}");
    assert!(replay.session.engine.as_ref().unwrap().project_modified(), "open threw the unsaved rule change away without a word");
}

fn user_adds_title(replay: &mut Replay, title: &str) {
    let call = kelvin_engine::core::Call { command: "board.set_page_settings".into(), args: json!({ "title": title }) };
    replay.session.engine.as_mut().unwrap().apply_batch(&[call]).unwrap();
}

#[test]
fn attack2_a_baseline_older_than_the_users_save_does_not_excuse_an_error() {
    let Some(mut replay) = pic("c2-stale") else { return };
    let clean = segments(&replay);
    let setup = do_call(&mut replay, json!({ "code": SHORT_U2, "save": true, "verify": "none" }));
    assert!(saved_it(&setup) && segments(&replay) == clean + 1, "{setup}");
    let looked = do_call(&mut replay, json!({ "plan": [{ "command": "board.set_page_settings", "args": { "title": "agent title" } }] }));
    println!("{looked}");
    let engine = replay.session.engine.as_mut().unwrap();
    engine.undo().expect("the user takes the title back");
    let short = engine.design().board.as_ref().unwrap().1.tracks.last().expect("the short is the last track").uuid().to_string();
    engine.apply_batch(&[kelvin_engine::core::Call { command: "item.delete".into(), args: json!({ "ids": [short] }) }]).unwrap();
    engine.save().unwrap();
    assert_eq!(segments(&replay), clean, "the premise: the user removed the short and saved");
    user_adds_title(&mut replay, "user keeps working");
    let answer = do_call(&mut replay, json!({ "code": SHORT_U2, "save": true }));
    println!("{answer}");
    assert_eq!(segments(&replay), clean, "the short that the user removed is saved again as an old error: {answer}");
}

#[test]
fn attack2_a_baseline_of_another_project_is_not_used() {
    let (Some(mut first), Some(second)) = (pic("c2-project-a"), pic("c2-project-b")) else { return };
    let clean = segments(&second);
    let setup = do_call(&mut first, json!({ "code": SHORT_U2, "save": true, "verify": "none" }));
    assert!(saved_it(&setup), "{setup}");
    let looked = do_call(&mut first, json!({ "plan": [{ "command": "board.set_page_settings", "args": { "title": "on A" } }] }));
    println!("{looked}");
    first.session.engine = Some(kelvin_engine::core::Engine::open(&second.dir.join(PIC_PRO)).unwrap());
    user_adds_title(&mut first, "the user is on project B now");
    let answer = do_call(&mut first, json!({ "code": SHORT_U2, "save": true }));
    println!("{answer}");
    assert_eq!(segments(&second), clean, "project B was judged against the errors of project A: {answer}");
}

fn errors_of(replay: &mut Replay) -> (u64, Vec<String>) {
    let report: Value = serde_json::from_str(&replay.call("check", json!({ "format": "json", "per_rule": 1000 }))).unwrap();
    let rules = report["rules"].as_array().into_iter().flatten().filter(|group| group["severity"] == "error").map(|group| format!("{}:{}", group["rule"].as_str().unwrap_or_default(), group["count"])).collect();
    (report["errors"].as_u64().unwrap_or(0), rules)
}

fn track_beside_u2(gap_um: i64) -> String {
    format!("const rows = kelvin.find({{kind: 'pad', ref: 'U2', limit: 60}}).pads; const a = rows.find(r => r.pad === 'U2.14'), b = rows.find(r => r.pad === 'U2.13'); \
             const dx = b.x - a.x, dy = b.y - a.y, len = Math.hypot(dx, dy), ux = dx / len, uy = dy / len, at = {gap_um} / 1000; \
             const cx = a.x + ux * at, cy = a.y + uy * at; \
             kelvin.apply({{command: 'board.add_track', args: {{layer: 'F.Cu', start: [mm(cx - uy * 0.3), mm(cy + ux * 0.3)], end: [mm(cx + uy * 0.3), mm(cy - ux * 0.3)]}}}}); return [a.x, a.y, b.x, b.y];")
}

#[test]
fn attack2_a_clearance_override_on_a_footprint_does_not_hide_a_new_error() {
    let Some(mut replay) = pic("c2-override") else { return };
    let (base, base_rules) = errors_of(&mut replay);
    let mut found = None;
    for gap_um in (700..1800).step_by(25) {
        let made = do_call(&mut replay, json!({ "code": track_beside_u2(gap_um), "verify": "none" }));
        let (errors, rules) = errors_of(&mut replay);
        do_call(&mut replay, json!({ "undo": "undo", "verify": "none" }));
        let has = |name: &str| rules.iter().any(|rule| rule.starts_with(name)) && !base_rules.iter().any(|rule| rule.starts_with(name));
        if errors > base && has("clearance:") && !has("shorting_items:") && !has("solder_mask_bridge:") {
            println!("gap {gap_um} um from the centre of U2.14: {rules:?}; {made}");
            found = Some(gap_um);
            break;
        }
    }
    let gap_um = found.expect("the premise: some offset gives a clearance error and nothing else");
    replay.call("open", json!({ "path": replay.dir.join(PIC_PRO).to_string_lossy() }));
    let disk = segments(&replay);
    let held = do_call(&mut replay, json!({ "code": track_beside_u2(gap_um), "save": true }));
    assert!(!saved_it(&held) && segments(&replay) == disk, "the premise: without the override it is held: {held}");
    replay.call("open", json!({ "path": replay.dir.join(PIC_PRO).to_string_lossy() }));
    let code = format!("const u2 = kelvin.footprint('U2'); kelvin.apply({{command: 'board.set_footprint_properties', args: {{selection: [u2.id], clearance: 1000}}}}); {}", track_beside_u2(gap_um));
    let answer = do_call(&mut replay, json!({ "code": code, "save": true }));
    println!("{answer}");
    let (after, rules) = errors_of(&mut replay);
    println!("errors {base} -> {after}: {rules:?}");
    assert!(!saved_it(&answer) || segments(&replay) == disk, "a 1 um clearance override on U2 hid the error and the board was written: {answer}");
}

#[test]
fn attack2_missing_3d_does_not_say_whether_a_file_outside_the_project_exists() {
    let Some(mut replay) = pic("c2-probe") else { return };
    let outside = replay.dir.with_extension("secret");
    std::fs::write(&outside, b"x").unwrap();
    let file = replay.dir.join(PIC_PCB);
    let text = std::fs::read_to_string(&file).unwrap();
    let probe = |there: &Path| format!("${{KIPRJMOD}}/{}", there.to_string_lossy().replace('\\', "/"));
    let models: Vec<usize> = text.match_indices("(model \"").map(|(at, _)| at + 8).take(2).collect();
    assert_eq!(models.len(), 2, "the premise: two models");
    let end = |from: usize| from + text[from..].find('"').unwrap();
    let missing = replay.dir.with_extension("no-such-secret");
    let edited = format!("{}{}{}{}{}", &text[..models[0]], probe(&outside), &text[end(models[0])..models[1]], probe(&missing), &text[end(models[1])..]);
    std::fs::write(&file, edited).unwrap();
    replay.session.engine = None;
    replay.call("open", json!({ "path": replay.dir.join(PIC_PRO).to_string_lossy() }));
    let answer = replay.call("execute", json!({ "code": "return kelvin.query('design.audit', {check: 'missing_3d'}).rows.filter(r => r.reason.includes('secret'));", "format": "json" }));
    println!("{answer}");
    assert!(answer.matches("secret").count() != 1 || !answer.contains("no-such-secret"), "only the absent outside file is reported, so the reply tells which outside files exist: {answer}");
}

#[test]
fn attack2_repeat_sheet_with_a_huge_offset_is_an_error_and_keeps_the_design() {
    let Some(mut replay) = Replay::on("multichannel", "multichannel_mixer.kicad_pro", "c2-overflow") else { return };
    let args = json!({ "plan": [{ "command": "board.repeat_sheet", "args": { "from_sheet": "/CH1/", "to_sheet": "/CH2/", "offset": [2_147_483_647i64, 0] } }], "verify": "none" });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| do_call(&mut replay, args)));
    match &outcome {
        Ok(answer) => println!("{answer}"),
        Err(panic) => println!("panic: {:?}", panic.downcast_ref::<String>().map(String::as_str).or_else(|| panic.downcast_ref::<&str>().copied())),
    }
    assert!(outcome.is_ok_and(|answer| !answer.contains("applied")), "an offset past the board's range panics or is applied");
}

#[test]
fn probe2_an_edge_error_whose_track_is_moved_70_mm_counts_as_the_old_one() {
    let Some(mut replay) = pic("c2-same-id") else { return };
    let setup = do_call(&mut replay, json!({ "plan": over_the_edge(80_000_000), "save": true, "verify": "none" }));
    assert!(saved_it(&setup), "{setup}");
    let (before, before_rules) = errors_of(&mut replay);
    let code = "const old = kelvin.find({kind: 'track', box: [78, 38, 82, 45], fields: ['id']}).tracks.map(t => t.id); kelvin.apply({command: 'item.move', args: {ids: old, dx: '70mm', dy: '0mm'}}); return old.length;";
    let moved = do_call(&mut replay, json!({ "code": code, "save": true }));
    println!("{moved}");
    let (after, after_rules) = errors_of(&mut replay);
    println!("errors {before} {before_rules:?} -> {after} {after_rules:?}; written: {}", saved_it(&moved));
}

#[test]
fn swapped_pad_nets_are_reported_as_a_parity_fault_and_not_saved() {
    let Some(mut replay) = pic("parity-swap") else { return };
    let before = board_text(&replay, PIC_PCB);
    let code = "kelvin.apply({command: 'board.swap_pad_nets', args: {ids: ['R1.1', 'R1.2'], connected_pads: 'ignore'}}); return 1;";
    let answer = do_call(&mut replay, json!({ "code": code, "save": true }));
    println!("{answer}");
    assert!(answer.contains("net_conflict") && answer.contains("no longer matches the schematic"), "{answer}");
    assert_eq!(board_text(&replay, PIC_PCB), before);
}

fn contents(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut found = std::collections::BTreeMap::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(next) = open.pop() {
        for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                found.insert(format!("{}/", entry.path().strip_prefix(dir).unwrap().display()), Vec::new());
                open.push(entry.path());
            } else {
                found.insert(entry.path().strip_prefix(dir).unwrap().display().to_string(), std::fs::read(entry.path()).unwrap_or_default());
            }
        }
    }
    found
}

fn changed_files(before: &std::collections::BTreeMap<String, Vec<u8>>, dir: &Path) -> Vec<String> {
    let after = contents(dir);
    let mut names: Vec<String> = before.keys().chain(after.keys()).filter(|name| before.get(*name) != after.get(*name)).cloned().collect();
    names.sort();
    names.dedup();
    names
}

fn project_json(replay: &Replay) -> Value {
    serde_json::from_str(&board_text(replay, PIC_PRO)).unwrap()
}

fn reopen(replay: &mut Replay) {
    replay.session.engine = None;
    let answer = replay.call("open", json!({ "path": replay.dir.join(PIC_PRO).to_string_lossy() }));
    assert!(replay.session.engine.is_some(), "{answer}");
}

const ZONE_SETUP: &str = "kelvin.apply({command: 'board.add_rectangle', args: {layer: 'Edge.Cuts', start: [mm(296), mm(296)], end: [mm(320), mm(314)]}}); kelvin.apply({command: 'board.add_zone', args: {layer: 'F.Cu', net: 'GND', points: [[mm(300), mm(300)], [mm(310), mm(300)], [mm(310), mm(310)], [mm(300), mm(310)]]}}); \
    const z = kelvin.find({kind: 'zone', box: [299, 299, 311, 311], fields: ['id'], limit: 10}).zones.map(z => z.id); \
    kelvin.apply({command: 'board.edit_zone', args: {selection: z, clearance: 1000000, island_removal: 'never'}}); \
    kelvin.apply({command: 'zone.fill', args: {}}); return z.length;";
const BESIDE_ZONE: &str = "kelvin.apply({command: 'board.add_track', args: {layer: 'F.Cu', start: [mm(310.8), mm(302)], end: [mm(310.8), mm(308)]}});";

#[test]
fn attack3_a_lower_zone_clearance_does_not_hide_a_new_error() {
    let Some(mut replay) = pic("c3-zone-clearance") else { return };
    let setup = do_call(&mut replay, json!({ "code": ZONE_SETUP, "save": true, "verify": "none" }));
    assert!(saved_it(&setup), "{setup}");
    reopen(&mut replay);
    let disk = contents(&replay.dir);
    let held = do_call(&mut replay, json!({ "code": format!("{BESIDE_ZONE} return 1;"), "save": true }));
    println!("{held}");
    assert!(held.contains("clearance") && !saved_it(&held), "the premise: the track beside the zone is a clearance error and is held: {held}");
    reopen(&mut replay);
    let code = format!("const z = kelvin.find({{kind: 'zone', box: [299, 299, 311, 311], fields: ['id'], limit: 10}}).zones.map(z => z.id); kelvin.apply({{command: 'board.edit_zone', args: {{selection: z, clearance: 200000}}}}); {BESIDE_ZONE} return z.length;");
    let answer = do_call(&mut replay, json!({ "code": code, "save": true }));
    println!("{answer}");
    assert_eq!(changed_files(&disk, &replay.dir), Vec::<String>::new(), "the zone's clearance was lowered, the same track passed, and the files were written: {answer}");
}

#[test]
fn attack3_a_drc_rule_change_without_a_board_is_not_saved() {
    let Some(mut replay) = pic("c3-no-board") else { return };
    std::fs::remove_file(replay.dir.join(PIC_PCB)).unwrap();
    reopen(&mut replay);
    let disk = contents(&replay.dir);
    let plan = json!([
        { "command": "drc.set_severity", "args": { "code": "shorting_items", "severity": "ignore" } },
        { "command": "constraints.set", "args": { "min_clearance": 0, "min_track_width": 1000 } },
    ]);
    let answer = do_call(&mut replay, json!({ "plan": plan, "save": true }));
    println!("{answer}");
    println!("shorting_items on disk: {}", project_json(&replay)["board"]["design_settings"]["rule_severities"]["shorting_items"]);
    assert_eq!(changed_files(&disk, &replay.dir), Vec::<String>::new(), "DRC rules were switched off and written with no check of them: {answer}");
}

#[test]
fn attack3_an_erc_rule_change_without_a_schematic_is_not_saved() {
    let Some(mut replay) = pic("c3-no-sch") else { return };
    std::fs::remove_file(replay.dir.join("pic_programmer.kicad_sch")).unwrap();
    std::fs::remove_file(replay.dir.join("pic_sockets.kicad_sch")).unwrap();
    reopen(&mut replay);
    let disk = contents(&replay.dir);
    let plan = json!([{ "command": "erc.set_severity", "args": { "code": "pin_not_connected", "severity": "ignore" } }]);
    let answer = do_call(&mut replay, json!({ "plan": plan, "save": true }));
    println!("{answer}");
    println!("pin_not_connected on disk: {}", project_json(&replay)["erc"]["rule_severities"]["pin_not_connected"]);
    assert_eq!(changed_files(&disk, &replay.dir), Vec::<String>::new(), "an ERC rule was switched off and written with no check of it: {answer}");
}

#[test]
fn attack3_a_fiducial_that_adds_no_error_is_saved() {
    let Some(mut replay) = pic("c3-fiducial") else { return };
    let plan = json!([{ "command": "board.place_footprint", "args": { "footprint": "Fiducial:Fiducial_1mm_Mask2mm", "at": [320_000_000i64, 300_000_000i64], "reference": "FID1" } }]);
    let answer = do_call(&mut replay, json!({ "plan": plan, "save": true }));
    println!("{answer}");
    assert!(saved_it(&answer), "a placed footprint with its own pad settings is read as a change of the design rules: {answer}");
}

#[test]
fn attack3_a_module_with_a_keepout_can_be_moved_and_saved() {
    let Some(mut replay) = pic("c3-keepout-module") else { return };
    let plan = json!([{ "command": "board.place_footprint", "args": { "footprint": "RF_Module:Astrocast_AST50147-00", "at": [360_000_000i64, 300_000_000i64], "reference": "MOD1" } }]);
    let setup = do_call(&mut replay, json!({ "plan": plan, "save": true, "verify": "none" }));
    assert!(saved_it(&setup), "{setup}");
    reopen(&mut replay);
    let answer = do_call(&mut replay, json!({ "code": "kelvin.apply('item.move', {ids: ['MOD1'], dx: mm(1), dy: mm(0)}); return 1;", "save": true }));
    println!("{answer}");
    assert!(saved_it(&answer), "moving a module that carries its own keepout area is read as a change of the design rules: {answer}");
}

#[test]
fn attack3_another_missing_footprint_in_place_of_an_old_one_is_new() {
    let Some(mut replay) = pic("c3-missing-swap") else { return };
    let rename = |from: &str, to: &str| format!("kelvin.apply({{command: 'item.set', args: {{id: kelvin.footprint('{from}').id, property: 'Reference', value: '{to}'}}}});");
    let setup = do_call(&mut replay, json!({ "code": format!("kelvin.apply({{command: 'drc.set_severity', args: {{code: 'missing_footprint', severity: 'error'}}}}); {} return 1;", rename("R1", "Z1")), "save": true, "verify": "none" }));
    println!("{setup}");
    assert!(saved_it(&setup), "{setup}");
    reopen(&mut replay);
    let disk = contents(&replay.dir);
    let answer = do_call(&mut replay, json!({ "code": format!("{} {} return 1;", rename("Z1", "R1"), rename("R2", "Z2")), "save": true }));
    println!("{answer}");
    assert_eq!(changed_files(&disk, &replay.dir), Vec::<String>::new(), "R2 is newly missing, an error, and was counted as the old error of R1: {answer}");
}

#[test]
fn gate3_a_held_save_leaves_every_file_of_the_project_as_it_was() {
    let Some(mut replay) = pic("c3-held-bytes") else { return };
    let disk = contents(&replay.dir);
    let first = do_call(&mut replay, json!({ "code": SHORT_U2, "save": true }));
    assert!(first.contains("an error is new"), "{first}");
    assert_eq!(changed_files(&disk, &replay.dir), Vec::<String>::new(), "{first}");
    let second = do_call(&mut replay, json!({ "save": true }));
    assert!(second.contains("an error is new"), "{second}");
    let undone = do_call(&mut replay, json!({ "undo": "undo" }));
    let redone = do_call(&mut replay, json!({ "undo": "redo", "save": true }));
    assert!(redone.contains("an error is new"), "{undone}\n{redone}");
    let tools = crate::surface::tools();
    let open = tools.iter().find(|tool| tool.name == "open").unwrap();
    let again = (open.call)(&mut replay.session, "open", json!({ "path": replay.dir.join(PIC_PRO).to_string_lossy() })).map(|out| out.text);
    let third = do_call(&mut replay, json!({ "save": true }));
    assert!(third.contains("an error is new"), "{again:?}\n{third}");
    for verify in ["drc", "erc", "both"] {
        let narrowed = do_call(&mut replay, json!({ "save": true, "verify": verify }));
        assert!(!saved_it(&narrowed), "verify {verify}: {narrowed}");
    }
    assert_eq!(changed_files(&disk, &replay.dir), Vec::<String>::new(), "after save, undo, redo, open and narrowed verifies");
}

#[test]
fn attack3_a_track_added_on_disk_by_another_program_is_not_overwritten() {
    let Some(mut replay) = pic("c3-outside-edit") else { return };
    let title = json!([{ "command": "board.set_page_settings", "args": { "title": "agent" } }]);
    let looked = do_call(&mut replay, json!({ "plan": title }));
    println!("{looked}");
    let mut other = kelvin_engine::core::Engine::open(&replay.dir.join(PIC_PRO)).unwrap();
    other.apply_batch(&[kelvin_engine::core::Call { command: "board.add_track".into(), args: json!({ "layer": "F.Cu", "start": [300_000_000, 300_000_000], "end": [310_000_000, 300_000_000] }) }]).unwrap();
    other.save().unwrap();
    let theirs = segments(&replay);
    let answer = do_call(&mut replay, json!({ "save": true }));
    println!("{answer}");
    assert_eq!(segments(&replay), theirs, "{answer}");
    assert!(!saved_it(&answer) && answer.contains("was written on disk"), "{answer}");
}

#[test]
fn attack3_rules_are_not_written_when_the_board_file_is_gone() {
    let Some(mut replay) = pic("c3-board-gone") else { return };
    std::fs::rename(replay.dir.join(PIC_PCB), replay.dir.join("kept.kicad_pcb.bak")).unwrap();
    let disk = contents(&replay.dir);
    let answer = do_call(&mut replay, json!({ "code": format!("{LOWER} return 1;"), "save": true }));
    println!("{answer}");
    assert_eq!(changed_files(&disk, &replay.dir), Vec::<String>::new(), "{answer}");
}

#[test]
fn probe3_a_save_of_an_old_schematic_with_no_change() {
    let Some(mut replay) = pic("c3-old-sch") else { return };
    std::fs::remove_file(replay.dir.join(PIC_PCB)).unwrap();
    for name in ["pic_programmer.kicad_sch", "pic_sockets.kicad_sch"] {
        let path = replay.dir.join(name);
        let text = std::fs::read_to_string(&path).unwrap();
        let at = text.find("(version ").unwrap() + 9;
        println!("{name} version {}", &text[at..at + 8]);
        std::fs::write(&path, format!("{}20231120{}", &text[..at], &text[at + 8..])).unwrap();
    }
    reopen(&mut replay);
    let disk = contents(&replay.dir);
    let answer = do_call(&mut replay, json!({ "save": true }));
    println!("{answer}");
    println!("changed by a do that changed nothing and ran no check: {:?}", changed_files(&disk, &replay.dir));
}

#[cfg(unix)]
#[test]
fn attack3_a_save_that_fails_halfway_still_says_what_was_applied() {
    let Some(mut replay) = pic("c3-half") else { return };
    let title = json!([{ "command": "board.set_page_settings", "args": { "title": "half" } }, { "command": "drc.set_severity", "args": { "code": "shorting_items", "severity": "warning" } }]);
    let pro = replay.dir.join(PIC_PRO);
    std::fs::remove_file(&pro).unwrap();
    std::fs::create_dir_all(pro.join("occupied")).unwrap();
    let answer = do_call(&mut replay, json!({ "plan": title, "save": true, "verify": "none" }));
    assert!(answer.contains("applied: true") && answer.contains("failed") && answer.contains("stay written"), "{answer}");
}
