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

#[test]
fn the_sources_query_lists_the_sheets_of_the_footprints_and_flags_those_that_have_a_rule_area() {
    let engine = corpus_board(ISSUE_21184);
    let listed = engine.query("board.rule_area_sources", &json!({})).unwrap();
    let sources = listed["sources"].as_array().unwrap();
    let sheet = |path: &str| sources.iter().find(|source| source["kind"] == "sheet" && source["key"] == path).unwrap_or_else(|| panic!("{path} in {sources:?}"));
    assert_eq!(sheet("/Test1/")["exists"], true);
    assert_eq!(sheet("/Test1/")["components"].as_array().unwrap().len(), 1);
    assert_eq!(sheet("/Test2/")["exists"], true);
}

#[test]
fn generating_a_rule_area_for_a_sheet_that_has_one_needs_replace_existing_and_then_replaces_it_with_a_rectilinear_outline() {
    let mut engine = corpus_board(ISSUE_21184);
    let before = engine.design().pcb().clone();
    let areas = |board: &Board| board.zones.iter().filter(|zone| zone.is_rule_area && zone.placement_enabled).count();
    engine.apply_batch(&[call("board.generate_rule_areas", json!({ "sheets": ["/Test1/"] }))]).unwrap();
    assert_eq!(engine.design().pcb().zones.len(), before.zones.len(), "an existing area stays without replace_existing");
    engine.apply_batch(&[call("board.generate_rule_areas", json!({ "sheets": ["/Test1/"], "replace_existing": true }))]).unwrap();
    let after = engine.design().pcb();
    assert_eq!(areas(after), areas(&before));
    let made = after.zones.iter().find(|zone| zone.name == "auto-placement-area-/Test1/").expect("the generated area");
    assert_eq!(made.placement_source, "/Test1/");
    assert!(made.outline[0].points.windows(2).all(|pair| pair[0].x == pair[1].x || pair[0].y == pair[1].y), "the outline has only horizontal and vertical sides: {:?}", made.outline[0].points);
    assert!(!after.zones.iter().any(|zone| zone.name == "Test1"), "the old area is gone");
}
