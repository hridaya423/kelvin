use std::path::PathBuf;
use std::time::Duration;

use kelvin_engine::core::Engine;
use serde_json::{Value, json};

use crate::{Limits, Mode, Outcome, Permission, Permissions, Script, run};

const BOARD: &str = r#"(kicad_pcb
	(version 20260206)
	(generator "pcbnew")
	(generator_version "10.0")
	(general (thickness 1.6))
	(paper "A4")
	(layers (0 "F.Cu" signal) (2 "B.Cu" signal) (25 "Edge.Cuts" user))
	(net 0 "")
	(gr_rect (start 100 100) (end 140 130) (stroke (width 0.1) (type default)) (fill no) (layer "Edge.Cuts") (uuid "11111111-1111-1111-1111-111111111111"))
	(footprint "R" (layer "F.Cu") (uuid "22222222-2222-2222-2222-222222222222") (at 110.13 110.27)
		(property "Reference" "R1" (at 0 0 0) (layer "F.SilkS") (uuid "33333333-3333-3333-3333-333333333333") (effects (font (size 1 1))))
		(property "Value" "10k" (at 0 1 0) (layer "F.Fab") (uuid "44444444-4444-4444-4444-444444444444") (effects (font (size 1 1))))
	)
)
"#;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-plugins-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn engine(name: &str) -> Engine {
    let file = scratch(name).join("t.kicad_pcb");
    std::fs::write(&file, BOARD).unwrap();
    Engine::open(&file).unwrap()
}

fn go(engine: &mut Engine, source: &str, mode: Mode) -> Outcome {
    run(engine, Script::agent(source), mode)
}

fn value(outcome: Outcome) -> Value {
    match outcome.result {
        Ok(value) => value.unwrap_or(Value::Null),
        Err(failure) => panic!("{failure}"),
    }
}

fn error(outcome: Outcome) -> String {
    match outcome.result {
        Ok(value) => panic!("the script succeeded with {value:?}"),
        Err(failure) => failure.to_string(),
    }
}

const MOVE: &str = r#"const r = kelvin.footprint("R1");
kelvin.apply("item.move", {ids: [r.id], dx: mm(1)});
kelvin.apply("item.move", {ids: [r.id], dy: mm(2)});
const after = kelvin.footprint("R1");
return [after.x - r.x, after.y - r.y];"#;

#[test]
fn a_script_sees_its_own_writes_and_is_one_undo_step() {
    let mut engine = engine("undo");
    let outcome = go(&mut engine, MOVE, Mode::Apply);
    assert_eq!(outcome.diff.modified.len(), 1);
    assert_eq!(value(outcome), json!([1_000_000, 2_000_000]));
    assert_eq!(engine.undo_depth(), 1);
    engine.undo().unwrap();
    assert_eq!(value(go(&mut engine, r#"kelvin.footprint("R1").x"#, Mode::Apply)), json!(110_130_000));
    assert!(!engine.can_undo() && engine.can_redo());
}

#[test]
fn a_preview_or_a_throw_leaves_history_and_the_unsaved_state_alone() {
    let mut engine = engine("preview");
    value(go(&mut engine, MOVE, Mode::Apply));
    engine.undo().unwrap();
    engine.save().unwrap();
    let preview = go(&mut engine, MOVE, Mode::Preview);
    assert_eq!(preview.diff.modified.len(), 1);
    let thrown = go(&mut engine, "kelvin.apply('item.delete', {ids: [kelvin.footprint('R1').id]});\nnull.x", Mode::Apply);
    assert!(thrown.diff.is_empty());
    let text = error(thrown);
    assert!(text.contains("TypeError (script.js:2") && text.contains("at line: null.x"), "{text}");
    assert!(engine.can_redo() && !engine.can_undo() && engine.modified().is_empty());
    assert_eq!(value(go(&mut engine, "kelvin.footprints().length", Mode::Apply)), json!(1));
}

#[test]
fn endless_scripts_and_memory_hogs_are_stopped() {
    let mut engine = engine("limits");
    let limited = |source: &str| {
        let mut script = Script::agent(source);
        script.limits = Limits { cpu: Duration::from_millis(200), memory: 32 << 20, ..Limits::default() };
        script
    };
    for source in [
        "for (;;) {}",
        "try { for (;;) {} } catch (e) {}\nreturn 1",
        "const again = () => { Promise.resolve().then(again) }; again(); await new Promise(() => {})",
        "for (;;) { try { kelvin.footprints() } catch (e) {} }",
        "Array.prototype.reverse.call({length: Number.MAX_SAFE_INTEGER})",
        "/(a+)+$/.test('a'.repeat(64) + '!')",
    ] {
        let started = std::time::Instant::now();
        let text = error(run(&mut engine, limited(source), Mode::Apply));
        assert!(text.contains("time limit"), "{source}: {text}");
        assert!(started.elapsed() < Duration::from_secs(3), "{source}: {:?}", started.elapsed());
    }
    for source in ["const all = []; for (;;) all.push('x'.repeat(1 << 20) + all.length)", "new Array(1e9).fill(1)"] {
        let text = error(run(&mut engine, limited(source), Mode::Apply));
        assert!(text.contains("memory limit") || text.contains("time limit"), "{source}: {text}");
    }
    let deep = error(go(&mut engine, "const f = () => f(); f()", Mode::Apply));
    assert!(deep.to_lowercase().contains("stack"), "{deep}");
    assert!(error(go(&mut engine, "await new Promise(() => {})", Mode::Apply)).contains("never finished"));
    assert_eq!(value(go(&mut engine, "1 + 1", Mode::Apply)), json!(2));
}

#[test]
fn the_sandbox_has_no_way_out() {
    let mut engine = engine("sandbox");
    let found = value(go(&mut engine, "[typeof require, typeof process, typeof fetch, typeof setTimeout, typeof std, typeof os, typeof __kelvinHost]", Mode::Apply));
    assert_eq!(found, json!(vec!["undefined"; 7]));
    assert!(error(go(&mut engine, "await import('os')", Mode::Apply)).contains("os"));
    let refused = error(go(&mut engine, "kelvin.apply('board.add_embedded_file', {file: '/etc/hosts'})", Mode::Apply));
    assert!(refused.contains("no file system"), "{refused}");
    for (name, args) in [("sch.bom_generator", "{path: '/bin/sh'}"), ("sim.run", "{}")] {
        let refused = error(go(&mut engine, &format!("kelvin.query('{name}', {args})"), Mode::Apply));
        assert!(refused.contains("not allowed in a script"), "{name}: {refused}");
    }
}

#[test]
fn permissions_are_checked_against_what_changed() {
    let mut engine = engine("permissions");
    let mut script = Script::agent(MOVE);
    script.permissions = Permissions::of(&[Permission::BoardRead]);
    let text = error(run(&mut engine, script, Mode::Apply));
    assert!(text.contains("board.write"), "{text}");
    assert!(!engine.can_undo());
}

#[test]
fn attempts_take_back_only_their_own_changes() {
    let mut engine = engine("attempt");
    let source = r#"const at = (x) => kelvin.apply("board.add_via", {at: [mm(x), mm(120)], allow_drc_violations: true});
at(120);
const failed = kelvin.attempt(() => { at(121); at(122); return false; });
const threw = kelvin.attempt(() => { at(123); kelvin.apply("item.delete", {ids: ["00000000-0000-0000-0000-00000000dead"]}); });
at(124);
return [failed.ok, threw.ok, threw.error.error, kelvin.items({kind: "via"}).map(v => toMm(v.x))];"#;
    assert_eq!(value(go(&mut engine, source, Mode::Apply)), json!([false, false, "command failed", [120, 124]]));
    assert_eq!(engine.undo_depth(), 1);
}

#[test]
fn mistakes_name_a_way_forward() {
    let mut engine = engine("mistakes");
    let text = error(go(&mut engine, "kelvin.apply('board.via', {at: [0, 0]})", Mode::Apply));
    assert!(text.contains("board.add_via"), "{text}");
    let text = error(go(&mut engine, "kelvin.footprint('R7')", Mode::Apply));
    assert!(text.contains("R7") && text.contains("R1"), "{text}");
    let text = error(go(&mut engine, "const a = 1;\nconst b = ;", Mode::Apply));
    assert!(text.contains("SyntaxError (script.js:2"), "{text}");
}

#[test]
fn scripts_may_be_bodies_expressions_functions_or_modules() {
    let mut engine = engine("shapes");
    for source in [
        "return 7",
        "7;",
        "async () => 7",
        "(kelvin, params) => 7",
        "function main() { return 7 }",
        "const x = 7\nreturn x",
        "export default async function (kelvin) { return seven }\nconst seven = 7",
    ] {
        assert_eq!(value(go(&mut engine, source, Mode::Apply)), json!(7), "{source}");
    }
    let outcome = go(&mut engine, "console.log('a', {b: 1n}, new Map([[1, 2]]))", Mode::Apply);
    assert_eq!(outcome.logs.lines, ["a {\"b\":1} {\"1\":2}"]);
    assert_eq!(value(outcome), Value::Null);
}
