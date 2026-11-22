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

const HALF_CIRCLE: &str = "(gr_arc (start 10 0) (mid 0 10) (end -10 0)";

fn near(a: V2, b: V2) -> bool {
    (a.x - b.x).abs() <= 2 && (a.y - b.y).abs() <= 2
}

#[test]
fn the_keep_centre_mode_moves_an_endpoint_to_the_cursor_and_the_other_end_follows_the_radius() {
    let mut engine = board("arc-keep-center", &graphic(HALF_CIRCLE));
    move_point(&mut engine, json!({ "point": 0, "to": [0, -30_000_000], "arc_mode": "keep_center_adjust_angle_radius" }));
    let arc = shape(&engine);
    assert_eq!(arc.arc_center, mm(0, 0), "the centre stays");
    assert!(near(arc.start, mm(0, -30)), "the endpoint goes to the cursor: {:?}", arc.start);
    let radius = |p: V2| f64::from(p.x).hypot(f64::from(p.y));
    assert!((radius(arc.end) - 30_000_000.0).abs() < 4.0, "the other end takes the new radius: {:?}", arc.end);
}

#[test]
fn the_keep_radius_mode_slides_an_endpoint_along_the_circle_towards_the_cursor() {
    let mut engine = board("arc-keep-radius", &graphic(HALF_CIRCLE));
    move_point(&mut engine, json!({ "point": 0, "to": [0, -30_000_000], "arc_mode": "keep_center_ends_adjust_angle" }));
    let arc = shape(&engine);
    assert_eq!(arc.arc_center, mm(0, 0), "the centre stays");
    assert!(near(arc.start, mm(0, -10)), "the endpoint stays on the circle in the direction of the cursor: {:?}", arc.start);
    assert!(near(arc.end, mm(-10, 0)), "the other end stays: {:?}", arc.end);
}

#[test]
fn the_keep_endpoints_mode_moves_the_centre_along_the_bisector_and_keeps_both_ends() {
    let mut engine = board("arc-keep-endpoints", &graphic(HALF_CIRCLE));
    move_point(&mut engine, json!({ "point": 3, "to": [4_000_000, 5_000_000], "arc_mode": "keep_endpoints_or_start_direction" }));
    let arc = shape(&engine);
    let mut ends = [arc.start, arc.end];
    ends.sort();
    assert_eq!(ends, [mm(-10, 0), mm(10, 0)], "both ends stay");
    assert_eq!(arc.arc_center.x, 0, "the centre stays on the bisector of the ends");
    assert_ne!(arc.arc_center, mm(0, 0), "and follows the cursor along it");
}

#[test]
fn the_vertex_list_of_a_zone_is_edited_whole_and_the_zone_loses_its_fill() {
    let mut engine = board("corner-vertices", &zone());
    let listed = engine.query("board_item.vertices", &json!({ "id": ZONE })).unwrap();
    assert_eq!(listed["vertices"], json!([[0, 0], [10_000_000, 0], [10_000_000, 10_000_000], [0, 10_000_000]]));
    engine.apply_batch(&[call("board_item.set_vertices", json!({ "id": ZONE, "vertices": [[0, 0], [12_000_000, 0], [10_000_000, 10_000_000], [0, 10_000_000]] }))]).unwrap();
    assert_eq!(corners(&engine), vec![mm(0, 0), mm(12, 0), mm(10, 10), mm(0, 10)]);
    assert!(engine.apply_batch(&[call("board_item.set_vertices", json!({ "id": ZONE, "vertices": [[0, 0], [1, 1]] }))]).is_err(), "the list needs one point for each corner");
    engine.undo().unwrap();
    assert_eq!(corners(&engine), vec![mm(0, 0), mm(10, 0), mm(10, 10), mm(0, 10)]);
}

