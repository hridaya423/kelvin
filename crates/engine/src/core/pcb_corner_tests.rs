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
fn chamfer_of_the_last_corner_appends_to_the_outline() {
    let mut engine = board("corner-chamfer-last", &zone());
    engine.apply_batch(&[call("board_item.chamfer_corner", json!({ "id": ZONE, "at": [-1_000_000, 11_000_000] }))]).unwrap();
    assert_eq!(corners(&engine), vec![mm(0, 0), mm(10, 0), mm(10, 10), V2::new(2_500_000, 10_000_000), V2::new(0, 7_500_000)]);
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

const SHAPE: &str = "dddddddd-0000-4000-8000-000000000050";

fn graphic(text: &str) -> String {
    format!("{text} (stroke (width 0.2) (type solid)) (layer \"F.SilkS\") (uuid \"{SHAPE}\"))")
}

fn shape(engine: &Engine) -> crate::pcb::shape::EdaShape {
    match &engine.design().pcb().drawings[0] {
        Drawing::Shape(shape) => shape.base.clone(),
        _ => panic!("a graphic shape"),
    }
}

fn move_point(engine: &mut Engine, handle: serde_json::Value) {
    let mut args = json!({ "id": SHAPE });
    args.as_object_mut().unwrap().extend(handle.as_object().unwrap().clone());
    engine.apply_batch(&[call("board_item.move_point", args)]).unwrap();
}

#[test]
fn a_zone_takes_the_inherited_pad_connection_and_writes_it_as_thermal() {
    let mut engine = board("zone-inherited", &zone());
    let thermal = engine.design().render(super::design::DocId::Board);
    engine.apply_batch(&[call("item.set", json!({ "id": ZONE, "property": "Pad Connections", "value": "Inherited" }))]).unwrap();
    assert_eq!(engine.design().pcb().zones[0].pad_connection, crate::pcb::zone::ZoneConnection::Inherited);
    assert_eq!(engine.design().render(super::design::DocId::Board), thermal);
}

#[test]
fn a_zone_side_moves_both_its_corners_and_unfills_the_zone() {
    let mut engine = board("point-zone", &zone());
    engine.apply_batch(&[call("board_item.move_point", json!({ "id": ZONE, "line": 0, "to": [5_000_000, -2_000_000] }))]).unwrap();
    assert_eq!(corners(&engine), vec![mm(0, -2), mm(10, -2), mm(10, 10), mm(0, 10)]);
    assert!(!engine.design().pcb().zones[0].is_filled);
    engine.apply_batch(&[call("board_item.move_point", json!({ "id": ZONE, "point": 2, "to": [12_000_000, 12_000_000] }))]).unwrap();
    assert_eq!(corners(&engine)[2], mm(12, 12));
}

#[test]
fn a_rectangle_corner_stays_a_mil_inside_the_opposite_corner() {
    let mut engine = board("point-rect", &graphic("(gr_rect (start 0 0) (end 10 10) (fill no)"));
    let points = engine.query("board_item.edit_points", &json!({ "id": SHAPE })).unwrap();
    assert_eq!(points["points"].as_array().unwrap().len(), 6);
    assert_eq!(points["lines"][0]["center"], json!([5_000_000, 0]));

    move_point(&mut engine, json!({ "point": 2, "to": [4_000_000, 3_000_000] }));
    assert_eq!((shape(&engine).start, shape(&engine).end), (mm(0, 0), mm(4, 3)));
    move_point(&mut engine, json!({ "point": 0, "to": [20_000_000, 20_000_000] }));
    assert_eq!(shape(&engine).start, V2::new(4_000_000 - 25_400, 3_000_000 - 25_400));
    move_point(&mut engine, json!({ "line": 0, "to": [9_000_000, -5_000_000] }));
    assert_eq!((shape(&engine).start, shape(&engine).end), (V2::new(4_000_000 - 25_400, -5_000_000), mm(4, 3)));
}

#[test]
fn an_arc_keeps_its_centre_or_moves_whole_in_the_default_mode() {
    let mut engine = board("point-arc", &graphic("(gr_arc (start 10 0) (mid 0 10) (end -10 0)"));
    move_point(&mut engine, json!({ "point": 0, "to": [20_000_000, 0] }));
    let arc = shape(&engine);
    assert_eq!((arc.start, arc.end, arc.arc_center), (mm(20, 0), mm(-20, 0), mm(0, 0)));
    move_point(&mut engine, json!({ "point": 3, "to": [1_000_000, 1_000_000] }));
    let arc = shape(&engine);
    assert_eq!(arc.arc_center, mm(1, 1));
    let mut ends = [arc.start, arc.end];
    ends.sort();
    assert_eq!(ends, [mm(-19, 1), mm(21, 1)]);
    assert!(engine.apply_batch(&[call("board_item.move_point", json!({ "id": SHAPE, "line": 0, "to": [0, 0] }))]).is_err(), "an indicator side does not move");
}
