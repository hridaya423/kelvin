
use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::json;

use crate::kiid::Kiid;

use super::*;

const WIRE_A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const WIRE_B: &str = "aaaaaaaa-0000-4000-8000-000000000002";
const LABEL: &str = "aaaaaaaa-0000-4000-8000-000000000003";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-core-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("t.kicad_sch");
    std::fs::write(
        &file,
        "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") \
         (uuid \"aaaaaaaa-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) (embedded_fonts no))\n",
    )
    .unwrap();
    file
}

fn call(command: &str, args: serde_json::Value) -> Call {
    Call { command: command.to_string(), args }
}

fn wire(id: &str, x: i32) -> String {
    format!("(wire (pts (xy {x} 0) (xy {x} 10)) (stroke (width 0) (type default)) (uuid \"{id}\"))")
}

/// An engine with two wires and a label, added as one undo entry.
fn engine(name: &str) -> Engine {
    let mut engine = Engine::open(&scratch(name)).unwrap();
    let text = format!(
        "{} {} (label \"N1\" (at 5 5 0) (effects (font (size 1.27 1.27))) (uuid \"{LABEL}\"))",
        wire(WIRE_A, 0),
        wire(WIRE_B, 20)
    );
    engine.apply_batch(&[call("item.add", json!({ "document": "t.kicad_sch", "text": text }))]).unwrap();
    engine
}

fn text(engine: &Engine) -> String {
    engine.design.render(engine.design.documents()[0])
}

#[test]
fn arguments_parse_once_and_errors_name_the_argument() {
    let defs = find_command("item.move").unwrap().args;
    let args = Args::parse(defs, &json!({ "ids": [WIRE_A], "dx": 1_270_000 })).unwrap();
    assert_eq!(args.ids("ids"), &[Kiid::parse(WIRE_A).unwrap()]);
    assert_eq!((args.int("dx"), args.int("dy")), (1_270_000, 0));

    let failure = |value| match Args::parse(defs, &value) {
        Err(CommandError::Argument { name, .. }) => name,
        other => panic!("{other:?}"),
    };
    assert_eq!(failure(json!({ "dx": 1 })), "ids");
    assert_eq!(failure(json!({ "ids": [WIRE_A], "dx": "1mm" })), "dx");
    assert_eq!(failure(json!({ "ids": ["not-a-uuid"] })), "ids");
    assert_eq!(failure(json!({ "ids": [] })), "ids");
    assert_eq!(failure(json!({ "ids": [WIRE_A], "angle": 90 })), "angle");
    assert_eq!(failure(json!([1, 2])), "args");

    let items = find_query("items").unwrap().args;
    assert!(Args::parse(items, &json!({ "document": "t.kicad_sch", "kind": "wire", "box": [0, 0, 10, 10] })).is_ok());
    assert!(matches!(Args::parse(items, &json!({ "document": "x", "kind": "pad" })), Err(CommandError::Argument { name, .. }) if name == "kind"));
    assert!(matches!(Args::parse(items, &json!({ "document": "x", "box": [0, 0, 10] })), Err(CommandError::Argument { name, .. }) if name == "box"));
}

#[test]
fn schemas_carry_types_requirements_defaults_and_values() {
    let schema = args::schema(find_command("item.move").unwrap().args);
    assert_eq!(schema["required"], json!(["ids"]));
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(schema["properties"]["ids"]["type"], "array");
    assert_eq!(schema["properties"]["dx"], json!({ "type": "integer", "default": 0, "description": "The offset to the right, in nanometres." }));
    let items = args::schema(find_query("items").unwrap().args);
    assert_eq!(items["properties"]["kind"]["enum"][0], "symbol");
    assert_eq!(items["properties"]["box"]["minItems"], 4);
    assert_eq!(items["properties"]["limit"]["default"], 100);
}

#[test]
fn registry_rows_are_well_formed_and_name_real_kicad_actions() {
    let mut names = BTreeSet::new();
    for def in COMMANDS {
        let (noun, verb) = def.name.split_once('.').unwrap_or_else(|| panic!("{} is not noun.verb", def.name));
        assert!(!noun.is_empty() && !verb.is_empty() && !verb.contains('.'), "{}", def.name);
        assert!(def.description.ends_with('.'), "{}", def.name);
        for action in def.kicad_actions {
            assert!(crate::action::find_action(action).is_some(), "{} names unknown action {action}", def.name);
        }
        assert!(names.insert(def.name), "{} twice", def.name);
    }
    for def in QUERIES {
        assert!(def.description.ends_with('.'), "{}", def.name);
        assert!(names.insert(def.name), "{} twice", def.name);
    }
    let all_args = COMMANDS.iter().flat_map(|def| def.args).chain(QUERIES.iter().flat_map(|def| def.args));
    for arg in all_args.filter(|arg| arg.default.is_some()) {
        assert!(Args::parse(std::slice::from_ref(arg), &json!({})).is_ok(), "the default of {} does not parse", arg.name);
    }
}

#[test]
fn a_batch_with_a_failing_call_changes_nothing() {
    let mut engine = engine("atomic");
    let before = text(&engine);
    let revision = engine.revision();
    let error = engine
        .apply_batch(&[
            call("item.move", json!({ "ids": [WIRE_A], "dx": 1_000_000 })),
            call("item.delete", json!({ "ids": [WIRE_B] })),
            call("item.delete", json!({ "ids": ["bbbbbbbb-0000-4000-8000-000000000000"] })),
        ])
        .unwrap_err();
    assert_eq!((error.index, error.command.as_str()), (2, "item.delete"));
    assert!(matches!(error.error, CommandError::UnknownItem(_)));
    assert_eq!(text(&engine), before);
    assert_eq!(engine.revision(), revision);
    assert!(engine.undo().is_some_and(|undone| undone.diff.removed.len() == 3));
    assert!(engine.undo().is_none());
}

#[test]
fn a_preview_returns_the_diff_of_the_apply_and_changes_nothing() {
    let mut engine = engine("preview");
    let before = text(&engine);
    let calls = [
        call("item.move", json!({ "ids": [WIRE_A], "dy": 2_540_000 })),
        call("item.delete", json!({ "ids": [WIRE_B] })),
        call("item.add", json!({ "document": "t.kicad_sch", "text": wire("aaaaaaaa-0000-4000-8000-000000000009", 40) })),
    ];
    let preview = engine.preview_batch(&calls).unwrap();
    assert_eq!(text(&engine), before);
    assert_eq!(preview.modified.iter().map(|change| change.id.as_str()).collect::<Vec<_>>(), [WIRE_A]);
    assert_eq!(preview.removed[0].id, WIRE_B);
    assert_eq!(preview.added[0].kind, "wire");
    let applied = engine.apply_batch(&calls).unwrap();
    assert_eq!(applied.diff, preview);
    assert_eq!(applied.description, "Move items, Delete items, Add items");
    assert_ne!(text(&engine), before);
}

#[test]
fn undo_and_redo_give_back_the_exact_text() {
    let mut engine = engine("undo");
    let states = [text(&engine)];
    let mut states = states.to_vec();
    for calls in [
        vec![call("item.move", json!({ "ids": [WIRE_A, LABEL], "dx": 1_270_000 }))],
        vec![call("item.delete", json!({ "ids": [WIRE_A] })), call("item.move", json!({ "ids": [WIRE_B], "dx": -100 }))],
        vec![call("item.replace", json!({ "id": WIRE_B, "text": wire(WIRE_B, 77) }))],
    ] {
        engine.apply_batch(&calls).unwrap();
        states.push(text(&engine));
    }
    for expected in states.iter().rev().skip(1) {
        engine.undo().unwrap();
        assert_eq!(&text(&engine), expected);
    }
    for expected in states.iter().skip(1) {
        engine.redo().unwrap();
        assert_eq!(&text(&engine), expected);
    }
    assert_eq!(engine.revision(), 1 + 3 + 3 + 3);
}

#[test]
fn commands_refuse_what_the_file_cannot_hold() {
    let mut engine = engine("refuse");
    let refuse = |engine: &mut Engine, command: &str, args| engine.apply_batch(&[call(command, args)]).unwrap_err().error;
    assert!(matches!(refuse(&mut engine, "item.add", json!({ "document": "t.kicad_sch", "text": wire(WIRE_A, 5) })), CommandError::DuplicateItem(_)));
    assert!(matches!(refuse(&mut engine, "item.move", json!({ "ids": [WIRE_A], "dx": 150 })), CommandError::Argument { .. }));
    assert!(matches!(refuse(&mut engine, "item.add", json!({ "document": "t.kicad_sch", "text": "(paper \"A3\")" })), CommandError::Text(_)));
    assert!(matches!(refuse(&mut engine, "item.add", json!({ "document": "nope.kicad_sch", "text": wire(WIRE_A, 5) })), CommandError::UnknownDocument(_)));
    assert!(matches!(refuse(&mut engine, "item.replace", json!({ "id": WIRE_A, "text": wire(WIRE_B, 5) })), CommandError::Argument { .. }));
    assert!(matches!(refuse(&mut engine, "noun.verb", json!({})), CommandError::UnknownCommand(_)));
}

#[test]
fn queries_list_and_show_items() {
    let engine = engine("query");
    let listed = engine.query("items", &json!({ "document": "t.kicad_sch", "kind": "wire", "limit": 1 })).unwrap();
    assert_eq!((listed["total"].as_u64(), listed["items"].as_array().map(Vec::len)), (Some(2), Some(1)));
    assert_eq!(listed["items"][0]["x"], 0);
    let shown = engine.query("item", &json!({ "id": LABEL })).unwrap();
    assert_eq!(shown["kind"], "label");
    assert!(shown["text"].as_str().unwrap().starts_with("(label \"N1\"\n"));
    let summary = engine.query("summary", &json!({})).unwrap();
    assert_eq!(summary["documents"][0]["counts"]["wire"], 2);
    assert_eq!(summary["documents"][0]["modified"], true);
}
