use serde_json::json;

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::layer::{PcbLayerId, B_CU};
use crate::pcb::board::Board;
use crate::pcb::generator::{Generator, MeanderSide, TuningMode, TuningStatus};
use crate::pcb::track::{BoardTrack, Track};

use super::design::DocId;
use super::Engine;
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

type TrackShape = (i32, i32, Option<(i32, i32)>, i32, i32, i32, i32, i32);

fn track_shapes(board: &Board) -> Vec<TrackShape> {
    let mut shapes: Vec<TrackShape> = board
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Track(t) => Some((t.start.x, t.start.y, t.mid.map(|m| (m.x, m.y)), t.end.x, t.end.y, t.width, t.layer.0, t.net)),
            BoardTrack::Via(_) => None,
        })
        .collect();
    shapes.sort();
    shapes
}

#[test]
fn placing_a_tuning_pattern_where_one_was_deleted_rebuilds_it() {
    let mut rebuilt = corpus_board(ISSUE_17971);
    rebuilt.apply_batch(&[call("board.regenerate_generators", json!({}))]).unwrap();
    let expected = rebuilt.design().pcb().generators[0].pattern.clone();

    let mut engine = corpus_board(ISSUE_17971);
    let member = engine.design().pcb().generators[0].members[0];
    let inside = json!({ "track": member.to_string(), "at": [0, 0], "to": [0, 0] });
    assert!(engine.apply_batch(&[call("board.place_tuning_pattern", inside)]).is_err());

    engine.apply_batch(&[call("board_item.delete", json!({ "ids": [PATTERN] }))]).unwrap();
    let before = engine.design().render(DocId::Board);
    let (origin, end) = (V2::new(165_255_001, 68_678_006), V2::new(165_255_001, 74_219_129));
    let board = engine.design().pcb();
    let d_minus = board.nets.iter().position(|name| name == "/D-").expect("the board has /D-") as i32;
    let track = board
        .tracks
        .iter()
        .find_map(|track| match track {
            BoardTrack::Track(t) if t.net == d_minus && t.layer == B_CU && covers(t, origin, origin) => Some(t.uuid),
            _ => None,
        })
        .expect("a track of /D- runs through the origin");

    let place = json!({ "track": track.to_string(), "mode": "diff_pair", "at": [origin.x, origin.y], "to": [origin.x + 500_000, end.y] });
    engine.apply_batch(&[call("board.place_tuning_pattern", place)]).unwrap();

    let board = engine.design().pcb();
    assert_eq!(board.generators.len(), 1);
    let placed = &board.generators[0];
    assert!(!placed.members.is_empty());
    let pattern = &placed.pattern;
    assert_eq!(pattern.tuning_mode, TuningMode::DiffPair);
    assert_eq!(pattern.initial_side, MeanderSide::Left);
    assert_eq!((pattern.origin, pattern.end), (origin, end));
    assert_eq!((pattern.origin, pattern.end), (expected.origin, expected.end));
    assert_eq!(pattern.base_line, expected.base_line);
    assert_eq!(pattern.base_line_coupled, expected.base_line_coupled);
    assert_eq!((pattern.track_width, pattern.diff_pair_gap), (expected.track_width, expected.diff_pair_gap));
    assert_eq!(pattern.tuning_length, expected.tuning_length);
    assert_eq!((pattern.status, expected.status), (TuningStatus::Tuned, TuningStatus::TooShort));
    assert_eq!(pattern.last_net_name, "/D-");
    assert_eq!(track_shapes(board), track_shapes(rebuilt.design().pcb()));

    engine.undo().unwrap();
    assert_eq!(engine.design().render(DocId::Board), before);
}

fn on_segment(track: &Track, p: V2) -> bool {
    let (a, b) = (track.start, track.end);
    let cross = i64::from(b.x - a.x) * i64::from(p.y - a.y) - i64::from(b.y - a.y) * i64::from(p.x - a.x);
    let within = |lo: i32, hi: i32, v: i32| lo.min(hi) <= v && v <= lo.max(hi);
    track.mid.is_none() && cross == 0 && within(a.x, b.x, p.x) && within(a.y, b.y, p.y)
}

fn place_where_deleted(relative: &str, pattern: &str, mode: &str) -> (Engine, Generator, Kiid) {
    let mut engine = corpus_board(relative);
    let uuid = Kiid::parse(pattern).expect("a pattern uuid");
    let deleted = engine.design().pcb().generators.iter().find(|g| g.uuid == uuid).expect("the board has the pattern").clone();
    engine.apply_batch(&[call("board_item.delete", json!({ "ids": [pattern] }))]).unwrap();
    let others: Vec<Kiid> = engine.design().pcb().generators.iter().map(|g| g.uuid).collect();

    let p = &deleted.pattern;
    let track = engine
        .design()
        .pcb()
        .tracks
        .iter()
        .find_map(|track| match track {
            BoardTrack::Track(t) if t.layer == deleted.layer && on_segment(t, p.origin) => Some(t.uuid),
            _ => None,
        })
        .expect("a track runs through the origin");
    let points = &p.base_line.as_ref().expect("the pattern has a base line").points;
    let d = points[points.len() - 1] - points[points.len() - 2];
    let scale = 500_000.0 / f64::from(d.x).hypot(f64::from(d.y));
    let left = V2::new((f64::from(d.y) * scale).round() as i32, (-f64::from(d.x) * scale).round() as i32);
    let to = if p.initial_side == MeanderSide::Left { p.end + left } else { p.end - left };

    let place = json!({ "track": track.to_string(), "mode": mode, "at": [p.origin.x, p.origin.y], "to": [to.x, to.y] });
    engine.apply_batch(&[call("board.place_tuning_pattern", place)]).unwrap();
    let placed = engine.design().pcb().generators.iter().map(|g| g.uuid).find(|uuid| !others.contains(uuid)).expect("a new pattern");
    (engine, deleted, placed)
}

fn assert_placed_and_stable(engine: &mut Engine, deleted: &Generator, uuid: Kiid, mode: TuningMode) -> Generator {
    let board = engine.design().pcb();
    let placed = board.generators.iter().find(|g| g.uuid == uuid).expect("the placed pattern").clone();
    assert!(placed.members.len() > 1);
    assert_eq!(placed.pattern.tuning_mode, mode);
    assert_eq!(placed.pattern.status, TuningStatus::Tuned);
    assert_eq!(placed.pattern.initial_side, deleted.pattern.initial_side);
    assert_eq!((placed.pattern.origin, placed.pattern.end), (deleted.pattern.origin, deleted.pattern.end));
    assert_eq!(placed.pattern.base_line, deleted.pattern.base_line);
    assert_eq!(placed.pattern.spacing, 600_000);
    let shapes = track_shapes(board);

    engine.apply_batch(&[call("board.regenerate_generators", json!({ "ids": [placed.uuid.to_string()] }))]).unwrap();
    let board = engine.design().pcb();
    assert_eq!(board.generators.iter().find(|g| g.uuid == uuid).expect("the placed pattern").pattern, placed.pattern);
    assert_eq!(track_shapes(board), shapes);
    placed
}

#[test]
fn a_placed_single_track_pattern_regenerates_to_the_same_tracks() {
    let (mut engine, deleted, uuid) =
        place_where_deleted("qa/data/pcbnew/tuning_generators_load_save.kicad_pcb", "4f22a815-3048-42b3-86fa-eb71720d35ae", "single");
    assert_placed_and_stable(&mut engine, &deleted, uuid, TuningMode::Single);
    assert_eq!(engine.design().pcb().generators.len(), 1);
}

#[test]
fn a_placed_skew_pattern_regenerates_to_the_same_tracks() {
    let (mut engine, deleted, uuid) =
        place_where_deleted("qa/data/pcbnew/drc_skew/drc_skew.kicad_pcb", "4f688789-a829-400a-a4c8-42cf20536cc6", "diff_pair_skew");
    let placed = assert_placed_and_stable(&mut engine, &deleted, uuid, TuningMode::DiffPairSkew);
    assert_eq!(engine.design().pcb().generators.len(), 3);
    assert_eq!(placed.pattern.last_net_name, "/net3_P");
}

#[test]
#[ignore]
fn replay_logged_sequence() {
    let spec: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::env::var("KELVIN_REPLAY").unwrap()).unwrap()).unwrap();
    let mut engine = corpus_board(spec["board"].as_str().unwrap());
    for batch in spec["batches"].as_array().unwrap() {
        let calls: Vec<_> = batch.as_array().unwrap().iter().map(|c| call(c["command"].as_str().unwrap(), c["args"].clone())).collect();
        engine.apply_batch(&calls).unwrap();
        for track in &engine.design().pcb().tracks {
            if let BoardTrack::Track(t) = track {
                eprintln!("after {} track {} {:?} {:?} {:?}", calls[0].command, t.uuid, t.start, t.mid, t.end);
            }
        }
    }
    let saved = engine.save().unwrap();
    let out = std::path::PathBuf::from(spec["out"].as_str().unwrap());
    for path in &saved {
        std::fs::copy(path, out.join(path.file_name().unwrap())).unwrap();
        eprintln!("saved {}", path.display());
    }
    let mut kept: Vec<_> = engine.design().connectivity().unwrap().unconnected_edges().into_iter().map(|e| format!("{} {:?} {:?}", e.net, e.source_pos, e.target_pos)).collect();
    kept.sort();
    eprintln!("kept edges {kept:?}");
    let reloaded = Engine::open(&saved[0]).unwrap();
    let mut board = reloaded.design().pcb().clone();
    let fresh = crate::pcb::connectivity::ConnectivityData::build(&mut board);
    let mut edges: Vec<_> = fresh.unconnected_edges().into_iter().map(|e| format!("{} {:?} {} {:?} {}", e.net, e.source_pos, board.item_uuid(e.source), e.target_pos, board.item_uuid(e.target))).collect();
    edges.sort();
    eprintln!("fresh edges {edges:?}");
    panic!("replayed");
}

#[test]
#[ignore]
fn arc_pair_of_sequence_349() {
    use crate::geom::shape_arc::ShapeArc;
    let arc7 = ShapeArc::new(V2::new(-3_540_000, 6_980_000), V2::new(-1_692_596, 6_913_842), V2::new(-1_360_000, 6_980_000), 200_000);
    let arc8 = ShapeArc::new(V2::new(-4_732_618, 5_583_000), V2::new(-3_239_983, 5_879_903), V2::new(-1_974_558, 6_725_441), 200_000);
    eprintln!("arc7 near arc8 {:?}", arc7.nearest_points_arc(&arc8));
    eprintln!("arc8 near arc7 {:?}", arc8.nearest_points_arc(&arc7));
    panic!("arcs");
}
