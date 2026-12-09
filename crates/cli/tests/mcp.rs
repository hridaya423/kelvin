use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next_id: u64,
}

impl Client {
    fn start(project: &Path) -> Client {
        Client::start_with(project, &["--full-tools"], &[])
    }

    fn start_with(project: &Path, flags: &[&str], variables: &[(&str, &Path)]) -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kelvin"))
            .envs(variables.iter().copied())
            .arg("mcp")
            .args(flags)
            .arg(project)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("kelvin starts");
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Client { child, input, output, next_id: 1 }
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        writeln!(self.input, "{}", json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).unwrap();
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], id);
        reply["result"].clone()
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, String> {
        self.text(tool, arguments).map(|text| serde_json::from_str(&text).unwrap_or_else(|error| panic!("{tool} replied no JSON ({error}): {text}")))
    }

    fn text(&mut self, tool: &str, arguments: Value) -> Result<String, String> {
        let result = self.request("tools/call", json!({ "name": tool, "arguments": arguments }));
        let text = result["content"][0]["text"].as_str().unwrap_or_default().to_string();
        if result["isError"] == true { Err(text) } else { Ok(text) }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn copy_demo(name: &str) -> PathBuf {
    let reference = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set (see .cargo/config.toml)"));
    let source = reference.join("kicad/demos").join(name);
    let target = std::env::temp_dir().join(format!("engine-core-mcp-{}", std::process::id())).join(name);
    let _ = std::fs::remove_dir_all(&target);
    std::fs::create_dir_all(&target).unwrap();
    for entry in std::fs::read_dir(&source).unwrap().flatten() {
        if entry.path().is_file() {
            std::fs::copy(entry.path(), target.join(entry.file_name())).unwrap();
        }
    }
    target
}

#[test]
fn an_agent_opens_changes_undoes_and_saves_a_demo_project() {
    let dir = copy_demo("complex_hierarchy");
    let project = dir.join("complex_hierarchy.kicad_pro");
    let root = dir.join("complex_hierarchy.kicad_sch");
    let original = std::fs::read(&root).unwrap();
    let mut client = Client::start(&project);

    client.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let tools = client.request("tools/list", json!({}));
    let names: Vec<&str> = tools["tools"].as_array().unwrap().iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    for expected in ["open", "save", "undo", "redo", "apply_batch", "preview_batch", "summary", "items", "item", "item_move", "item_delete"] {
        assert!(names.contains(&expected), "{expected} is missing from {names:?}");
    }
    assert!(names.iter().all(|name| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')));

    let summary = client.call("open", json!({ "path": project })).unwrap();
    assert_eq!(summary["project"], "complex_hierarchy");
    assert_eq!(client.call("summary", json!({})).unwrap()["documents"], summary["documents"]);
    let documents: Vec<&str> = summary["documents"].as_array().unwrap().iter().map(|doc| doc["document"].as_str().unwrap()).collect();
    assert_eq!(documents, ["complex_hierarchy.kicad_sch", "ampli_ht.kicad_sch", "complex_hierarchy.kicad_pcb"]);

    let wires = client.call("items", json!({ "document": "complex_hierarchy.kicad_sch", "kind": "wire", "limit": 2 })).unwrap();
    let first = wires["items"][0]["id"].as_str().unwrap().to_string();
    let second = wires["items"][1]["id"].as_str().unwrap().to_string();
    let calls = json!([
        { "command": "item.move", "args": { "ids": [first], "dx": 1_270_000 } },
        { "command": "item.delete", "args": { "ids": [second] } },
    ]);

    let preview = client.call("preview_batch", json!({ "calls": calls })).unwrap();
    assert_eq!(preview["diff"]["modified"][0]["id"], first.as_str());
    assert_eq!(client.call("summary", json!({})).unwrap()["revision"], 0);

    let applied = client.call("apply_batch", json!({ "calls": calls })).unwrap();
    assert_eq!(applied["revision"], 1);
    assert_eq!(applied["diff"], preview["diff"]);
    assert_eq!(applied["diff"]["removed"][0], json!({ "document": "complex_hierarchy.kicad_sch", "id": second, "kind": "wire" }));
    assert!(client.call("item", json!({ "id": second })).unwrap_err().contains("no item has id"));

    let failed = client.call("apply_batch", json!({ "calls": [
        { "command": "item.move", "args": { "ids": [first], "dx": 1_270_000 } },
        { "command": "item.move", "args": { "ids": [first], "dx": "far" } },
    ] }));
    assert!(failed.unwrap_err().starts_with("calls[1] (item.move): argument `dx`"));

    let undone = client.call("undo", json!({})).unwrap();
    assert_eq!(undone["revision"], 2);
    assert_eq!(undone["diff"]["added"][0]["id"], second.as_str());
    let written = client.call("save", json!({})).unwrap();
    let mut files: Vec<&str> = written["written"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    files.sort_unstable();
    assert_eq!(files, ["ampli_ht.kicad_sch", "complex_hierarchy.kicad_sch"], "a sheet change writes every sheet, as eeschema's SaveProject does");
    let original_text = String::from_utf8_lossy(&original).replace("\r\n", "\n");
    let platform_line_ends = kelvin_engine::richio::text_mode(&original_text);
    assert_eq!(std::fs::read_to_string(&root).unwrap(), platform_line_ends);

    let moved = client.call("item_move", json!({ "ids": [first], "dy": -2_540_000 })).unwrap();
    assert_eq!(moved["diff"]["modified"][0]["kind"], "wire");
    client.call("save", json!({})).unwrap();
    let saved = std::fs::read_to_string(&root).unwrap();
    assert_ne!(saved.as_bytes(), original.as_slice());
    let ampli_ht = String::from_utf8_lossy(&std::fs::read(reference_file("ampli_ht.kicad_sch")).unwrap()).replace("\r\n", "\n");
    assert_eq!(std::fs::read_to_string(dir.join("ampli_ht.kicad_sch")).unwrap(), kelvin_engine::richio::text_mode(&ampli_ht), "the unchanged sheet is written with the same content");

    client.call("open", json!({ "path": project })).unwrap();
    let reopened = client.call("item", json!({ "id": first })).unwrap();
    let before = &wires["items"][0];
    let text = reopened["text"].as_str().unwrap();
    let start = format!("(xy {} {})", mm(before["x"].as_i64().unwrap()), mm(before["y"].as_i64().unwrap() - 2_540_000));
    assert!(text.contains(&start), "{start} is not in {text}");

    let board = dir.join("complex_hierarchy.kicad_pcb");
    let footprints = client.call("items", json!({ "document": "complex_hierarchy.kicad_pcb", "kind": "footprint", "limit": 1 })).unwrap();
    let footprint = footprints["items"][0]["id"].as_str().unwrap().to_string();
    client.call("item_move", json!({ "ids": [footprint], "dx": 0 })).unwrap();
    assert_eq!(client.call("save", json!({})).unwrap()["written"], json!(["complex_hierarchy.kicad_pcb"]));
    let board_original = std::fs::read(&board).unwrap();
    let moved = client.call("item_move", json!({ "ids": [footprint], "dx": 1_000_000 })).unwrap();
    assert_eq!(
        moved["diff"]["modified"],
        json!([
            { "document": "complex_hierarchy.kicad_pcb", "id": footprint, "kind": "footprint" },
            { "document": "complex_hierarchy.kicad_pcb", "id": "42671f6f-c2e7-0389-0d4f-54aa4165dee0", "kind": "zone" },
        ])
    );
    assert_eq!(moved["diff"]["added"], json!([]));
    assert_eq!(moved["diff"]["removed"], json!([]));
    let listed = client.call("items", json!({ "document": "complex_hierarchy.kicad_pcb", "kind": "footprint", "limit": 1 })).unwrap();
    assert_eq!(listed["items"][0]["x"].as_i64().unwrap(), footprints["items"][0]["x"].as_i64().unwrap() + 1_000_000);
    assert_eq!(client.call("save", json!({})).unwrap()["written"], json!(["complex_hierarchy.kicad_pcb"]));
    assert_ne!(std::fs::read(&board).unwrap(), board_original);
    client.call("undo", json!({})).unwrap();
    client.call("save", json!({})).unwrap();
    assert_eq!(std::fs::read(&board).unwrap(), board_original);
}

#[test]
fn a_save_of_a_schematic_without_a_project_warns_of_its_bus_aliases_and_project_create_keeps_them() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/data/bus-alias-v9");
    let dir = std::env::temp_dir().join(format!("kelvin-mcp-no-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["alias.kicad_sch", "sub.kicad_sch"] {
        std::fs::copy(fixture.join(name), dir.join(name)).unwrap();
    }
    let root = dir.join("alias.kicad_sch");
    let mut client = Client::start(&root);
    client.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    client.call("open", json!({ "path": root })).unwrap();
    let saved = client.call("save", json!({})).unwrap();
    assert_eq!(saved["written"], json!(["alias.kicad_sch", "sub.kicad_sch"]), "the save succeeds as KiCad's does");
    let warning = saved["warnings"][0].as_str().expect("the reply carries a warning");
    assert!(warning.contains("2 bus aliases (ADDR, DATA)") && warning.contains("project.create"), "{warning}");
    assert!(!dir.join("alias.kicad_pro").exists());

    let created = client.call("apply_batch", json!({ "calls": [{ "command": "project.create" }] })).unwrap();
    assert_eq!(created["output"], json!([{ "written": ["alias.kicad_pro", "alias.kicad_prl"] }]));
    let project: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("alias.kicad_pro")).unwrap()).unwrap();
    assert_eq!(project["schematic"]["bus_aliases"], json!({ "ADDR": ["A0", "A1"], "DATA": ["D0", "D1"] }));
    assert!(client.call("save", json!({})).unwrap().get("warnings").is_none(), "with the project the save keeps the aliases");
    let _ = std::fs::remove_dir_all(&dir);
}

fn reference_file(name: &str) -> PathBuf {
    PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set (see .cargo/config.toml)")).join("kicad/demos/complex_hierarchy").join(name)
}

fn mm(nanometres: i64) -> String {
    let text = format!("{:.6}", nanometres as f64 / 1e6);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[test]
fn an_agent_imports_a_part_and_the_open_project_sees_it() {
    let dir = copy_demo("ecc83");
    let cache = dir.parent().unwrap().join("parts-cache");
    for (folder, bytes) in [("component", &include_bytes!("../../engine/src/parts/fixtures/component/C900001.json")[..]), ("data", &include_bytes!("../../engine/src/parts/fixtures/data/C900001.json")[..])] {
        std::fs::create_dir_all(cache.join(folder)).unwrap();
        std::fs::write(cache.join(folder).join("C900001.json"), bytes).unwrap();
    }
    let project = dir.join("ecc83-pp.kicad_pro");
    let mut client = Client::start_with(&project, &[], &[("KELVIN_PARTS_CACHE", &cache), ("KELVIN_OFFLINE", Path::new("1")), ("KELVIN_MCP_TOOLS", Path::new("legacy"))]);
    client.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let listed = client.text("search", json!({ "query": "LCSC part" })).unwrap();
    assert!(listed.contains("part.import") && listed.contains("part.search"), "{listed}");
    let import = |number: &str| json!({ "calls": [{ "command": "part.import", "args": { "number": number } }] });
    let report = client.text("edit", import("C900001")).unwrap();
    assert!(report.contains("kelvin-parts:R-TEST-10K"), "{report}");
    assert!(dir.join("libs/kelvin-parts.kicad_sym").is_file());
    let found = client.text("execute", json!({ "code": "return kelvin.query('library.search', {kind: 'symbol', text: 'R-TEST-10K'})" })).unwrap();
    assert!(found.contains("kelvin-parts:R-TEST-10K"), "{found}");
    let missing = client.text("edit", import("C999999")).unwrap_err();
    assert!(missing.contains("not in the part cache"), "{missing}");
    std::fs::remove_dir_all(dir.parent().unwrap().join("parts-cache")).unwrap();
}

#[test]
fn the_default_surface_is_four_tools_that_change_and_save_a_design() {
    let dir = copy_demo("pic_programmer");
    let mut client = Client::start_with(&dir.join("pic_programmer.kicad_pro"), &[], &[]);
    client.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let listed = client.request("tools/list", json!({}));
    let names: Vec<&str> = listed["tools"].as_array().unwrap().iter().filter_map(|tool| tool["name"].as_str()).collect();
    assert_eq!(names, ["open", "do", "render", "search"]);
    let counted = client.text("do", json!({ "code": "return kelvin.find({kind: 'part'}).matches", "verify": "none" })).unwrap();
    assert!(counted.contains("result: "), "{counted}");
    let saved = client.text("do", json!({ "plan": [{ "command": "board.set_page_settings", "args": { "title": "Through do" } }], "verify": "none", "save": true })).unwrap();
    assert!(saved.contains("pic_programmer.kicad_pcb"), "{saved}");
    assert!(std::fs::read_to_string(dir.join("pic_programmer.kicad_pcb")).unwrap().contains("Through do"));
}
