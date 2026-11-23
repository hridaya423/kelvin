use serde_json::json;

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::layer::F_CU;
use crate::pcb::track::BoardTrack;

use super::pcb_connectivity_tests::corpus_board;
use super::Engine;
use super::pcb_tests::{board as made_board, call};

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

const MM: i32 = 1_000_000;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Routing {
    Via(V2),
    Track(V2, V2, i32),
}

fn rect_of(board: &Board, name: &str) -> (V2, V2) {
    let zone = board.zones.iter().find(|zone| zone.is_rule_area && zone.name == name).unwrap();
    let points = &zone.outline[0].points;
    let low = points.iter().fold(V2::new(i32::MAX, i32::MAX), |low, p| V2::new(low.x.min(p.x), low.y.min(p.y)));
    let high = points.iter().fold(V2::new(i32::MIN, i32::MIN), |high, p| V2::new(high.x.max(p.x), high.y.max(p.y)));
    (low, high)
}

fn routing_in(board: &Board, name: &str) -> Vec<Routing> {
    let (low, high) = rect_of(board, name);
    let inside = |p: V2| p.x >= low.x && p.x <= high.x && p.y >= low.y && p.y <= high.y;
    let mut found: Vec<Routing> = board
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Via(via) if inside(via.pos) => Some(Routing::Via(via.pos)),
            BoardTrack::Track(track) if track.layer == F_CU && inside(track.start) && inside(track.end) => Some(Routing::Track(track.start, track.end, track.width)),
            _ => None,
        })
        .collect();
    found.sort();
    found
}

fn footprint_near(board: &Board, y: i32) -> &Footprint {
    board.footprints.iter().find(|footprint| (footprint.pos.y - y).abs() < 6 * MM).expect("a footprint of the channel")
}

fn kicad_rotate_90(p: V2) -> V2 {
    V2::new(p.y, -p.x)
}

fn moved(routing: &[Routing], by: impl Fn(V2) -> V2) -> Vec<Routing> {
    let mut moved: Vec<Routing> = routing
        .iter()
        .map(|item| match item {
            Routing::Via(p) => Routing::Via(by(*p)),
            Routing::Track(a, b, width) => Routing::Track(by(*a), by(*b), *width),
        })
        .collect();
    moved.sort();
    moved
}

fn set_footprint(engine: &mut Engine, id: Kiid, property: &str, value: serde_json::Value) {
    engine.apply_batch(&[call("item.set", json!({ "id": id.to_string(), "property": property, "value": value }))]).unwrap();
}

#[test]
fn repeating_without_an_anchor_moves_each_copy_by_the_difference_of_the_two_area_centres() {
    let mut engine = corpus_board(ISSUE_21184);
    let before = engine.design().pcb().clone();
    let (ref_low, ref_high) = rect_of(&before, "Test1");
    let (target_low, target_high) = rect_of(&before, "Test2");
    let disp = V2::new((target_low.x + target_high.x) / 2 - (ref_low.x + ref_high.x) / 2, (target_low.y + target_high.y) / 2 - (ref_low.y + ref_high.y) / 2);
    assert_eq!(disp, V2::new(0, 13 * MM), "the centres of the two channels are 13 mm apart");
    let ref_routing = routing_in(&before, "Test1");
    assert!(ref_routing.len() > 5, "the reference holds routing: {ref_routing:?}");
    let target_footprint = footprint_near(&before, 77 * MM).uuid;
    let (ref_pos, ref_orient) = {
        let footprint = footprint_near(&before, 64 * MM);
        (footprint.pos, footprint.orient)
    };
    set_footprint(&mut engine, target_footprint, "Position Y", json!(80 * MM));
    let reference = zone_id(&before, "Test1");
    engine.apply_batch(&[call("board.repeat_layout", json!({ "reference": reference }))]).unwrap();
    let after = engine.design().pcb();
    assert_eq!(routing_in(after, "Test1"), ref_routing, "the reference keeps its routing");
    assert_eq!(routing_in(after, "Test2"), moved(&ref_routing, |p| p + disp), "the target holds the routing of the reference moved by the difference of the centres");
    let placed = footprint_near(after, 77 * MM);
    assert_eq!((placed.pos, placed.orient.degrees()), (ref_pos + disp, ref_orient.degrees()), "the footprint of the target takes the placement of the reference moved by the same amount");
    let (new_low, new_high) = rect_of(after, "Test2");
    assert_eq!((new_low, new_high), (ref_low + disp, ref_high + disp), "the outline of the target is the outline of the reference moved by the same amount");
}

#[test]
fn repeating_with_an_anchor_rotates_the_copy_by_the_difference_of_the_anchor_orientations_and_lands_the_anchor_on_its_partner() {
    let mut engine = corpus_board(ISSUE_21184);
    let before = engine.design().pcb().clone();
    let ref_routing = routing_in(&before, "Test1");
    let (anchor_reference, anchor_pos) = {
        let footprint = footprint_near(&before, 64 * MM);
        (footprint.reference().to_string(), footprint.pos)
    };
    let (target_footprint, target_pos) = {
        let footprint = footprint_near(&before, 77 * MM);
        (footprint.uuid, footprint.pos)
    };
    set_footprint(&mut engine, target_footprint, "Orientation", json!(90.0));
    let reference = zone_id(&before, "Test1");
    engine.apply_batch(&[call("board.repeat_layout", json!({ "reference": reference, "anchor": anchor_reference, "copy_other_items": false }))]).unwrap();
    let after = engine.design().pcb();
    let disp = target_pos - kicad_rotate_90(anchor_pos);
    let expected = moved(&ref_routing, |p| kicad_rotate_90(p) + disp);
    let found: Vec<Routing> = {
        let mut found: Vec<Routing> = after
            .tracks
            .iter()
            .filter_map(|track| match track {
                BoardTrack::Via(via) => Some(Routing::Via(via.pos)),
                BoardTrack::Track(track) if track.layer == F_CU => Some(Routing::Track(track.start, track.end, track.width)),
                _ => None,
            })
            .collect();
        found.sort();
        found
    };
    for item in &expected {
        assert!(found.contains(item), "the copy holds {item:?}, which is the reference rotated by 90 degrees about the origin and moved by {disp:?}");
    }
    let placed = footprint_near(after, 77 * MM);
    assert_eq!((placed.pos, placed.orient.degrees()), (target_pos, 90.0), "the anchor stays on its partner and turns by the difference of the orientations");
}

fn channel_footprint(id: u32, reference: &str, sheet: &str, at: (i32, i32), pads: &str) -> String {
    format!(
        "(footprint \"R\" (layer \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-{id:012}\") (at {} {}) \
         (property \"Reference\" \"{reference}\" (at 0 -4 0) (layer \"F.Fab\") (uuid \"dddddddd-0000-4000-8000-1{id:011}\") (effects (font (size 1 1) (thickness 0.15)))) \
         (path \"/aaaaaaaa-0000-4000-8000-000000000001/aaaaaaaa-0000-4000-8000-{id:012}\") (sheetname \"{sheet}\") (sheetfile \"channel.kicad_sch\") {pads})",
        at.0, at.1
    )
}

fn channel_pad(x: i32, y: i32, width: i32, net: &str) -> String {
    format!("(pad \"1\" smd rect (at {x} {y}) (size {width} 1) (layers \"F.Cu\") (net \"{net}\"))")
}

fn outline_extent(board: &Board, name: &str) -> (V2, V2) {
    let zone = board.zones.iter().find(|zone| zone.name == name).unwrap_or_else(|| panic!("{name} is a zone of the board"));
    let points = &zone.outline[0].points;
    assert!(points.windows(2).all(|pair| pair[0].x == pair[1].x || pair[0].y == pair[1].y), "the outline has only horizontal and vertical sides: {points:?}");
    let low = points.iter().fold(V2::new(i32::MAX, i32::MAX), |low, p| V2::new(low.x.min(p.x), low.y.min(p.y)));
    let high = points.iter().fold(V2::new(i32::MIN, i32::MIN), |high, p| V2::new(high.x.max(p.x), high.y.max(p.y)));
    (low, high)
}

#[test]
fn a_generated_rule_area_spans_the_footprints_and_the_tracks_on_nets_of_the_channel_with_a_margin_of_a_tenth_of_a_millimetre() {
    let first = channel_footprint(1, "R1", "/Ch1/", (10, 10), &channel_pad(0, 0, 2, "LOCAL1"));
    let second = channel_footprint(2, "R2", "/Ch2/", (30, 20), &[channel_pad(-3, 0, 1, "LOCAL2"), channel_pad(3, 0, 1, "SHARED")].concat());
    let third = channel_footprint(3, "R3", "/Ch1/", (12, 10), &channel_pad(0, 0, 2, "SHARED"));
    let local_track = "(segment (start 10 10) (end 10 16) (width 0.25) (layer \"F.Cu\") (net \"LOCAL1\") (uuid \"eeeeeeee-0000-4000-8000-000000000001\"))";
    let foreign_track = "(segment (start 12 10) (end 12 40) (width 0.25) (layer \"F.Cu\") (net \"SHARED\") (uuid \"eeeeeeee-0000-4000-8000-000000000002\"))";
    let mut engine = made_board("generate-made", &[first, second, third, local_track.to_string(), foreign_track.to_string()].concat());
    engine.apply_batch(&[call("board.generate_rule_areas", json!({ "sheets": ["/Ch1/", "/Ch2/"] }))]).unwrap();
    let board = engine.design().pcb();
    let mm = |x: f64, y: f64| V2::new((x * 1e6).round() as i32, (y * 1e6).round() as i32);
    assert_eq!(
        outline_extent(board, "auto-placement-area-/Ch2/"),
        (mm(26.4, 19.4), mm(33.6, 20.6)),
        "channel 2: the pads at 27 and 33 mm are 1 mm wide, so the footprint spans 26.5 to 33.5 by 19.5 to 20.5, and the margin adds 0.1 mm on each side"
    );
    assert_eq!(
        outline_extent(board, "auto-placement-area-/Ch1/"),
        (mm(8.9, 9.4), mm(13.1, 16.225_001)),
        "channel 1: the pads at 10 and 12 mm are 2 mm wide; the track on LOCAL1 ends at 16 mm and is 0.25 mm wide, so its box ends 0.125 mm further and KiCad adds one unit to the size of a track box; the track on SHARED belongs to pads of both channels and stays out"
    );
}

fn place_pattern_in(engine: &mut Engine, zone: &str) -> Option<Kiid> {
    let board = engine.design().pcb();
    let outline = &board.zones.iter().find(|candidate| candidate.name == zone).unwrap().outline[0].points;
    let (min_x, max_x) = outline.iter().fold((i32::MAX, i32::MIN), |(lo, hi), point| (lo.min(point.x), hi.max(point.x)));
    let (min_y, max_y) = outline.iter().fold((i32::MAX, i32::MIN), |(lo, hi), point| (lo.min(point.y), hi.max(point.y)));
    let inside = |at: V2| at.x >= min_x && at.x <= max_x && at.y >= min_y && at.y <= max_y;
    let mut tracks: Vec<_> = board
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Track(segment) if segment.mid.is_none() && inside(segment.start) && inside(segment.end) => Some((segment.uuid, segment.start, segment.end)),
            _ => None,
        })
        .collect();
    tracks.sort_by_key(|(_, start, end)| std::cmp::Reverse((*end - *start).euclidean_norm()));
    for (track, start, end) in tracks {
        let along = end - start;
        let normal = V2::new(-along.y, along.x).resize(1_500_000);
        let at = start + V2::new(along.x / 4, along.y / 4);
        let to = end - V2::new(along.x / 4, along.y / 4) + normal;
        let before = engine.design().pcb().generators.len();
        if engine.apply_batch(&[call("board.place_tuning_pattern", json!({ "track": track.to_string(), "at": [at.x, at.y], "to": [to.x, to.y] }))]).is_ok() && engine.design().pcb().generators.len() == before + 1 {
            let placed = engine.design().pcb().generators.last().unwrap();
            if !placed.members.is_empty() {
                return Some(placed.uuid);
            }
            engine.undo().unwrap();
        }
    }
    None
}

const PATTERN_TRACKS: [&str; 2] = ["190b210b-9c27-4134-8aef-1b9f1432b57d", "1eefcf4a-1104-4284-a0d8-56a3de6878b8"];

fn channels_with_a_tuning_pattern() -> Engine {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    let text = std::fs::read_to_string(std::path::Path::new(&reference).join("kicad").join(ISSUE_21184)).unwrap();
    let end = text.rfind(')').unwrap();
    let pattern = format!(
        "(generated (uuid \"aaaaaaaa-0000-4000-8000-0000000000e1\") (type tuning_pattern) (name \"Tuning Pattern\") (layer \"F.Cu\") (members \"{}\" \"{}\"))
",
        PATTERN_TRACKS[0], PATTERN_TRACKS[1]
    );
    let dir = std::env::temp_dir().join(format!("kelvin-multichannel-pattern-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("issue21184.kicad_pcb");
    std::fs::write(&file, format!("{}{pattern})
", &text[..end])).unwrap();
    Engine::open(&file).unwrap()
}

#[test]
fn repeating_the_layout_copies_a_tuning_pattern_placed_on_the_board_and_a_second_repeat_replaces_it() {
    let mut engine = corpus_board(ISSUE_21184);
    let reference = zone_id(engine.design().pcb(), "Test1");
    let pattern = place_pattern_in(&mut engine, "Test1").expect("a track of the reference area takes a tuning pattern");
    let board = engine.design().pcb();
    let original = board.generators.iter().find(|generator| generator.uuid == pattern).unwrap().clone();
    assert!(!original.members.is_empty());
    let tracks_before = board.tracks.len();
    engine.apply_batch(&[call("board.repeat_layout", json!({ "reference": reference }))]).unwrap();
    let after = engine.design().pcb();
    assert_eq!(after.generators.len(), 2, "the pattern of the reference stays and a copy appears in the target");
    let copy = after.generators.iter().find(|generator| generator.uuid != pattern).unwrap();
    assert_eq!(copy.members.len(), original.members.len(), "the copy holds as many tracks as the pattern");
    assert!(copy.members.iter().all(|member| !original.members.contains(member)), "every track of the copy is new");
    assert!(copy.members.iter().all(|member| after.tracks.iter().any(|track| track.uuid() == *member)), "the tracks of the copy are on the board");
    let ref_zone = after.zones.iter().find(|zone| zone.name == "Test1").unwrap();
    let target_zone = after.zones.iter().find(|zone| zone.name == "Test2").unwrap();
    let shift = V2::new(target_zone.outline[0].points[0].x - ref_zone.outline[0].points[0].x, target_zone.outline[0].points[0].y - ref_zone.outline[0].points[0].y);
    assert_eq!(copy.pattern.origin, original.pattern.origin + shift, "the copy moves with the area");
    assert!(after.tracks.len() > tracks_before - 1);
    engine.apply_batch(&[call("board.repeat_layout", json!({ "reference": reference }))]).unwrap();
    assert_eq!(engine.design().pcb().generators.len(), 2, "a second repeat replaces the pattern of the target and does not add another");
}

#[test]
fn repeating_the_layout_copies_a_tuning_pattern_whole_and_replaces_the_pattern_of_the_target() {
    let mut engine = channels_with_a_tuning_pattern();
    let before = engine.design().pcb().clone();
    assert_eq!(before.generators.len(), 1, "the board holds the pattern");
    let reference = zone_id(&before, "Test1");
    let source = before.generators[0].clone();
    let source_tracks: Vec<V2> = source.members.iter().filter_map(|member| before.tracks.iter().find(|track| track.uuid() == *member)).filter_map(|track| match track {
        BoardTrack::Track(track) => Some(track.start),
        _ => None,
    }).collect();
    assert_eq!(source_tracks.len(), 2);
    let disp = V2::new(0, 13 * MM);
    for pass in 0..2 {
        engine.apply_batch(&[call("board.repeat_layout", json!({ "reference": reference }))]).unwrap();
        let board = engine.design().pcb();
        assert_eq!(board.generators.len(), 2, "pass {pass}: the reference keeps its pattern and the target holds one copy");
        let copy = board.generators.iter().find(|generator| generator.uuid != source.uuid).unwrap();
        assert_eq!(copy.pattern.origin, source.pattern.origin + disp);
        assert_eq!(copy.members.len(), 2);
        assert!(copy.members.iter().all(|member| !source.members.contains(member)), "the copy owns new tracks");
        let mut starts: Vec<V2> = copy.members.iter().filter_map(|member| board.tracks.iter().find(|track| track.uuid() == *member)).filter_map(|track| match track {
            BoardTrack::Track(track) => Some(track.start),
            _ => None,
        }).collect();
        starts.sort();
        let mut expected: Vec<V2> = source_tracks.iter().map(|start| *start + disp).collect();
        expected.sort();
        assert_eq!(starts, expected, "the tracks of the copy are the tracks of the pattern moved by the difference of the centres");
        assert!(source.members.iter().all(|member| board.tracks.iter().any(|track| track.uuid() == *member)), "the reference keeps its tracks");
    }
    engine.undo().unwrap();
    engine.undo().unwrap();
    assert_eq!(engine.design().pcb().generators.len(), 1);
}
