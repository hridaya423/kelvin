use serde_json::json;

use crate::geom::V2;
use crate::pcb::layer::{PcbLayerId, B_CU};
use crate::pcb::track::{BoardTrack, Track};

use super::design::DocId;
use super::pcb_connectivity_tests::corpus_board;
use super::pcb_tests::call;

const ISSUE_17971: &str = "qa/data/pcbnew/issue17971/issue17971.kicad_pcb";
const PATTERN: &str = "24d674f0-f4fd-411b-8bf7-cc6e9297d826";
const IN2_CU: PcbLayerId = PcbLayerId(6);

#[test]
fn set_layer_propagates_to_member_tracks() {
    let mut engine = corpus_board(ISSUE_17971);
    let members = engine.design().pcb().generators[0].members.clone();
    assert_eq!(engine.design().pcb().generators[0].layer, B_CU);

    engine.apply_batch(&[call("item.set", json!({ "id": PATTERN, "property": "Layer", "value": "In2.Cu" }))]).unwrap();

    let board = engine.design().pcb();
    assert_eq!(board.generators[0].layer, IN2_CU);
    let member_tracks: Vec<&Track> = board
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Track(track) if members.contains(&track.uuid) => Some(track),
            _ => None,
        })
        .collect();
    assert_eq!(member_tracks.len(), members.len());
    assert!(member_tracks.iter().all(|track| track.layer == IN2_CU));
}

fn covers(track: &Track, a: V2, b: V2) -> bool {
    let span = |p: V2, q: V2| (p.y.min(q.y), p.y.max(q.y));
    let ((low, high), (track_low, track_high)) = (span(a, b), span(track.start, track.end));
    track.mid.is_none() && track.start.x == a.x && track.end.x == a.x && track_low <= low && track_high >= high
}

#[test]
fn deleting_only_a_tuning_pattern_puts_back_its_base_lines() {
    let mut engine = corpus_board(ISSUE_17971);
    let before = engine.design().render(DocId::Board);
    let generator = engine.design().pcb().generators[0].clone();

    engine.apply_batch(&[call("board_item.delete", json!({ "ids": [PATTERN] }))]).unwrap();

    let board = engine.design().pcb();
    assert!(board.generators.is_empty());
    assert!(board.tracks.iter().all(|track| !generator.members.contains(&track.uuid())));
    for (base_line, net_name) in [(&generator.pattern.base_line, "/D-"), (&generator.pattern.base_line_coupled, "/D+")] {
        let points = &base_line.as_ref().expect("the pattern has base lines").points;
        let (a, b) = (points[0], points[points.len() - 1]);
        let net = board.nets.iter().position(|name| name == net_name).expect("the board has the net") as i32;
        let straight = board.tracks.iter().any(|track| matches!(track, BoardTrack::Track(t) if t.net == net && t.layer == B_CU && covers(t, a, b)));
        assert!(straight, "no straight track of {net_name} covers its base line");
    }

    engine.undo().unwrap();
    assert_eq!(engine.design().render(DocId::Board), before);
}

#[test]
fn moving_a_lone_tuning_pattern_slides_it_along_its_line() {
    let mut engine = corpus_board(ISSUE_17971);
    let before = engine.design().render(DocId::Board);
    let generator = engine.design().pcb().generators[0].clone();

    engine.apply_batch(&[call("board.move_tuning_pattern", json!({ "id": PATTERN, "dy": 500_000 }))]).unwrap();

    let board = engine.design().pcb();
    let moved = &board.generators[0];
    assert_eq!(moved.pattern.origin, generator.pattern.origin + V2::new(0, 500_000));
    assert!(!moved.members.is_empty());
    assert!(moved.members.iter().all(|member| board.tracks.iter().any(|track| track.uuid() == *member)));

    engine.undo().unwrap();
    assert_eq!(engine.design().render(DocId::Board), before);
}

#[test]
fn the_generators_query_lists_the_manager_table() {
    let engine = corpus_board(ISSUE_17971);
    let listed = engine.query("board.generators", &json!({})).unwrap();
    assert_eq!(
        listed,
        json!({ "tables": [{ "name": "Tuning Pattern", "rows": [{ "id": PATTERN, "net": "/D-", "tuning": "" }] }] })
    );

    let engine = corpus_board("qa/data/pcbnew/diff_pair_uncoupled_tuning_drc.kicad_pcb");
    let listed = engine.query("board.generators", &json!({})).unwrap();
    assert_eq!(listed["tables"][0]["rows"][0]["tuning"], json!("42.7173 mm (tuned)"));
}

#[test]
fn the_point_editor_sets_the_amplitude_of_a_tuning_pattern() {
    let mut engine = corpus_board(ISSUE_17971);
    let before = engine.design().render(DocId::Board);

    let points = engine.query("board_item.edit_points", &json!({ "id": PATTERN })).unwrap();
    assert_eq!(
        points,
        json!({
            "points": [[165_030_000, 68_678_006], [165_030_000, 74_219_129], [166_580_002, 68_678_006], [166_580_002, 70_178_006]],
            "lines": []
        })
    );

    let drag = json!({ "id": PATTERN, "point": 2, "to": [167_080_002, 68_678_006] });
    engine.apply_batch(&[call("board_item.move_point", drag)]).unwrap();
    let pattern = &engine.design().pcb().generators[0].pattern;
    assert_eq!(pattern.max_amplitude, 1_500_000);
    assert_eq!(pattern.initial_side, crate::pcb::generator::MeanderSide::Left);

    engine.undo().unwrap();
    assert_eq!(engine.design().render(DocId::Board), before);
}
