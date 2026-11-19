use serde_json::{Value, json};

use crate::core::sch_import_tests::{call, project};
use crate::sch::field::FieldId;
use crate::sch::screen::SchItem;

use super::{Mode, Search};

fn search(find: &str, mode: Mode, match_case: bool) -> Search {
    Search {
        find: find.to_string(),
        replace: String::new(),
        match_case,
        mode,
        all_fields: false,
        all_pins: false,
        replace_references: false,
    }
}

fn replaced(text: &str, find: &str, replacement: &str, mode: Mode, match_case: bool) -> (String, bool) {
    let mut text = text.to_string();
    let changed = search(find, mode, match_case).replace_in(&mut text, find, replacement);
    (text, changed)
}

#[test]
fn plain_and_whole_word_matches() {
    assert!(search("r1", Mode::Plain, false).matches("Resistor R1"));
    assert!(!search("r1", Mode::Plain, true).matches("Resistor R1"));
    assert!(search("R1", Mode::WholeWord, false).matches("R10 R1"));
    assert!(!search("R1", Mode::WholeWord, false).matches("R10 xR1 R1_A"));
    assert!(search("R1", Mode::WholeWord, false).matches("(R1)"));
}

#[test]
fn wildcard_matches_the_whole_text() {
    assert!(search("R*", Mode::Wildcard, false).matches("r10"));
    assert!(search("R?", Mode::Wildcard, true).matches("R1"));
    assert!(!search("R?", Mode::Wildcard, true).matches("R10"));
    assert!(search("*1*", Mode::Wildcard, true).matches("C10"));
    assert!(!search("*1", Mode::Wildcard, true).matches("C10"));
    assert!(search("a*b*c", Mode::Wildcard, true).matches("aXbYbZc"));
}

#[test]
fn replace_keeps_the_original_case_outside_the_matches() {
    assert_eq!(replaced("Abc aBc", "ABC", "X", Mode::Plain, false), ("X X".to_string(), true));
    assert_eq!(replaced("Abc aBc", "ABC", "X", Mode::Plain, true), ("Abc aBc".to_string(), false));
    assert_eq!(replaced("R1 R10 R1", "R1", "R2", Mode::WholeWord, true), ("R2 R10 R2".to_string(), true));
    assert_eq!(replaced("a*b", "*", "-", Mode::Wildcard, true), ("a-b".to_string(), true));
    assert_eq!(replaced("", "x", "y", Mode::Plain, true), (String::new(), false));
}

/// The arguments of `schematic.replace` for a match of `schematic.find`.
fn replacing(found: &Value, find: &str, replacement: &str) -> Value {
    let mut args = json!({ "find": find, "replace": replacement, "document": found["document"], "sheet": found["sheet"], "item": found["item"] });
    if found["kind"] == "field" {
        args["field"] = found["name"].clone();
    }
    args
}

#[test]
fn replace_changes_the_one_match_while_it_still_matches() {
    let (_dir, mut engine) = project("replace");
    engine
        .apply_batch(&[
            call("label.add", json!({ "document": "p.kicad_sch", "text": "NET1", "at": [25_400_000, 25_400_000] })),
            call("text.add", json!({ "document": "p.kicad_sch", "text": "see NET1", "at": [25_400_000, 50_800_000] })),
            call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [50_800_000, 25_400_000] })),
        ])
        .unwrap();
    let found = |engine: &crate::core::Engine, find: &str| engine.query("schematic.find", &json!({ "find": find })).unwrap()["matches"].as_array().unwrap().clone();
    let text = found(&engine, "NET1").into_iter().find(|found| found["kind"] == "text").expect("the text matches");

    let applied = engine.apply_batch(&[call("schematic.replace", replacing(&text, "NET1", "NET2"))]).unwrap();
    assert_eq!((applied.output[0]["replaced"].clone(), applied.diff.modified.len()), (json!(true), 1));
    assert_eq!(found(&engine, "NET1").len(), 1, "the label keeps its text");
    let stale = engine.apply_batch(&[call("schematic.replace", replacing(&text, "NET1", "NET3"))]).unwrap();
    assert_eq!(stale.output[0]["replaced"], json!(false), "a match that no longer matches changes nothing");
    assert!(stale.diff.is_empty());

    let reference = found(&engine, "R1").into_iter().find(|found| found["name"] == "Reference").expect("the reference matches");
    let mut args = replacing(&reference, "R1", "R9");
    let kept = engine.apply_batch(&[call("schematic.replace", args.clone())]).unwrap();
    assert_eq!(kept.output[0]["replaced"], json!(false), "a reference changes only with replace_references");
    args["replace_references"] = json!(true);
    engine.apply_batch(&[call("schematic.replace", args)]).unwrap();
    let doc = engine.design().documents()[0];
    let shown: Vec<String> = engine
        .design()
        .screen(doc)
        .items
        .iter()
        .filter_map(|item| match item {
            SchItem::Symbol(symbol) => symbol.fields.iter().find(|field| field.id == FieldId::Reference).map(|field| field.text.text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(shown, ["R9"], "the sheet shows the new reference");
}
