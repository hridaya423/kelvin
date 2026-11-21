use std::sync::Arc;

use serde_json::json;

use crate::geom::V2;

use super::pcb_tests::{board, call};
use super::Engine;
use crate::progress_reporter::ProgressReporter;

const MOVING: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const FIXED: &str = "aaaaaaaa-0000-4000-8000-000000000002";
const LOCKED: &str = "aaaaaaaa-0000-4000-8000-000000000003";

fn part(uuid: &str, number: u32, at: (i32, i32), locked: bool) -> String {
    let lock = if locked { " (locked yes)" } else { "" };
    format!(
        "(footprint \"R\" (layer \"F.Cu\"){lock} (uuid \"{uuid}\") (at {} {}) \
         (property \"Reference\" \"R{number}\" (at 0 -2 0) (layer \"F.Fab\") (uuid \"aaaaaaaa-1000-4000-8000-00000000000{number}\") (effects (font (size 1 1) (thickness 0.15)))) \
         (pad \"1\" smd rect (at -1 0) (size 1 1) (layers \"F.Cu\") (net \"N\") (uuid \"aaaaaaaa-2000-4000-8000-00000000000{number}\")) \
         (pad \"2\" smd rect (at 1 0) (size 1 1) (layers \"F.Cu\") (uuid \"aaaaaaaa-3000-4000-8000-00000000000{number}\")))",
        at.0, at.1
    )
}

fn edge(start: (i32, i32), end: (i32, i32), number: u32) -> String {
    format!(
        "(gr_line (start {} {}) (end {} {}) (stroke (width 0.1) (type solid)) (layer \"Edge.Cuts\") (uuid \"aaaaaaaa-4000-4000-8000-00000000000{number}\"))",
        start.0, start.1, end.0, end.1
    )
}

fn outline() -> String {
    [edge((0, 0), (40, 0), 1), edge((40, 0), (40, 30), 2), edge((40, 30), (0, 30), 3), edge((0, 30), (0, 0), 4)].join("\n")
}

fn position(engine: &Engine, uuid: &str) -> V2 {
    engine.design().pcb().footprints.iter().find(|footprint| footprint.uuid.to_string() == uuid).unwrap().pos
}

fn autoplace(engine: &mut Engine, command: &str, args: serde_json::Value) -> Result<(), String> {
    engine.apply_batch(&[call(command, args)]).map(|_| ()).map_err(|error| format!("{error:?}"))
}

#[test]
fn a_selected_footprint_moves_onto_the_board_next_to_the_footprint_it_connects_to_in_one_undo_step() {
    let text = format!("{}\n{}\n{}", outline(), part(MOVING, 1, (-20, -20), false), part(FIXED, 2, (10, 10), false));
    let mut engine = board("autoplace-move", &text);
    let before = position(&engine, MOVING);
    autoplace(&mut engine, "board.autoplace_selected", json!({ "ids": [MOVING] })).unwrap();
    let after = position(&engine, MOVING);
    assert_ne!(after, before);
    assert!(after.x >= 0 && after.x <= 40_000_000 && after.y >= 0 && after.y <= 30_000_000, "{after:?}");
    assert_eq!(position(&engine, FIXED), V2::new(10_000_000, 10_000_000), "the other footprint stays");
    engine.undo().unwrap();
    assert_eq!(position(&engine, MOVING), before);
}

#[test]
fn locked_footprints_stay_unless_the_locks_are_overridden() {
    let text = format!("{}\n{}\n{}", outline(), part(LOCKED, 3, (-20, -20), true), part(FIXED, 2, (10, 10), false));
    let mut engine = board("autoplace-locked", &text);
    autoplace(&mut engine, "board.autoplace_selected", json!({ "ids": [LOCKED] })).unwrap();
    assert_eq!(position(&engine, LOCKED), V2::new(-20_000_000, -20_000_000));
    autoplace(&mut engine, "board.autoplace_selected", json!({ "ids": [LOCKED], "override_locks": true })).unwrap();
    assert_ne!(position(&engine, LOCKED), V2::new(-20_000_000, -20_000_000));
}

#[test]
fn the_off_board_option_places_the_footprints_outside_the_outline() {
    let text = format!("{}\n{}\n{}", outline(), part(MOVING, 1, (-20, -20), false), part(FIXED, 2, (10, 10), false));
    let mut engine = board("autoplace-offboard", &text);
    autoplace(&mut engine, "board.autoplace_offboard", json!({})).unwrap();
    let after = position(&engine, MOVING);
    assert!(after.x >= 0 && after.y >= 0, "{after:?}");
    assert_eq!(position(&engine, FIXED), V2::new(10_000_000, 10_000_000));
}

#[test]
fn a_board_without_edges_is_refused() {
    let mut engine = board("autoplace-no-edges", &part(MOVING, 1, (-20, -20), false));
    assert!(autoplace(&mut engine, "board.autoplace_selected", json!({ "ids": [MOVING] })).is_err());
}

#[test]
fn the_progress_reporter_names_the_footprint_in_hand_and_ends_at_full_progress() {
    let text = format!("{}
{}
{}", outline(), part(MOVING, 1, (-20, -20), false), part(FIXED, 2, (10, 10), false));
    let mut engine = board("autoplace-progress", &text);
    let reporter = Arc::new(ProgressReporter::new(1));
    engine.set_progress_reporter(Some(reporter.clone()));
    autoplace(&mut engine, "board.autoplace_selected", json!({ "ids": [MOVING] })).unwrap();
    assert_eq!(reporter.message(), "Autoplacing R1");
    assert_eq!(reporter.fraction(), Some(1.0));
}

#[test]
fn a_cancelled_reporter_stops_the_autoplacer_and_changes_nothing() {
    let text = format!("{}
{}
{}", outline(), part(MOVING, 1, (-20, -20), false), part(FIXED, 2, (45, 10), false));
    let mut engine = board("autoplace-cancel", &text);
    let reporter = Arc::new(ProgressReporter::new(1));
    reporter.cancel();
    engine.set_progress_reporter(Some(reporter.clone()));
    let applied = engine.apply_batch(&[call("board.autoplace_selected", json!({ "ids": [MOVING, FIXED] }))]).unwrap();
    assert_eq!(applied.output, vec![json!({ "placed": [], "cancelled": true })]);
    assert_eq!(position(&engine, MOVING), V2::new(-20_000_000, -20_000_000));
    assert_eq!(position(&engine, FIXED), V2::new(45_000_000, 10_000_000));
}
