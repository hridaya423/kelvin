use serde_json::{Value, json};

use super::pcb_tests::{board, call, footprint};

const NOTE: &str = "(gr_text \"Check R1 value\" (at 1 1) (layer \"F.SilkS\") (uuid \"dddddddd-0000-4000-8000-000000000007\") (effects (font (size 1 1) (thickness 0.15))))";

fn hits(engine: &mut super::Engine, args: Value) -> Vec<(String, String)> {
    let found = engine.apply_batch(&[call("board.find", args)]).unwrap().output[0].clone();
    found["hits"].as_array().unwrap().iter().map(|hit| (hit["kind"].as_str().unwrap().to_owned(), hit["text"].as_str().unwrap().to_owned())).collect()
}

#[test]
fn find_footprint_matches_the_reference_in_any_case_and_refuses_an_unknown_one() {
    let mut engine = board("find-footprint", &footprint(""));
    let found = engine.apply_batch(&[call("board.find_footprint", json!({ "reference": " r1 " }))]).unwrap().output[0].clone();
    assert_eq!((found["id"].as_str(), found["reference"].as_str()), (Some(super::pcb_tests::FOOTPRINT), Some("R1")));
    assert!(engine.apply_batch(&[call("board.find_footprint", json!({ "reference": "R9" }))]).is_err());
    assert!(engine.apply_batch(&[call("board.find_footprint", json!({ "reference": "  " }))]).is_err());
}

#[test]
fn find_lists_the_footprint_then_the_board_text_in_kicads_order_and_honors_the_search_options() {
    let mut engine = board("find", &format!("{}\n{NOTE}", footprint("")));
    let undoable = engine.can_undo();
    let all = hits(&mut engine, json!({ "find": "r1" }));
    assert_eq!(all, [("footprint".to_owned(), "R1".to_owned()), ("text".to_owned(), "Check R1 value".to_owned())]);
    assert_eq!(hits(&mut engine, json!({ "find": "r1", "match_case": true })), [], "match case");
    assert_eq!(hits(&mut engine, json!({ "find": "r1", "references": false, "texts": false })), [], "only the reference was a hit of the footprint");
    assert_eq!(hits(&mut engine, json!({ "find": "10k", "texts": false })), [("footprint".to_owned(), "10k".to_owned())], "the value");
    assert_eq!(hits(&mut engine, json!({ "find": "value", "mode": "whole_word" })).len(), 1, "a whole word");
    assert_eq!(hits(&mut engine, json!({ "find": "valu", "mode": "whole_word" })), [], "not a whole word");
    assert_eq!(hits(&mut engine, json!({ "find": "R?", "mode": "wildcard" })), [("footprint".to_owned(), "R1".to_owned())], "a wildcard matches the whole text");
    assert!(engine.apply_batch(&[call("board.find", json!({ "find": "" }))]).is_err());
    assert_eq!(engine.can_undo(), undoable, "a search changes nothing");
}
