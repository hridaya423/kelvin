use serde_json::{Value, json};

use super::Engine;
use super::pcb_tests::{board, call};

fn segment(id: u32, y: f64, layer: &str) -> String {
    format!("(segment (start 0 {y}) (end 10 {y}) (width 0.25) (layer \"{layer}\") (uuid \"eeeeeeee-0000-4000-8000-{id:012}\"))")
}

fn id(id: u32) -> String {
    format!("eeeeeeee-0000-4000-8000-{id:012}")
}

fn select(engine: &Engine, args: Value) -> Value {
    engine.query("board.select_point", &args).unwrap()
}

#[test]
fn a_click_prefers_the_active_layer() {
    let engine = board("point-layer", &[segment(1, 0.0, "F.Cu"), segment(2, 0.1, "B.Cu")].concat());
    let front = select(&engine, json!({ "point": [5_000_000, 0], "pixel": 10_000.0 }));
    assert_eq!(front["ids"], json!([id(1)]));
    let back = select(&engine, json!({ "point": [5_000_000, 0], "pixel": 10_000.0, "layer": "B.Cu" }));
    assert_eq!(back["ids"], json!([id(2)]));
}

#[test]
fn a_click_drops_the_sloppier_hit() {
    let engine = board("point-slop", &[segment(1, 0.0, "F.Cu"), segment(3, 0.2, "F.Cu")].concat());
    let hit = select(&engine, json!({ "point": [5_000_000, 130_000], "pixel": 1_000.0 }));
    assert_eq!(hit["ids"], json!([id(3)]));
}

#[test]
fn a_click_on_a_via_over_a_track_takes_the_via() {
    let via = "(via (at 5 0) (size 0.6) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000009\"))";
    let engine = board("point-via", &[segment(1, 0.0, "F.Cu"), via.to_string()].concat());
    let hit = select(&engine, json!({ "point": [5_000_000, 0], "pixel": 10_000.0 }));
    assert_eq!(hit["ids"], json!([id(9)]));
    let miss = select(&engine, json!({ "point": [5_000_000, 3_000_000], "pixel": 10_000.0 }));
    assert_eq!(miss["ids"], json!([]));
}

#[test]
fn a_click_outside_the_entered_group_leaves_it() {
    let mut engine = board("point-group", &[segment(1, 0.0, "F.Cu"), segment(4, 1.0, "F.Cu"), segment(3, 5.0, "F.Cu")].concat());
    engine.apply_batch(&[call("board_item.group", json!({ "ids": [id(1), id(4)] }))]).unwrap();
    let group = engine.design().pcb().groups[0].uuid.to_string();
    let inside = select(&engine, json!({ "point": [5_000_000, 0], "pixel": 10_000.0, "entered_group": group }));
    assert_eq!((inside["ids"].clone(), inside["entered_group"].clone()), (json!([id(1)]), json!(group)));
    let outside = select(&engine, json!({ "point": [5_000_000, 5_000_000], "pixel": 10_000.0, "entered_group": group }));
    assert_eq!((outside["ids"].clone(), outside["entered_group"].clone()), (json!([id(3)]), Value::Null));
    let promoted = select(&engine, json!({ "point": [5_000_000, 0], "pixel": 10_000.0 }));
    assert_eq!(promoted["ids"], json!([group]));
}

#[test]
fn filter_selection_keeps_what_the_options_name_and_drops_pads_and_unnamed_kinds() {
    let via = "(via (at 5 0) (size 0.6) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000009\"))";
    let outline = "(gr_line (start 0 0) (end 10 0) (layer \"Edge.Cuts\") (width 0.1) (uuid \"eeeeeeee-0000-4000-8000-000000000007\"))";
    let silk = "(gr_line (start 0 1) (end 10 1) (layer \"F.SilkS\") (width 0.1) (uuid \"eeeeeeee-0000-4000-8000-000000000008\"))";
    let engine = board("filter-selection", &[segment(1, 0.0, "F.Cu"), via.to_string(), outline.to_string(), silk.to_string()].concat());
    let all = json!([id(1), id(9), id(7), id(8)]);
    let kept = |options: Value| {
        let mut args = options;
        args["ids"] = all.clone();
        engine.query("board.filter_selection", &args).unwrap()["ids"].clone()
    };
    assert_eq!(kept(json!({})), json!([id(1), id(9), id(7), id(8)]), "every option is on by default");
    assert_eq!(kept(json!({ "tracks": false })), json!([id(9), id(7), id(8)]));
    assert_eq!(kept(json!({ "vias": false, "board_outline": false })), json!([id(1), id(8)]));
    assert_eq!(kept(json!({ "tech_layer_items": false })), json!([id(1), id(9), id(7)]), "the outline layer is its own option");
    assert_eq!(kept(json!({ "tracks": false, "vias": false, "tech_layer_items": false, "board_outline": false })), json!([]));
}
