use std::path::PathBuf;

use kelvin_engine::core::Engine;
use serde_json::{Value, json};

use crate::{Mode, Outcome, Script, run};

const BOARD: &str = r#"(kicad_pcb
	(version 20260206)
	(generator "pcbnew")
	(generator_version "10.0")
	(general (thickness 1.6))
	(paper "A4")
	(layers (0 "F.Cu" signal) (2 "B.Cu" signal) (25 "Edge.Cuts" user))
	(net 0 "")
	(net 1 "VCC")
	(gr_rect (start 100 100) (end 140 130) (stroke (width 0.1) (type default)) (fill no) (layer "Edge.Cuts") (uuid "11111111-1111-1111-1111-111111111111"))
	(footprint "R" (layer "F.Cu") (uuid "22222222-2222-2222-2222-222222222222") (at 110 110)
		(property "Reference" "R1" (at 0 0 0) (layer "F.SilkS") (uuid "33333333-3333-3333-3333-333333333333") (effects (font (size 1 1))))
		(property "Value" "10k" (at 0 1 0) (layer "F.Fab") (uuid "44444444-4444-4444-4444-444444444444") (effects (font (size 1 1))))
		(pad "1" smd rect (at -1 0) (size 1 1) (layers "F.Cu" "F.Mask" "F.Paste") (net 1 "VCC") (uuid "55555555-5555-5555-5555-555555555551"))
		(pad "2" smd rect (at 1 0) (size 1 1) (layers "F.Cu" "F.Mask" "F.Paste") (net 1 "VCC") (uuid "55555555-5555-5555-5555-555555555552"))
	)
)
"#;

fn engine(name: &str) -> Engine {
    let dir = std::env::temp_dir().join("kelvin-plugins-tests").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("t.kicad_pcb");
    std::fs::write(&file, BOARD).unwrap();
    Engine::open(&file).unwrap()
}

fn go(engine: &mut Engine, source: &str) -> Outcome {
    run(engine, Script::agent(source), Mode::Apply)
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

#[test]
fn a_promise_chain_on_a_synchronous_call_says_what_to_do() {
    let mut engine = engine("chain");
    let text = error(go(&mut engine, "return kelvin.pads(['R1']).then(p => p.length)"));
    assert!(text.contains("synchronous") && text.contains(".catch") && text.contains("try/catch"), "{text}");
    let sliced = value(go(&mut engine, "const found = kelvin.find({kind: 'part'});\nreturn [found.length, found.slice(0, 2).map(p => p.ref), found.parts]"));
    assert_eq!((&sliced[0], &sliced[1], sliced[2][0]["ref"].as_str()), (&json!(1), &json!(["R1"]), Some("R1")));
}

#[test]
fn the_names_an_agent_guesses_for_a_kind_or_a_column_are_taken() {
    let mut engine = engine("aliases");
    let by_footprint = value(go(&mut engine, "return kelvin.find({kind: 'footprint'}).parts.map(p => p.ref)"));
    assert_eq!(by_footprint, json!(["R1"]));
    let rows = value(go(&mut engine, "return kelvin.find({kind: 'part', fields: ['ref', 'rotation']}).parts"));
    assert_eq!(rows, json!([{ "ref": "R1", "rot": 0 }]));
}

#[test]
fn help_describes_the_script_api_as_well_as_the_engine() {
    let mut engine = engine("help");
    let found = value(go(&mut engine, "return kelvin.help('find')"));
    assert_eq!(found["kind"], "script api");
    assert!(found["about"].as_str().unwrap().contains("kind?:"), "{found}");
    let engine_name = value(go(&mut engine, "return kelvin.help('item.move').kind"));
    assert_eq!(engine_name, "command");
}

#[test]
fn a_route_takes_pad_names_and_a_wrong_pad_lists_the_pads() {
    let mut engine = engine("route");
    let text = error(go(&mut engine, "kelvin.apply('board.route', {from: 'R1.9', to: 'R1.2', net: 'VCC'})"));
    assert!(text.contains("R1 has no pad 9") && text.contains("the pads of R1 are 1, 2"), "{text}");
    let text = error(go(&mut engine, "kelvin.apply('board.route', {from: 'R1.1', to: 'R1.2', net: 'VCC', mode: 'sideways'})"));
    assert!(!text.contains("is not [x, y]") && !text.contains("not a length"), "{text}");
}

#[test]
fn a_bad_argument_shows_the_signature_of_the_command() {
    let mut engine = engine("usage");
    let text = error(go(&mut engine, "kelvin.apply('item.delete', {document: 'x.kicad_pcb', ids: ['id:22222222-2222-2222-2222-222222222222']})"));
    assert!(text.contains("item.delete({ids"), "{text}");
}
