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

fn vertical(id: u32, x: f64) -> String {
    format!("(gr_line (start {x} -5) (end {x} 7) (stroke (width 0.2) (type solid)) (layer \"F.SilkS\") (uuid \"{}\"))", line_id(id))
}

#[test]
fn the_crossing_of_two_items_with_active_construction_geometry_snaps_and_one_active_item_is_not_enough() {
    let engine = board("snap-construction", &format!("{}{}", line(1, 0.0, 10.0, 0.0), vertical(2, 3.0)));
    let near = json!({ "point": [3_050_000, 50_000], "grid": [700_000, 700_000] });
    let with = |construction: Value| snap(&engine, json!({ "point": near["point"], "grid": near["grid"], "construction": construction }));
    let both = with(json!([{ "id": line_id(1) }, { "id": line_id(2) }]));
    assert_eq!((&both["point"], &both["snapped"], &both["types"]), (&json!([3_000_000, 0]), &json!("anchor"), &json!(["intersection"])));
    let one = with(json!([{ "id": line_id(1) }]));
    assert_eq!(one["snapped"], json!("grid"), "the other line is not active, so its crossing is not offered");
}

#[test]
fn an_active_segment_gives_its_extension_past_the_end_and_no_point_on_the_segment() {
    let engine = board("snap-extension", &format!("{}{}", line(1, 0.0, 10.0, 0.0), vertical(2, -3.0)));
    let at = |extension_only: bool| {
        snap(
            &engine,
            json!({
                "point": [-3_050_000, 50_000],
                "grid": [700_000, 700_000],
                "construction": [{ "id": line_id(1), "extension_only": extension_only }, { "id": line_id(2) }],
            }),
        )
    };
    let extended = at(true);
    assert_eq!((&extended["point"], &extended["snapped"]), (&json!([-3_000_000, 0]), &json!("anchor")), "the half line past the start reaches the other line");
    let inside = snap(
        &engine,
        json!({ "point": [6_550_000, 50_000], "grid": [700_000, 700_000], "construction": [{ "id": line_id(1), "extension_only": true }] }),
    );
    assert_eq!(inside["snapped"], json!("grid"), "an extension only snap offers no point on the segment itself");
}

#[test]
fn a_clone_given_as_geometry_crosses_the_real_items_in_the_place_it_had_before_the_item_moved() {
    let engine = board("snap-clone", &vertical(2, 3.0));
    let clone = json!({ "kind": "segment", "start": [0, 0], "end": [1_000_000, 0], "center": [0, 0], "mid": [0, 0] });
    let id = "eeeeeeee-0000-4000-8000-000000000001";
    let args = |extension_only: bool| {
        json!({
            "point": [3_050_000, 50_000],
            "grid": [700_000, 700_000],
            "construction": [{ "id": id, "extension_only": extension_only, "geometry": clone }, { "id": line_id(2) }],
        })
    };
    let reach = snap(&engine, args(true));
    assert_eq!((&reach["point"], &reach["snapped"]), (&json!([3_000_000, 0]), &json!("anchor")), "the half line past the clone's end reaches the real line");
    let short = snap(&engine, json!({ "point": [3_050_000, 50_000], "grid": [700_000, 700_000] }));
    assert_eq!(short["snapped"], json!("grid"), "without the clone nothing is there");
}
