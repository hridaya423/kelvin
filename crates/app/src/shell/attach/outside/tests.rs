use std::path::PathBuf;
use std::sync::mpsc::{TryRecvError, channel};

use serde_json::{Value, json};

use super::super::State;
use crate::shell::open;

fn opened() -> (State, PathBuf) {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos/pic_programmer");
    let dir = std::env::temp_dir().join(format!("kelvin-attach-outside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
        std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&dir.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.agents.sessions.push((1, "Probe".into(), 0.0));
    (s, dir)
}

fn ask(s: &mut State, tool: &str, args: Value) -> String {
    let (reply, answer) = channel();
    s.agent_call(1, tool, &args, reply);
    let started = std::time::Instant::now();
    loop {
        match answer.try_recv() {
            Ok(Ok(value)) => return value["text"].as_str().map_or_else(|| value.to_string(), str::to_owned),
            Ok(Err(error)) => return error,
            Err(TryRecvError::Disconnected) => panic!("the call was dropped"),
            Err(TryRecvError::Empty) => assert!(started.elapsed() < std::time::Duration::from_secs(60), "{tool} waits for the user"),
        }
        s.agent_events();
        std::thread::yield_now();
    }
}

#[test]
fn an_attached_call_writes_outside_the_design_only_alone_and_inside_the_project() {
    let (mut s, dir) = opened();
    let outside = dir.with_file_name(format!("kelvin-attach-outside-victim-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let victim = outside.join("victim.txt");
    std::fs::write(&victim, "precious").unwrap();
    let svg = |file: String| json!({ "command": "lib_symbol.export_svg", "args": { "library": "4xxx", "symbol": "4001", "file": file } });
    let copy = |path: &str| json!({ "command": "sheet.save_copy", "args": { "document": "pic_programmer.kicad_sch", "path": path } });
    let import = json!({ "command": "part.import", "args": { "number": "C987654325" } });
    let move_u1 = json!({ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } });
    let inside = dir.join("symbol.svg");

    for call in [svg(inside.display().to_string()), import.clone(), copy("copy")] {
        for (tool, args) in [("edit", json!({ "preview": true, "calls": [call] })), ("preview_batch", json!({ "calls": [call] }))] {
            let said = ask(&mut s, tool, args);
            assert!(said.contains("cannot be previewed"), "{tool}: {said}");
        }
        let said = ask(&mut s, "edit", json!({ "calls": [move_u1, call] }));
        assert!(said.contains("run it on its own"), "{said}");
        assert!(s.agents.pending.is_none() && s.agents.proposing.is_none());
    }
    assert!(!inside.exists() && !dir.join("copy.kicad_sch").exists());

    for (tool, args) in [
        ("edit", json!({ "calls": [svg(victim.display().to_string())] })),
        ("apply_batch", json!({ "calls": [svg(victim.display().to_string())] })),
        ("lib_symbol_export_svg", svg(victim.display().to_string())["args"].clone()),
        ("edit", json!({ "calls": [svg(format!("../{}/victim.txt", outside.file_name().unwrap().to_string_lossy()))] })),
        ("edit", json!({ "calls": [copy(&outside.join("copy").display().to_string())] })),
    ] {
        let said = ask(&mut s, tool, args);
        assert!(said.contains("bad output path"), "{tool}: {said}");
    }
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 1);

    let board = std::fs::read(dir.join("pic_programmer.kicad_sch")).unwrap();
    for call in [copy("pic_programmer"), copy("pic_programmer.kicad_sch"), svg("pic_programmer.kicad_pro".into())] {
        let said = ask(&mut s, "edit", json!({ "calls": [call] }));
        assert!(said.contains("never replaces"), "{said}");
    }
    assert_eq!(std::fs::read(dir.join("pic_programmer.kicad_sch")).unwrap(), board);

    let said = ask(&mut s, "edit", json!({ "calls": [svg("symbol.svg".into())] }));
    assert!(inside.is_file() && !said.contains("error"), "{said}");
    let said = ask(&mut s, "edit", json!({ "calls": [copy("copy")] }));
    assert!(dir.join("copy.kicad_sch").is_file() && !said.contains("error"), "{said}");
    let said = ask(&mut s, "edit", json!({ "calls": [import] }));
    assert!(said.contains("network access is off"), "{said}");
    assert!(s.agents.pending.is_none());

    let vrml = json!({ "copy_models": true, "models_dir": "models", "path": outside.join("b.wrl").display().to_string() });
    for (tool, args) in [("query", json!({ "name": "board.export_vrml", "args": vrml })), ("board_export_vrml", vrml.clone())] {
        let said = ask(&mut s, tool, args);
        assert!(said.contains("copy_models writes model files"), "{tool}: {said}");
    }
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 1);
    std::fs::remove_dir_all(outside).unwrap();
}
