use serde_json::{Value, json};

use super::pcb_tests::{board, line, line_id};

fn snap(engine: &super::Engine, extra: Value) -> Value {
    let mut args = json!({ "point": [100_000, 50_000], "layers": ["F.SilkS"], "pixel": 10_000.0, "grid": [1_000_000, 1_000_000] });
    for (key, value) in extra.as_object().unwrap() {
        args[key] = value.clone();
    }
    engine.query("board.snap", &args).unwrap()
}

#[test]
fn snap_takes_an_anchor_in_range_else_the_grid_or_the_line() {
    let engine = board("snap", &line(1, 0.0, 10.0, 0.0));
    let start = snap(&engine, json!({}));
    assert_eq!((&start["point"], &start["snapped"], &start["types"]), (&json!([0, 0]), &json!("anchor"), &json!(["end"])));
    assert_eq!(start["items"], json!([line_id(1)]));
    let grid = snap(&engine, json!({ "point": [5_300_000, 400_000] }));
    assert_eq!((&grid["point"], &grid["snapped"]), (&json!([5_000_000, 0]), &json!("grid")));
    let element = snap(&engine, json!({ "point": [5_300_000, 100_000], "use_grid": false }));
    assert_eq!((&element["point"], &element["snapped"]), (&json!([5_300_000, 0]), &json!("element")));
    let other_layer = snap(&engine, json!({ "layers": ["F.Cu"] }));
    assert_eq!(other_layer["snapped"], json!("grid"));
    let held = snap(&engine, json!({ "point": [5_200_000, 0], "held": [5_000_000, 0] }));
    assert_eq!((&held["point"], &held["snapped"]), (&json!([5_000_000, 0]), &json!("held")));
}

#[test]
fn an_intersection_that_no_hover_activated_snaps_nothing() {
    let crossing = format!(
        "{}(gr_line (start 3 -5) (end 3 7) (stroke (width 0.2) (type solid)) (layer \"F.SilkS\") (uuid \"{}\"))",
        line(1, 0.0, 10.0, 0.0),
        line_id(2)
    );
    let engine = board("snap-cross", &crossing);
    let at_crossing = snap(&engine, json!({ "point": [3_050_000, 50_000], "grid": [700_000, 700_000] }));
    assert_eq!((&at_crossing["point"], &at_crossing["snapped"]), (&json!([2_800_000, 0]), &json!("grid")));
}
