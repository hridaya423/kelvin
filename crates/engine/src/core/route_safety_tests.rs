use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
use crate::libeval::units::EdaUnits;
use crate::pcb::drc::job::DrcBoard;
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::drc::report::{Providers, effective_exclusions, resolve_exclusions};
use crate::pcb::drc::run::run_tests;
use crate::pcb::pad::PadAttrib;
use crate::pcb::track::BoardTrack;

use super::Engine;
use super::pcb_tests::{board, call};

const BOARDS: [&str; 10] = [
    "ecc83/ecc83-pp.kicad_pcb",
    "ecc83/ecc83-pp_v2.kicad_pcb",
    "pic_programmer/pic_programmer.kicad_pcb",
    "complex_hierarchy/complex_hierarchy.kicad_pcb",
    "stickhub/StickHub.kicad_pcb",
    "multichannel/multichannel_mixer.kicad_pcb",
    "royalblue54L_feather/RoyalBlue54L-Feather.kicad_pcb",
    "openair-max/One-Air-Max.kicad_pcb",
    "kit-dev-coldfire-xilinx_5213/kit-dev-coldfire-xilinx_5213.kicad_pcb",
    "interf_u/interf_u.kicad_pcb",
];

const PLACEMENT: [&str; 9] = ["AllowedItems", "Clearance", "DrilledHolesColocated", "DrilledHolesTooClose", "EdgeClearance", "HoleClearance", "ShortingItems", "SoldermaskBridge", "TracksCrossing"];

fn pad(index: u32, at: (f64, f64), net: &str) -> String {
    format!(
        "(footprint \"P\" (layer \"F.Cu\") (uuid \"eeeeeeee-0000-4000-8000-0000000001{index:02}\") (at {} {}) \
         (pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\") (net \"{net}\") (uuid \"eeeeeeee-0000-4000-8000-0000000002{index:02}\"))) ",
        at.0, at.1
    )
}

fn segment(index: u32, a: (f64, f64), b: (f64, f64), extra: &str) -> String {
    format!(
        "(segment (start {} {}) (end {} {}) (width 0.2) {extra} (net \"A\") (uuid \"eeeeeeee-0000-4000-8000-0000000003{index:02}\")) ",
        a.0, a.1, b.0, b.1
    )
}

fn on_disk(name: &str, items: &str, rules: &str, project: &str) -> (Engine, PathBuf) {
    let dir = crate::test_ref::scratch(&format!("route-safety-{name}"));
    let file = dir.join("b.kicad_pcb");
    std::fs::write(&file, crate::pcb::write_board(&crate::pcb::board::Board::default())).unwrap();
    std::fs::write(dir.join("b.kicad_pro"), "{}").unwrap();
    let mut engine = Engine::open(&file).unwrap();
    engine.apply_batch(&[call("item.add", json!({ "document": "b.kicad_pcb", "text": items }))]).unwrap();
    if !rules.is_empty() {
        std::fs::write(dir.join("b.kicad_dru"), rules).unwrap();
    }
    engine.save().unwrap();
    drop(engine);
    std::fs::write(dir.join("b.kicad_pro"), project).unwrap();
    (Engine::open(&file).unwrap(), file)
}

fn copper(engine: &Engine) -> Vec<String> {
    let pcb = engine.design().pcb();
    let mut lines: Vec<String> = pcb
        .tracks
        .iter()
        .map(|track| match track {
            BoardTrack::Track(t) => {
                let (a, b) = ((t.start.x, t.start.y), (t.end.x, t.end.y));
                format!("T {} {} {} {:?}-{:?} {:?}", pcb.nets[t.net as usize], t.layer.0, t.width, a.min(b), a.max(b), t.mid)
            }
            BoardTrack::Via(v) => format!("V {} {:?}", pcb.nets[v.net as usize], (v.pos.x, v.pos.y)),
        })
        .collect();
    lines.sort();
    lines
}

fn by_id(engine: &Engine) -> BTreeMap<String, BoardTrack> {
    engine.design().pcb().tracks.iter().map(|track| (track.uuid().to_string(), track.clone())).collect()
}

fn groups(engine: &Engine) -> Vec<(String, usize)> {
    engine.design().pcb().groups.iter().map(|group| (group.name.clone(), group.members.len())).collect()
}

fn drc(path: &Path) -> BTreeMap<String, usize> {
    let mut drc = DrcBoard::load(path).unwrap();
    drc.refill_zones();
    drc.rebuild_connectivity();
    let expr = drc.expr_board();
    let engine = drc.engine(&expr);
    let exclusions = effective_exclusions(&expr);
    let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: false, test_footprints: false };
    let mut violations = run_tests(&engine, &expr, &drc.state, options, None);
    resolve_exclusions(&mut violations, &exclusions);
    let providers = Providers::new(&violations, &drc.design, RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING | RPT_SEVERITY_EXCLUSION);
    let mut found = BTreeMap::new();
    for index in &providers.markers {
        *found.entry(format!("{:?}", violations[*index].code)).or_insert(0) += 1;
    }
    found
}

fn added(before: &BTreeMap<String, usize>, after: &BTreeMap<String, usize>) -> Vec<String> {
    after
        .iter()
        .filter(|&(code, &count)| count > before.get(code).copied().unwrap_or(0))
        .map(|(code, &count)| format!("{code} +{}", count - before.get(code).copied().unwrap_or(0)))
        .collect()
}

fn placement_added(before: &BTreeMap<String, usize>, after: &BTreeMap<String, usize>) -> Vec<String> {
    added(before, after).into_iter().filter(|line| PLACEMENT.iter().any(|code| line.starts_with(&format!("{code} ")))).collect()
}

fn across_a_zone(name: &str, end: (f64, f64)) -> Value {
    zone_run(name, end, &[], &["A"])
}

fn zone_run(name: &str, end: (f64, f64), more: &[String], nets: &[&str]) -> Value {
    let mut items = vec![
        "(gr_rect (start 100 96) (end 120 114) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\") (uuid \"eeeeeeee-0000-4000-8000-000000000401\")) ".to_string(),
        "(zone (net \"GND\") (layer \"F.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000402\") (hatch edge 0.5) (connect_pads yes (clearance 0.2)) (min_thickness 0.2) (filled_areas_thickness no) (fill yes (thermal_gap 0.3) (thermal_bridge_width 0.3)) (polygon (pts (xy 100 100) (xy 120 100) (xy 120 110) (xy 100 110)))) ".to_string(),
        pad(1, (103.0, 105.0), "GND"),
        pad(2, (117.0, 105.0), "GND"),
        pad(3, (110.0, 98.0), "A"),
        pad(4, end, "A"),
    ];
    items.extend_from_slice(more);
    let (mut engine, _) = on_disk(name, &items.concat(), "", "{}");
    engine.apply_batch(&[call("board.autoroute", json!({ "nets": nets, "vias": false }))]).unwrap().output[0].clone()
}

#[test]
fn zone_cut_boundary_cases() {
    let cases: [(&str, fn()); 2] = [("a_track_that_would_cut_a_zone_in_two_is_refused", || {
                let output = across_a_zone("zone-cut", (110.0, 112.0));
                assert_eq!(output["routed"], 0, "{output}");
                assert!(output["failed"][0]["reason"].as_str().unwrap().contains("cut a zone of GND"), "{output}");
                        }),
        ("a_track_that_leaves_a_zone_in_one_piece_is_laid", || {
                let output = across_a_zone("zone-whole", (110.0, 105.0));
                assert_eq!(output["routed"], 1, "{output}");
                        }),
    ];
    for (label, case) in cases {
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(case)) {
            panic!("case {label}: {}", payload.downcast_ref::<String>().map_or_else(|| payload.downcast_ref::<&str>().map_or("panic".to_owned(), |m| (*m).to_owned()), Clone::clone));
        }
    }
}


#[test]
fn only_the_route_that_cuts_a_zone_is_refused_not_a_later_one_that_enters_it() {
    let later = [pad(5, (101.0, 97.0), "B"), pad(6, (108.0, 108.5), "B")];
    let output = zone_run("zone-blame", (110.0, 111.0), &later, &["A", "B"]);
    assert_eq!(output["routed"], 1, "{output}");
    assert_eq!(output["failed"].as_array().unwrap().len(), 1, "{output}");
    assert_eq!(output["failed"][0]["net"], "A", "{output}");
}

fn vias_on_solder_pads(engine: &Engine, old: &BTreeMap<String, BoardTrack>) -> Vec<(i32, i32)> {
    let pcb = engine.design().pcb();
    let soldered: Vec<_> = pcb.footprints.iter().flat_map(|footprint| footprint.pads.iter()).filter(|pad| matches!(pad.attribute, PadAttrib::Smd | PadAttrib::Conn)).collect();
    pcb.tracks
        .iter()
        .filter(|track| !old.contains_key(&track.uuid().to_string()))
        .filter_map(|track| match track {
            BoardTrack::Via(via) => soldered.iter().any(|pad| pad.hit_test(via.pos, via.padstack.drill.size.x / 2, 5_000)).then_some((via.pos.x, via.pos.y)),
            BoardTrack::Track(_) => None,
        })
        .collect()
}

fn stripped(relative: &str, tag: &str, every: usize, max_nets: usize) -> (Engine, PathBuf, Vec<String>) {
    let source = crate::test_ref::reference("kicad/demos").join(relative);
    let stem = source.file_stem().unwrap().to_string_lossy().into_owned();
    let dir = crate::test_ref::scratch(&format!("route-safety-{tag}-{stem}"));
    for ext in ["kicad_pcb", "kicad_pro", "kicad_prl", "kicad_dru"] {
        let file = source.with_extension(ext);
        if file.exists() {
            std::fs::write(dir.join(file.file_name().unwrap()), std::fs::read(&file).unwrap()).unwrap();
        }
    }
    let path = dir.join(source.file_name().unwrap());
    let mut engine = Engine::open(&path).unwrap();
    let mut per_net: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for track in &engine.design().pcb().tracks {
        if track.net() > 0 {
            per_net.entry(track.net()).or_default().push(track.uuid().to_string());
        }
    }
    let mut chosen: Vec<(u64, i32)> = per_net.keys().map(|&net| ((net as u64).wrapping_mul(0x9e3779b97f4a7c15) >> 11, net)).collect();
    chosen.sort_unstable();
    chosen.truncate(max_nets);
    let nets: BTreeSet<i32> = chosen.iter().map(|&(_, net)| net).collect();
    let ids: Vec<String> = nets.iter().flat_map(|net| per_net[net].iter().enumerate().filter(|(index, _)| index % every == every / 2).map(|(_, id)| id.clone())).collect();
    engine.apply_batch(&[call("board_item.delete", json!({ "ids": ids }))]).unwrap();
    engine.save().unwrap();
    let names = nets.iter().map(|&net| engine.design().pcb().nets[net as usize].clone()).collect();
    (engine, path, names)
}

fn faults_of_a_default_run(engine: &mut Engine, names: &[String]) -> (Value, Vec<String>) {
    let nets: BTreeSet<i32> = names.iter().map(|name| engine.design().pcb().find_net_by_name(name).unwrap()).collect();
    let (before, grouped) = (by_id(engine), groups(engine));
    let output = engine.apply_batch(&[call("board.autoroute", json!({ "nets": names }))]).unwrap().output.remove(0);
    let after = by_id(engine);
    let mut faults = Vec::new();
    let changed = before.iter().filter(|(id, track)| after.get(*id) != Some(*track)).count();
    if changed > 0 {
        faults.push(format!("{changed} tracks or vias that were there changed or went"));
    }
    let new: Vec<&BoardTrack> = after.iter().filter(|(id, _)| !before.contains_key(*id)).map(|(_, track)| track).collect();
    if new.iter().any(|track| !nets.contains(&track.net())) {
        faults.push("new copper on a net that was not asked for".to_string());
    }
    if new.iter().any(|track| matches!(track, BoardTrack::Track(t) if t.locked) || matches!(track, BoardTrack::Via(v) if v.locked)) {
        faults.push("new copper is locked".to_string());
    }
    if groups(engine) != grouped {
        faults.push("a group changed".to_string());
    }
    (output, faults)
}

#[test]
fn a_default_autoroute_keeps_every_stub_the_same_item() {
    let ends = [pad(1, (10.0, 10.0), "A"), pad(2, (30.0, 10.0), "A")].concat();
    let front = "(layer \"F.Cu\")";
    let cases = [
        ("split", [segment(1, (10.0, 10.0), (12.0, 10.0), front), segment(2, (12.0, 10.0), (15.0, 10.0), front)].concat()),
        ("mask", segment(1, (10.0, 10.0), (15.0, 10.0), "(layers \"F.Cu\" \"F.Mask\") (solder_mask_margin 0.05)")),
        ("bent", [segment(1, (10.0, 10.0), (11.0, 10.0), front), segment(2, (11.0, 10.0), (14.0, 10.0), front), segment(3, (14.0, 10.0), (16.0, 12.0), front)].concat()),
        ("group", format!("{}(group \"keep\" (uuid \"eeeeeeee-0000-4000-8000-000000000999\") (members \"eeeeeeee-0000-4000-8000-000000000301\"))", segment(1, (10.0, 10.0), (15.0, 10.0), front))),
    ];
    for (name, stubs) in cases {
        let mut engine = board(&format!("route-safety-stub-{name}"), &format!("{ends}{stubs}"));
        let (output, faults) = faults_of_a_default_run(&mut engine, &["A".to_string()]);
        assert_eq!(output["routed"].as_u64(), Some(1), "{name}: {output}");
        assert!(faults.is_empty(), "{name}: {faults:?}");
    }
}

#[test]
#[ignore = "release: default autoroute must not move, lock or add violating copper"]
fn a_default_autoroute_of_partly_routed_boards_keeps_what_was_there() {
    for relative in ["pic_programmer/pic_programmer.kicad_pcb", "interf_u/interf_u.kicad_pcb", "cm5_minima/CM5_MINIMA_3.kicad_pcb"] {
        let (mut engine, _, names) = stripped(relative, "partial", 7, 12);
        let (output, faults) = faults_of_a_default_run(&mut engine, &names);
        assert!(output["routed"].as_u64().unwrap() > 0, "{relative}: {output}");
        assert!(faults.is_empty(), "{relative}: {faults:?}");
    }
}

const FAT_RULE: &str = "(version 1)\n(rule \"fat\" (condition \"A.Type == 'Track' && A.Width > 0.5mm\") (constraint clearance (min 3mm)))\n";

const FAT_CLASS: &str = r#"{"meta":{"filename":"b.kicad_pro","version":3},"net_settings":{"classes":[
{"name":"Default","clearance":0.2,"track_width":0.2,"via_diameter":0.6,"via_drill":0.3,"priority":2147483647},
{"name":"Fat","clearance":0.2,"track_width":1.0,"via_diameter":0.8,"via_drill":0.4,"priority":0}],
"meta":{"version":4},"netclass_patterns":[{"netclass":"Fat","pattern":"A"}]}}"#;

fn fat(name: &str) -> (Engine, PathBuf) {
    let items = [pad(1, (10.0, 10.0), "A"), pad(2, (30.0, 10.0), "A"), pad(3, (20.0, 3.0), "B"), pad(4, (20.0, 24.0), "B")].concat();
    on_disk(name, &items, FAT_RULE, FAT_CLASS)
}

fn by_hand(engine: &mut Engine, from: (i64, i64), to: (i64, i64), net: &str) {
    let at = |p: (i64, i64)| json!([p.0 * 1_000_000, p.1 * 1_000_000]);
    let _ = engine.route_step("route.start", &json!({ "at": at(from), "net": net }));
    let _ = engine.route_step("route.move", &json!({ "at": at(to) }));
    let _ = engine.route_step("route.fix", &json!({ "at": at(to) }));
}

#[test]
fn a_rule_that_reads_a_committed_track_holds_for_the_next_route() {
    let (mut fresh, _) = fat("fat-hand-fresh");
    by_hand(&mut fresh, (10, 10), (30, 10), "A");
    fresh.retire_route_tool();
    by_hand(&mut fresh, (20, 3), (20, 24), "B");
    let (mut kept, _) = fat("fat-hand-kept");
    by_hand(&mut kept, (10, 10), (30, 10), "A");
    by_hand(&mut kept, (20, 3), (20, 24), "B");
    assert_eq!(copper(&kept), copper(&fresh), "interactive");

    let at = |x: i64, y: i64| json!([x * 1_000_000, y * 1_000_000]);
    let first = call("board.route", json!({ "from": at(10, 10), "to": at(30, 10), "net": "A" }));
    let second = call("board.route", json!({ "from": at(20, 3), "to": at(20, 24), "net": "B" }));
    let (mut fresh, _) = fat("fat-command-fresh");
    fresh.apply_batch(&[first.clone()]).unwrap();
    fresh.retire_route_tool();
    let fresh_second = fresh.apply_batch(&[second.clone()]).is_ok();
    let (mut kept, _) = fat("fat-command-kept");
    kept.apply_batch(&[first]).unwrap();
    let kept_second = kept.apply_batch(&[second]).is_ok();
    assert_eq!((kept_second, copper(&kept)), (fresh_second, copper(&fresh)), "board.route");

    let (mut engine, path) = fat("fat-auto");
    let before = drc(&path);
    engine.apply_batch(&[call("board.autoroute", json!({}))]).unwrap();
    engine.save().unwrap();
    assert_eq!(placement_added(&before, &drc(&path)), Vec::<String>::new(), "board.autoroute");
}

#[test]
fn a_layer_that_a_rule_closes_to_tracks_gets_none() {
    let through = |index: u32, at: (f64, f64)| pad(index, at, "A").replace("smd rect (at 0 0) (size 1 1) (layers \"F.Cu\")", "thru_hole circle (at 0 0) (size 1.6 1.6) (drill 0.8) (layers \"*.Cu\")");
    let (mut engine, path) = on_disk(
        "disallow",
        &format!("{}{}", through(1, (10.0, 10.0)), through(2, (30.0, 10.0))),
        "(version 1)\n(rule \"no front tracks\" (layer \"F.Cu\") (constraint disallow track))\n",
        "{}",
    );
    let before = drc(&path);
    let output = engine.apply_batch(&[call("board.autoroute", json!({}))]).unwrap().output.remove(0);
    engine.save().unwrap();
    assert_eq!(output["routed"].as_u64(), Some(1), "the other layer is free: {output}");
    assert!(engine.design().pcb().tracks.iter().all(|track| matches!(track, BoardTrack::Track(t) if t.layer != crate::pcb::layer::F_CU)), "{:?}", copper(&engine));
    assert_eq!(placement_added(&before, &drc(&path)), Vec::<String>::new());
}

#[test]
#[ignore = "release: default autoroute must not move, lock or add violating copper"]
fn the_autorouter_drills_no_hole_too_close_to_another() {
    for (relative, every, max_nets) in [("interf_u/interf_u.kicad_pcb", 7, 12), ("stickhub/StickHub.kicad_pcb", 1, 40)] {
        let (mut engine, path, names) = stripped(relative, "holes", every, max_nets);
        let before = drc(&path);
        let old = by_id(&engine);
        engine.apply_batch(&[call("board.autoroute", json!({ "nets": names }))]).unwrap();
        engine.save().unwrap();
        assert_eq!(placement_added(&before, &drc(&path)), Vec::<String>::new(), "{relative}");
        assert_eq!(vias_on_solder_pads(&engine, &old), Vec::<(i32, i32)>::new(), "{relative}");
    }
}

#[test]
#[ignore = "release: strips and autoroutes a corpus board twice for determinism; costly"]
fn the_same_autoroute_after_an_undo_gives_the_same_copper() {
    let (mut engine, _, names) = stripped("kit-dev-coldfire-xilinx_5213/kit-dev-coldfire-xilinx_5213.kicad_pcb", "undo", 7, 12);
    let route = call("board.autoroute", json!({ "nets": names }));
    engine.apply_batch(&[route.clone()]).unwrap();
    let first = copper(&engine);
    engine.undo().unwrap();
    engine.apply_batch(&[route]).unwrap();
    assert_eq!(copper(&engine), first);
}

#[test]
fn only_pads_footprints_tracks_and_vias_of_a_selection_are_routable() {
    let line = "(gr_line (start 5 5) (end 8 5) (stroke (width 0.1) (type default)) (layer \"F.SilkS\") (uuid \"eeeeeeee-0000-4000-8000-000000000777\"))";
    let engine = board("route-safety-selection", &format!("{}{}{line}", pad(1, (10.0, 10.0), "A"), pad(2, (30.0, 10.0), "A")));
    let ids: Vec<crate::kiid::Kiid> = ["eeeeeeee-0000-4000-8000-000000000101", "eeeeeeee-0000-4000-8000-000000000777"].iter().map(|id| crate::kiid::Kiid::parse(id).unwrap()).collect();
    assert_eq!(engine.routable_items(&ids), ids[..1]);
}

#[test]
#[ignore = "the whole matrix: cargo test --profile perf -p kelvin-engine --lib -- --ignored the_safety_matrix --nocapture"]
fn the_safety_matrix_of_the_default_autoroute() {
    let mut broken = Vec::new();
    for relative in BOARDS {
        for (every, max_nets) in [(7, 12), (1, 12), (3, 40)] {
            let (mut engine, path, names) = stripped(relative, "matrix", every, max_nets);
            let before = drc(&path);
            let started = std::time::Instant::now();
            let (output, mut faults) = faults_of_a_default_run(&mut engine, &names);
            let seconds = started.elapsed().as_secs_f64();
            let first = copper(&engine);
            engine.save().unwrap();
            let after = drc(&path);
            faults.extend(placement_added(&before, &after));
            engine.undo().unwrap();
            engine.apply_batch(&[call("board.autoroute", json!({ "nets": names }))]).unwrap();
            if copper(&engine) != first {
                faults.push("other copper after an undo".to_string());
            }
            println!(
                "{relative} every {every} of {max_nets} nets: routed {} of {} in {seconds:.2} s, all DRC codes added {:?}, faults {faults:?}",
                output["routed"], output["connections"], added(&before, &after)
            );
            if !faults.is_empty() {
                broken.push(format!("{relative} {every}/{max_nets}: {faults:?}"));
            }
        }
    }
    assert!(broken.is_empty(), "{broken:#?}");
}
