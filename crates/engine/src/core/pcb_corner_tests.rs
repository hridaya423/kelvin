use serde_json::json;

use crate::geom::V2;
use crate::pcb::item::Drawing;

use super::Engine;
use super::pcb_tests::{board, call, line, line_id};

const ZONE: &str = "eeeeeeee-0000-4000-8000-000000000020";

fn zone() -> String {
    format!(
        "(zone (net 0) (net_name \"\") (layer \"F.Cu\") (uuid \"{ZONE}\") (hatch edge 0.5) (connect_pads (clearance 0.5)) \
         (min_thickness 0.25) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) \
         (polygon (pts (xy 0 0) (xy 10 0) (xy 10 10) (xy 0 10))))"
    )
}

fn corners(engine: &Engine) -> Vec<V2> {
    engine.design().pcb().zones[0].outline[0].points.clone()
}

fn mm(x: i32, y: i32) -> V2 {
    V2::new(x * 1_000_000, y * 1_000_000)
}

#[test]
fn add_corner_splits_the_nearest_side() {
    let mut engine = board("corner-add", &zone());
    engine.apply_batch(&[call("board_item.add_corner", json!({ "id": ZONE, "at": [5_000_000, -1_000_000] }))]).unwrap();
    assert_eq!(corners(&engine), vec![mm(0, 0), mm(5, 0), mm(10, 0), mm(10, 10), mm(0, 10)]);
    engine.apply_batch(&[call("board_item.add_corner", json!({ "id": ZONE, "at": [-1_000_000, 4_000_000] }))]).unwrap();
    assert_eq!(corners(&engine)[0], mm(0, 4));
    engine.apply_batch(&[call("board_item.add_corner", json!({ "id": ZONE, "at": [20_000_000, 10_000_000] }))]).unwrap();
    assert_eq!(corners(&engine)[4], mm(10, 5));
}

#[test]
fn remove_corner_keeps_three_corners() {
    let mut engine = board("corner-remove", &zone());
    engine.apply_batch(&[call("board_item.remove_corner", json!({ "id": ZONE, "corner": [10_000_000, 10_000_000] }))]).unwrap();
    assert_eq!(corners(&engine), vec![mm(0, 0), mm(10, 0), mm(0, 10)]);
    assert!(engine.apply_batch(&[call("board_item.remove_corner", json!({ "id": ZONE, "corner": [0, 0] }))]).is_err());
    assert!(engine.apply_batch(&[call("board_item.remove_corner", json!({ "id": ZONE, "corner": [1, 0] }))]).is_err());
}

#[test]
fn chamfer_corner_sets_back_a_quarter_of_the_sides() {
    let mut engine = board("corner-chamfer", &zone());
    engine.apply_batch(&[call("board_item.chamfer_corner", json!({ "id": ZONE, "at": [-1_000_000, -1_000_000] }))]).unwrap();
    assert_eq!(corners(&engine), vec![V2::new(0, 2_500_000), V2::new(2_500_000, 0), mm(10, 0), mm(10, 10), mm(0, 10)]);
}

#[test]
fn add_corner_splits_a_line_into_two() {
    let mut engine = board("corner-line", &line(1, 0.0, 10.0, 0.0));
    engine.apply_batch(&[call("board_item.add_corner", json!({ "id": line_id(1), "at": [4_000_000, 1_000_000] }))]).unwrap();
    let ends: Vec<(V2, V2)> = engine
        .design()
        .pcb()
        .drawings
        .iter()
        .map(|drawing| match drawing {
            Drawing::Shape(shape) => (shape.base.start, shape.base.end),
            _ => panic!("a line"),
        })
        .collect();
    assert_eq!(ends, vec![(mm(0, 0), mm(4, 0)), (mm(4, 0), mm(10, 0))]);
    assert_eq!(engine.design().pcb().drawings[0].uuid().to_string(), line_id(1));
    engine.apply_batch(&[call("board_item.lock", json!({ "ids": [line_id(1)], "mode": "lock" }))]).unwrap();
    assert!(engine.apply_batch(&[call("board_item.add_corner", json!({ "id": line_id(1), "at": [1_000_000, 0] }))]).is_err());
}
