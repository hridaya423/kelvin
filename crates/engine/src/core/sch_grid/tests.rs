use std::path::PathBuf;

use serde_json::{Value, json};

use super::super::Engine;

const WIRE: &str = "cccccccc-0000-4000-8000-000000000001";

fn engine(name: &str) -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-sch-grid-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("t.kicad_sch");
    std::fs::write(
        &file,
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") \
             (uuid \"cccccccc-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) \
             (wire (pts (xy 0 0) (xy 12.7 0)) (stroke (width 0) (type default)) (uuid \"{WIRE}\")) (embedded_fonts no))\n"
        ),
    )
    .unwrap();
    Engine::open(&file).unwrap()
}

fn snap(engine: &Engine, at: [i64; 2], grid: &str, snap_to_grid: bool) -> Value {
    engine.query("grid.snap", &json!({ "document": "t.kicad_sch", "at": at, "grid": grid, "snap_to_grid": snap_to_grid })).unwrap()
}

#[test]
fn grid_point_wins_with_grid_snapping() {
    let engine = engine("grid");
    let snapped = snap(&engine, [100_000, 30_000], "connectable", true);
    assert_eq!(snapped, json!({ "at": [0, 0], "grid": 1_270_000, "snapped_to": "grid", "item": null }));
    let snapped = snap(&engine, [100_000, 30_000], "text", true);
    assert_eq!(snapped["at"], json!([0, 0]));
    assert_eq!(snapped["grid"], json!(254_000));
}

#[test]
fn wire_anchor_wins_without_grid_snapping() {
    let engine = engine("anchor");
    let snapped = snap(&engine, [100_000, 30_000], "wires", false);
    assert_eq!(snapped, json!({ "at": [100_000, 0], "grid": 1_270_000, "snapped_to": "anchor", "item": WIRE }));
    let past_the_end = snap(&engine, [12_730_000, 20_000], "connectable", false);
    assert_eq!(past_the_end["at"], json!([12_700_000, 0]));
}

#[test]
fn graphics_and_far_points_keep_the_point() {
    let engine = engine("none");
    let graphics = snap(&engine, [100_000, 30_000], "graphics", false);
    assert_eq!(graphics, json!({ "at": [100_000, 30_000], "grid": 1_270_000, "snapped_to": "none", "item": null }));
    let far = snap(&engine, [5_000_000, 5_000_000], "connectable", false);
    assert_eq!(far["snapped_to"], json!("none"));
}

#[test]
fn the_items_that_move_do_not_attract_the_cursor() {
    let engine = engine("skip");
    let at = json!([100_000, 30_000]);
    let kept = engine.query("grid.snap", &json!({ "document": "t.kicad_sch", "at": at, "snap_to_grid": false })).unwrap();
    assert_eq!(kept["snapped_to"], json!("anchor"));
    let skipped = engine.query("grid.snap", &json!({ "document": "t.kicad_sch", "at": at, "snap_to_grid": false, "skip": [WIRE] })).unwrap();
    assert_eq!(skipped["snapped_to"], json!("none"));
    assert_eq!(skipped["at"], at);
}
