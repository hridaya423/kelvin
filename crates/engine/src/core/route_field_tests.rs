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
use crate::router::pns_kicad_iface::net_handle;
use crate::router::router_tool::FieldProbe;

use super::pcb_route::RouterInputs;
use super::pcb_route_field::{CAP, TILE, stamp};
use super::pcb_tests::{board, call};
use super::route_critic_tests::{drc, on_disk};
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
    stamp(&mut cells, V2::new(0, 0), 50_000, &ShapeRef::Simple(&pad), reach);
    let slack = |x: usize, y: usize| cells[y * 32 + x];
    assert!((slack(9, 9) - 12_132).abs() <= 1, "50 um outside the clearance: {}", slack(9, 9));
    assert!((slack(10, 10) + 58_579).abs() <= 1, "inside the clearance: {}", slack(10, 10));
    assert_eq!(slack(16, 16), -reach, "inside the pad");
    assert_eq!(slack(4, 4), i32::MAX, "out of reach");
}

#[test]
fn the_field_and_the_router_agree_at_every_cell() {
    let items = concat!(
        "(footprint \"P\" (layer \"F.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000101\") (at 2 2) ",
        "(pad \"1\" smd circle (at 0 0) (size 1.4 1.4) (layers \"F.Cu\") (net \"B\") (uuid \"eeeeeeee-0000-4000-8000-000000000201\")) ",
        "(pad \"2\" smd rect (at 2.4 0 30) (size 1.2 0.6) (layers \"F.Cu\") (net \"B\") (uuid \"eeeeeeee-0000-4000-8000-000000000202\")) ",
        "(pad \"3\" smd oval (at 0 2.4) (size 1.8 0.7) (layers \"F.Cu\") (net \"B\") (uuid \"eeeeeeee-0000-4000-8000-000000000203\")) ",
        "(pad \"4\" smd roundrect (at 2.4 2.4) (size 1.1 1.1) (layers \"F.Cu\") (roundrect_rratio 0.25) (net \"B\") (uuid \"eeeeeeee-0000-4000-8000-000000000204\")) ",
        "(pad \"\" np_thru_hole circle (at 4.4 1.2) (size 0.9 0.9) (drill 0.9) (layers \"*.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000205\"))) ",
        "(footprint \"P\" (layer \"F.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000102\") (at 6 6) ",
        "(pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\") (net \"A\") (uuid \"eeeeeeee-0000-4000-8000-000000000206\"))) ",
        "(segment (start 0.5 5.3) (end 3.1 6.4) (width 0.3) (layer \"F.Cu\") (net \"B\") (uuid \"eeeeeeee-0000-4000-8000-000000000301\")) ",
        "(via (at 4.6 4.2) (size 0.8) (drill 0.4) (layers \"F.Cu\" \"B.Cu\") (net \"B\") (uuid \"eeeeeeee-0000-4000-8000-000000000302\")) ",
        "(gr_line (start 0 7.4) (end 7 7.4) (stroke (width 0.05) (type default)) (layer \"Edge.Cuts\") (uuid \"eeeeeeee-0000-4000-8000-000000000401\")) "
    );
    let engine = board("field-agrees", items);
    let pcb = engine.design().pcb();
    let net = net_handle(pcb.find_net_by_name("A").unwrap());
    let mut tool = RouterInputs::of(engine.design(), engine.project.as_ref(), None, None).build(pcb).unwrap();
    tool.use_command_settings();
    let layer = crate::pcb::layer::F_CU;
    let (width, pitch) = (200_000, 50_000);
    let half = TILE * pitch / 2;
    let radius = (f64::from(half) * std::f64::consts::SQRT_2).ceil() as i32 + width / 2 + CAP;
    let (mut checked, mut blocked, mut differ) = (0, 0, Vec::new());
    for ty in 0..5 {
        for tx in 0..5 {
            let corner = V2::new(tx * TILE * pitch, ty * TILE * pitch);
            let mut cells = vec![CAP; (TILE * TILE) as usize];
            tool.visit_obstacles(net, None, FieldProbe::Track { layer, width }, V2::new(corner.x + half, corner.y + half), radius, &mut |shape, reach, _| {
                stamp(&mut cells, corner, pitch, &shape, reach);
            });
            for iy in 0..TILE {
                for ix in 0..TILE {
                    let slack = cells[(iy * TILE + ix) as usize];
                    if slack.abs() <= 1_000 {
                        continue;
                    }
                    let at = V2::new(corner.x + ix * pitch, corner.y + iy * pitch);
                    let free = tool.segment_free(at, at, layer, net, width);
                    checked += 1;
                    blocked += usize::from(!free);
                    if (slack > 0) != free {
                        differ.push((at.x, at.y, slack, free));
                    }
                }
            }
        }
    }
    assert!(blocked > 1_000 && checked - blocked > 1_000, "{checked} cells, {blocked} blocked");
    assert!(differ.is_empty(), "{} of {checked} cells differ, first {:?}", differ.len(), &differ[..differ.len().min(20)]);
}

fn channel(name: &str, gap: f64) -> Value {
    let pad = |index: u32, at: (f64, f64), net: &str, kind: &str, size: f64| {
        let (drill, layers) = if kind == "thru_hole" { ("(drill 1)", "*.Cu") } else { ("", "F.Cu") };
        format!("(footprint \"P\" (layer \"F.Cu\") (uuid \"abababab-0001-4000-8000-{index:012}\") (at {} {}) (pad \"1\" {kind} circle (at 0 0) (size {size} {size}) {drill} (layers \"{layers}\") (net \"{net}\") (uuid \"abababab-0002-4000-8000-{index:012}\"))) ", at.0, at.1)
    };
    let middle = 100.013;
    let items = [
        pad(1, (96.0, 100.0), "N", "smd", 0.8),
        pad(2, (104.0, 100.0), "N", "smd", 0.8),
        pad(3, (100.0, middle - 15.0 - gap / 2.0), "P", "thru_hole", 30.0),
        pad(4, (100.0, middle + 15.0 + gap / 2.0), "Q", "thru_hole", 30.0),
    ]
    .concat();
    let rules = "(version 1)\n(rule w (constraint track_width (min 0.8mm) (opt 0.8mm)))\n(rule c (constraint clearance (min 0.4mm)))\n";
    let (mut engine, path) = on_disk(name, &items, rules, "{}");
    let output = engine.apply_batch(&[call("board.autoroute", json!({ "nets": ["N"], "variants": false }))]).unwrap().output.remove(0);
    engine.save().unwrap();
    assert!(!drc(&path).contains_key("Clearance"), "{name}");
    output
}

#[test]
fn a_channel_with_no_margin_is_routed_and_a_narrower_one_is_a_proven_neck() {
    for (name, gap) in [("channel-exact", 1.6), ("channel-wide", 1.61)] {
        let output = channel(name, gap);
        assert_eq!(output["routed"], 1, "{name}: {output}");
    }
    let output = channel("channel-narrow", 1.59);
    assert_eq!(output["routed"], 0, "{output}");
    let neck = &output["failed"][0]["neck"];
    assert_eq!(neck["proven"], true, "{output}");
    assert!((4_400..=5_000).contains(&neck["short_nm"].as_i64().unwrap()), "{output}");
}

fn tuned(name: &str, extra: &str) -> (Value, std::path::PathBuf) {
    let pad = |index: u32, at: (f64, f64), net: &str| {
        format!("(footprint \"P\" (layer \"F.Cu\") (uuid \"abababab-0001-4000-8000-{index:012}\") (at {} {}) (pad \"1\" smd circle (at 0 0) (size 1 1) (layers \"F.Cu\") (net \"{net}\") (uuid \"abababab-0002-4000-8000-{index:012}\"))) ", at.0, at.1)
    };
    let items = [pad(1, (100.0, 100.0), "N"), pad(2, (112.0, 100.0), "N"), extra.to_string()].concat();
    let rules = "(version 1)\n(rule len (condition \"A.NetName == 'N'\") (constraint length (min 29.5mm) (max 30.5mm)))\n";
    let (mut engine, path) = on_disk(name, &items, rules, "{}");
    let before = open_ground(&engine, &path);
    let output = engine.apply_batch(&[call("board.autoroute", json!({ "nets": ["N"], "vias": false }))]).unwrap().output.remove(0);
    engine.save().unwrap();
    assert_eq!(open_ground(&engine, &path), before, "{output}");
    (output, path)
}

fn open_ground(engine: &Engine, path: &std::path::Path) -> usize {
    let Some(code) = engine.design().pcb().find_net_by_name("GND") else { return 0 };
    let mut filled = crate::pcb::drc::job::DrcBoard::load(path).unwrap();
    filled.refill_zones();
    filled.rebuild_connectivity();
    filled.expr_board().connectivity.unconnected_edges().into_iter().filter(|edge| edge.net == code).count()
}

#[test]
fn a_net_with_a_length_window_is_tuned_into_it() {
    let (output, path) = tuned("tune-open", "");
    assert_eq!(output["routed"], 1, "{output}");
    let found = drc(&path);
    assert!(!found.contains_key("LengthOutOfRange") && !found.contains_key("Clearance") && !found.contains_key("UnconnectedItems"), "{found:?}");
}

#[test]
fn a_meander_that_would_cut_a_pour_is_not_kept() {
    let ground = |index: u32, at: (f64, f64)| {
        format!("(footprint \"G\" (layer \"F.Cu\") (uuid \"abababab-0006-4000-8000-{index:012}\") (at {} {}) (pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\") (net \"GND\") (uuid \"abababab-0007-4000-8000-{index:012}\"))) ", at.0, at.1)
    };
    let strip = |index: u32, y: f64| {
        format!(
            "{}{}(zone (net \"GND\") (layer \"F.Cu\") (uuid \"abababab-0008-4000-8000-{index:012}\") (hatch edge 0.5) (connect_pads yes (clearance 0.2)) (min_thickness 0.2) (filled_areas_thickness no) (fill yes (thermal_gap 0.3) (thermal_bridge_width 0.3)) (polygon (pts (xy 92 {}) (xy 120 {}) (xy 120 {}) (xy 92 {})))) ",
            ground(index * 2, (93.0, y)), ground(index * 2 + 1, (119.0, y)), y - 0.15, y - 0.15, y + 0.15, y + 0.15
        )
    };
    let (output, _) = tuned("tune-pour", &[strip(1, 99.1), strip(2, 100.9)].concat());
    assert_eq!(output["routed"], 0, "{output}");
    assert!(output["failed"][0]["reason"].as_str().unwrap().contains("would cut a zone of GND"), "{output}");
}

#[test]
fn a_pair_is_routed_before_a_shorter_single_net() {
    let pad = |index: u32, at: (f64, f64), net: &str, layer: &str| {
        format!("(footprint \"P\" (layer \"F.Cu\") (uuid \"abababab-0009-4000-8000-{index:012}\") (at {} {}) (pad \"1\" smd circle (at 0 0) (size 0.5 0.5) (layers \"{layer}\") (net \"{net}\") (uuid \"abababab-000a-4000-8000-{index:012}\"))) ", at.0, at.1)
    };
    let items: String = [("S", 100.0, 2.0), ("D_P", 102.0, 10.0), ("D_N", 103.0, 10.0)]
        .iter()
        .enumerate()
        .map(|(index, &(net, y, length))| [pad(index as u32 * 2, (100.0, y), net, "F.Cu"), pad(index as u32 * 2 + 1, (100.0 + length, y), net, "B.Cu")].concat())
        .collect();
    let (mut engine, _) = on_disk("order", &items, "(version 1)\n", "{}");
    let output = engine.apply_batch(&[call("board.autoroute", json!({ "vias": false }))]).unwrap().output.remove(0);
    let taken: Vec<&str> = output["failed"].as_array().unwrap().iter().filter_map(|entry| entry["net"].as_str()).collect();
    assert_eq!(taken, ["D_P", "D_N", "S"], "{output}");
}

#[test]
fn field_tiles_are_kept_only_when_no_clearance_rule_reads_more_than_the_tile_key_holds() {
    let reused = |name: &str, constraint: &str, condition: &str| {
        let rules = format!("(version 1)\n(rule r (condition \"{condition}\") (constraint {constraint} (min 0.3mm)))\n");
        let pad = "(footprint \"P\" (layer \"F.Cu\") (uuid \"abababab-000b-4000-8000-000000000001\") (at 100 100) (pad \"1\" smd circle (at 0 0) (size 1 1) (layers \"F.Cu\") (net \"N\") (uuid \"abababab-000c-4000-8000-000000000001\"))) ";
        let (engine, _) = on_disk(name, pad, &rules, "{}");
        let tool = RouterInputs::of(engine.design(), engine.project.as_ref(), None, None).build(engine.design().pcb()).unwrap();
        tool.clearances_read_only_item_classes()
    };
    for (index, condition) in ["A.NetClass == 'Default'", "A.NetName == 'N'", "A.Type == 'Via'", "A.Layer == 'F.Cu'", "A.inDiffPair('*')"].iter().enumerate() {
        assert!(reused(&format!("reuse-{index}"), "clearance", condition), "{condition}");
    }
    for (index, constraint) in ["clearance", "hole_clearance", "hole_to_hole", "edge_clearance", "physical_clearance", "physical_hole_clearance"].iter().enumerate() {
        for (other, condition) in ["A.insideArea('x')", "A.intersectsCourtyard('U1')", "A.Width > 0.1mm"].iter().enumerate() {
            assert!(!reused(&format!("noreuse-{index}-{other}"), constraint, condition), "{constraint} {condition}");
        }
    }
}
