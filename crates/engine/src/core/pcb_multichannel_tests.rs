use serde_json::json;

use crate::pcb::board::Board;
use crate::pcb::track::BoardTrack;

use super::pcb_connectivity_tests::corpus_board;
use super::pcb_tests::call;

const ISSUE_21184: &str = "qa/data/pcbnew/issue21184/issue21184.kicad_pcb";

fn zone_id(board: &Board, name: &str) -> String {
    board.zones.iter().find(|zone| zone.is_rule_area && zone.name == name).unwrap().uuid.to_string()
}

fn vias_in(board: &Board, zone: &str) -> usize {
    let zone = board.zones.iter().find(|candidate| candidate.name == zone).unwrap();
    let (min_x, max_x) = zone.outline[0].points.iter().fold((i32::MAX, i32::MIN), |(lo, hi), point| (lo.min(point.x), hi.max(point.x)));
    let (min_y, max_y) = zone.outline[0].points.iter().fold((i32::MAX, i32::MIN), |(lo, hi), point| (lo.min(point.y), hi.max(point.y)));
    board
        .tracks
        .iter()
        .filter(|track| matches!(track, BoardTrack::Via(via) if via.pos.x >= min_x && via.pos.x <= max_x && via.pos.y >= min_y && via.pos.y <= max_y))
        .count()
}

#[test]
fn the_areas_query_lists_the_placement_rule_areas_and_checks_the_target_against_the_reference() {
    let engine = corpus_board(ISSUE_21184);
    let board = engine.design().pcb();
    let reference = zone_id(board, "Test1");
    let listed = engine.query("board.multichannel_areas", &json!({})).unwrap();
    assert_eq!(listed["areas"].as_array().unwrap().len(), 2);
    let checked = engine.query("board.multichannel_areas", &json!({ "reference": reference })).unwrap();
    let target = &checked["targets"][0];
    assert_eq!(target["name"], "Test2");
    assert_eq!(target["ok"], true, "{target}");
    assert_eq!(checked["reference"]["components"].as_array().unwrap().len(), 1);
}

#[test]
fn repeating_the_layout_copies_the_vias_and_the_placement_and_leaves_the_reference_alone() {
    let mut engine = corpus_board(ISSUE_21184);
    let before = engine.design().pcb().clone();
    let reference = zone_id(&before, "Test1");
    let (ref_vias, target_vias) = (vias_in(&before, "Test1"), vias_in(&before, "Test2"));
    assert!(ref_vias > 0);
    engine.apply_batch(&[call("board.repeat_layout", json!({ "reference": reference }))]).unwrap();
    let after = engine.design().pcb();
    assert_eq!(vias_in(after, "Test1"), ref_vias, "the reference keeps its vias");
    assert_eq!(vias_in(after, "Test2"), ref_vias, "the target holds the vias of the reference instead of its own ({target_vias})");
    let ref_zone = after.zones.iter().find(|zone| zone.name == "Test1").unwrap();
    let target_zone = after.zones.iter().find(|zone| zone.name == "Test2").unwrap();
    assert_eq!(ref_zone.outline[0].points.len(), target_zone.outline[0].points.len());
    engine.undo().expect("one step to undo");
    assert_eq!(engine.design().pcb().tracks.len(), before.tracks.len(), "one undo step takes the whole repeat back");
}
