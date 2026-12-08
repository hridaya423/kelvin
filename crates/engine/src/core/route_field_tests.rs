use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};

use crate::geom::shape::ShapeRef;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_simple::ShapeSimple;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::pad::PadAttrib;
use crate::pcb::track::BoardTrack;
use crate::router::pns_counters::{self, Counter};

use super::pcb_tests::call;
use super::Engine;

fn fnv(name: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ 0x9e37_79b9_7f4a_7c15;
    for byte in name.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

fn bench_nets(board: &Board, count: usize) -> BTreeSet<i32> {
    let mut candidates: Vec<(u64, i32)> = Vec::new();
    for (code, name) in board.nets.iter().enumerate().skip(1) {
        let code = code as i32;
        let pads = board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).filter(|pad| pad.net == code && pad.attribute != PadAttrib::Npth).count();
        let zoned = board.zones.iter().chain(board.footprints.iter().flat_map(|footprint| footprint.zones.iter())).any(|zone| zone.net == code);
        let routed = board.tracks.iter().any(|track| track.net() == code && matches!(track, BoardTrack::Track(_)));
        if (2..=8).contains(&pads) && !zoned && routed {
            candidates.push((fnv(name), code));
        }
    }
    candidates.sort();
    candidates.into_iter().take(count).map(|(_, code)| code).collect()
}

fn line(track: &BoardTrack) -> String {
    match track {
        BoardTrack::Track(track) => format!("T {} {} {} {:?} {:?} {:?}", track.net, track.layer.0, track.width, track.start, track.mid, track.end),
        BoardTrack::Via(via) => format!("V {} {:?}", via.net, via.pos),
    }
}

fn others(board: &Board, nets: &BTreeSet<i32>) -> BTreeMap<Kiid, String> {
    board.tracks.iter().filter(|track| !nets.contains(&track.net())).map(|track| (track.uuid(), line(track))).collect()
}

struct Run {
    output: Value,
    left: usize,
    existing_changed: usize,
    collision_pairs: u64,
    vias: usize,
    designer_vias: usize,
    length: f64,
    designer_length: f64,
}

fn length_of(board: &Board, nets: &BTreeSet<i32>) -> (f64, usize) {
    let mut length = 0.0;
    let mut vias = 0;
    for track in board.tracks.iter().filter(|track| nets.contains(&track.net())) {
        match track {
            BoardTrack::Track(track) => length += f64::from(track.end.x - track.start.x).hypot(f64::from(track.end.y - track.start.y)),
            BoardTrack::Via(_) => vias += 1,
        }
    }
    (length / 1e6, vias)
}

fn run(folder: &str, project: &str, pick: Result<usize, &[&str]>, args: Value) -> Run {
    let from = crate::test_ref::reference(folder);
    let dir = std::env::temp_dir().join(format!("kelvin-route-field-{}-{}", project.replace('.', "-"), std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(&from).unwrap().flatten() {
        if entry.path().is_file() {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
    }
    let mut engine = Engine::open(&dir.join(project)).unwrap();
    let board = engine.design().pcb();
    let nets: BTreeSet<i32> = match pick {
        Ok(count) => bench_nets(board, count),
        Err(names) => names.iter().map(|name| board.find_net_by_name(name).unwrap()).collect(),
    };
    let (designer_length, designer_vias) = length_of(board, &nets);
    let ids: Vec<String> = board.tracks.iter().filter(|track| nets.contains(&track.net())).map(|track| track.uuid().to_string()).collect();
    let names: Vec<String> = nets.iter().map(|net| board.nets[*net as usize].clone()).collect();
    engine.apply_batch(&[call("item.delete", json!({ "ids": ids }))]).unwrap();
    let before = others(engine.design().pcb(), &nets);
    let mut args = args;
    args["nets"] = json!(names);
    pns_counters::reset();
    let applied = engine.apply_batch(&[call("board.autoroute", args)]).unwrap();
    let collision_pairs = pns_counters::get(Counter::CollisionPairs);
    let board = engine.design().pcb();
    let after = others(board, &nets);
    let existing_changed = before.iter().filter(|(uuid, text)| after.get(*uuid) != Some(*text)).count() + after.keys().filter(|uuid| !before.contains_key(*uuid)).count();
    let left = engine.design().connectivity().unwrap().unconnected_edges().into_iter().filter(|edge| nets.contains(&edge.net)).count();
    let (length, vias) = length_of(board, &nets);
    let _ = std::fs::remove_dir_all(&dir);
    Run { output: applied.output[0].clone(), left, existing_changed, collision_pairs, vias, designer_vias, length, designer_length }
}

fn report(name: &str, run: &Run) {
    println!(
        "FIELD {name}: routed {}/{} left {} vias {} (designer {}) length {:.2} mm (designer {:.2}) collision_pairs {} existing_changed {} floor {} field {} failed {}",
        run.output["routed"], run.output["connections"], run.left, run.vias, run.designer_vias, run.length, run.designer_length, run.collision_pairs, run.existing_changed, run.output["floor"], run.output["field"], run.output["failed"]
    );
}

#[test]
#[ignore = "routes corpus boards: minutes in a debug build"]
fn the_field_search_routes_the_bench_boards_without_moving_existing_copper() {
    let only = std::env::var("FIELD_BOARD").unwrap_or_default();
    let field_only = json!({ "variants": std::env::var("FIELD_VARIANTS").is_ok(), "field": std::env::var("FIELD_OFF").is_err(), "pairs": std::env::var("FIELD_PAIRS").is_ok(), "via_cost": std::env::var("FIELD_VIA").ok().and_then(|text| text.parse::<i64>().ok()).unwrap_or(30_000_000) });
    let cases: [(&str, &str, &str, Result<usize, &[&str]>); 6] = [
        ("ecc83", "kicad/demos/ecc83", "ecc83-pp.kicad_pro", Ok(8)),
        ("pic", "kicad/demos/pic_programmer", "pic_programmer.kicad_pro", Ok(8)),
        ("multichannel", "kicad/demos/multichannel", "multichannel_mixer.kicad_pro", Ok(12)),
        ("cm5", "kicad/demos/cm5_minima", "CM5_MINIMA_3.kicad_pro", Ok(12)),
        ("stickhub", "kicad/demos/stickhub", "StickHub.kicad_pro", Err(&["/D+", "/D-"])),
        ("jetson", "kicad/demos/jetson-agx-thor-baseboard", "jetson-agx-thor-baseboard.kicad_pro", Ok(8)),
    ];
    for (name, folder, project, pick) in cases {
        if !only.is_empty() && !only.split(',').any(|wanted| wanted == name) {
            continue;
        }
        let started = std::time::Instant::now();
        let result = run(folder, project, pick, field_only.clone());
        report(name, &result);
        println!("FIELD {name}: {:.1} s passes {}", started.elapsed().as_secs_f64(), result.output["passes"]);
        assert_eq!(result.existing_changed, 0, "{name}");
        if matches!(name, "pic" | "multichannel" | "cm5") {
            assert_eq!(result.left, 0, "{name}");
        }
    }
}

#[test]
fn a_stamp_holds_the_distance_to_a_polygon_inside_its_clearance() {
    let corners = [V2::new(800_000, 400_000), V2::new(1_200_000, 800_000), V2::new(800_000, 1_200_000), V2::new(400_000, 800_000)];
    let pad = ShapeSimple::from_line_chain(&ShapeLineChain::from_points(&corners, true));
    let reach = 200_000;
    let mut cells = vec![i32::MAX; 32 * 32];
    super::pcb_route_field::stamp(&mut cells, V2::new(0, 0), 50_000, &ShapeRef::Simple(&pad), reach);
    let slack = |x: usize, y: usize| cells[y * 32 + x];
    assert!((slack(9, 9) - 12_132).abs() <= 1, "50 um outside the clearance: {}", slack(9, 9));
    assert!((slack(10, 10) + 58_579).abs() <= 1, "inside the clearance: {}", slack(10, 10));
    assert_eq!(slack(16, 16), -reach, "inside the pad");
    assert_eq!(slack(4, 4), i32::MAX, "out of reach");
}
