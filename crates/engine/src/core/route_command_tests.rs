use serde_json::{Value, json};

use crate::geom::V2;
use crate::pcb::layer::B_CU;
use crate::pcb::track::BoardTrack;

use super::pcb_tests::{board, call};
use super::*;


use super::route_tests::{footprint, SMD_FRONT, SMD_BACK, mm, step, tracks, pair_pad, pair_board, pair_segments};

#[test]
fn a_differential_pair_is_routed_in_one_call_through_its_waypoints() {
    let mut engine = pair_board("route-pair-call");
    let p = engine.design().pcb().find_net_by_name("CLK_P").unwrap();
    let n = engine.design().pcb().find_net_by_name("CLK_N").unwrap();
    engine.apply_batch(&[call("board.route_diff_pair", json!({ "from": "P1:1", "to": "P3:1", "waypoints": [mm(20.0, 10.4), mm(30.0, 10.4)] }))]).unwrap();
    let (on_p, on_n) = (pair_segments(&engine, p), pair_segments(&engine, n));
    let reaches = |segments: &[(V2, V2, i32)], at: (f64, f64)| segments.iter().any(|(a, b, _)| [*a, *b].contains(&V2::new((at.0 * 1e6) as i32, (at.1 * 1e6) as i32)));
    assert!(reaches(&on_p, (10.0, 10.0)) && reaches(&on_p, (40.0, 10.0)), "P {on_p:?}");
    assert!(reaches(&on_n, (10.0, 10.8)) && reaches(&on_n, (40.0, 10.8)), "N {on_n:?}");
    engine.undo().unwrap();
    assert_eq!(tracks(&engine), (0, 0), "the pair is one undo entry");
}

#[test]
fn a_differential_pair_that_ends_off_its_nets_is_refused_and_changes_nothing() {
    let mut engine = pair_board("route-pair-refused");
    let revision = engine.revision();
    let refused = engine.apply_batch(&[call("board.route_diff_pair", json!({ "from": "P1:1", "to": mm(30.0, 25.0) }))]);
    let message = format!("{:?}", refused.expect_err("an end on no item of the pair"));
    assert!(message.contains("ends on no pad, via or track of its two nets"), "{message}");
    let bent = engine.apply_batch(&[call("board.route_diff_pair", json!({ "from": "P1:1", "to": "P3:1", "waypoints": [mm(18.0, 13.0), mm(26.0, 13.0)] }))]);
    let message = format!("{:?}", bent.expect_err("KiCad's placer offers no turn to a pair fixed heading down-right"));
    assert!(message.contains("from [18, 13] mm to [26, 13] mm") && message.contains("heading diagonally down-right or up-left"), "{message}");
    assert_eq!((engine.revision(), tracks(&engine)), (revision, (0, 0)));
    assert_eq!((engine.revision(), tracks(&engine)), (revision, (0, 0)));
    let alone = engine.apply_batch(&[call("board.route_diff_pair", json!({ "from": "P9:1", "to": "P3:1" }))]);
    assert!(format!("{:?}", alone.unwrap_err()).contains("no footprint P9"));
}

fn stickhub_without_its_usb_pair(tag: &str) -> (Engine, [i32; 2], std::path::PathBuf) {
    let from = crate::test_ref::reference("kicad/demos/stickhub");
    let dir = std::env::temp_dir().join(format!("kelvin-route-pair-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(&from).unwrap().flatten() {
        if entry.path().is_file() {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
    }
    let mut engine = Engine::open(&dir.join("StickHub.kicad_pro")).unwrap();
    let board = engine.design().pcb();
    let pair = [board.find_net_by_name("/D+").unwrap(), board.find_net_by_name("/D-").unwrap()];
    let ids: Vec<String> = board.tracks.iter().filter(|track| pair.contains(&track.net())).map(|track| track.uuid().to_string()).collect();
    engine.apply_batch(&[call("board_item.delete", json!({ "ids": ids }))]).unwrap();
    (engine, pair, dir)
}

#[test]
fn stickhubs_usb_pair_is_routed_again_from_the_usb_plug_to_the_esd_diodes_with_a_via_pair() {
    let (mut engine, pair, dir) = stickhub_without_its_usb_pair("route");
    let via = mm(146.8, 108.9);
    let args = json!({ "from": "J1:3", "to": "D23:2", "waypoints": [mm(147.6, 110.0), via], "vias": [via] });
    engine.apply_batch(&[call("board.route_diff_pair", args)]).unwrap();
    let board = engine.design().pcb();
    let on = |net: i32, via: bool| board.tracks.iter().filter(|track| track.net() == net && matches!(track, BoardTrack::Via(_)) == via).count();
    assert!(on(pair[0], false) > 0 && on(pair[1], false) > 0, "both nets get tracks");
    assert_eq!((on(pair[0], true), on(pair[1], true)), (1, 1), "one via per net at the waypoint");
    let ends = |net: i32| board.tracks.iter().filter_map(|track| if let BoardTrack::Track(t) = track { Some(t) } else { None }).filter(|t| t.net == net).flat_map(|t| [t.start, t.end]).collect::<Vec<_>>();
    let pad = |reference: &str, number: &str| board.footprints.iter().find(|f| f.reference() == reference).unwrap().pads.iter().find(|p| p.number == number).unwrap().pos;
    assert!(ends(pair[0]).contains(&pad("J1", "3")) && ends(pair[0]).contains(&pad("D23", "2")), "/D+ runs from J1 to D23");
    assert!(ends(pair[1]).contains(&pad("J1", "2")) && ends(pair[1]).contains(&pad("D22", "2")), "/D- runs from J1 to D22");
    engine.undo().unwrap();
    assert_eq!(engine.design().pcb().tracks.iter().filter(|track| pair.contains(&track.net())).count(), 0, "one undo step");
    let revision = engine.revision();
    let via = mm(146.7, 108.6);
    let into_the_hub = engine.apply_batch(&[call("board.route_diff_pair", json!({ "from": "D23:2", "to": "U1:30", "layer": "B.Cu", "waypoints": [via, mm(145.0, 105.0)], "vias": [via] }))]);
    let message = format!("{:?}", into_the_hub.expect_err("the via pair does not fit beside the diodes"));
    assert!(message.contains("does not fit from [146.25, 107.65] mm to [146.7, 108.6] mm"), "a waypoint the head cannot reach stops the route: {message}");
    assert_eq!(engine.revision(), revision);
    let _ = std::fs::remove_dir_all(&dir);
}


fn crossing_board(name: &str) -> Engine {
    let pads = [
        footprint(1, (10.0, 10.0), &pair_pad(1, "NA")),
        footprint(2, (40.0, 30.0), &pair_pad(2, "NA")),
        footprint(3, (10.0, 30.0), &pair_pad(3, "NB")),
        footprint(4, (40.0, 10.0), &pair_pad(4, "NB")),
        footprint(5, (25.0, 5.0), &pair_pad(5, "NC")),
        footprint(6, (25.0, 35.0), &pair_pad(6, "NC")),
    ];
    board(name, &pads.join(" "))
}

fn track_snapshot(engine: &Engine) -> Vec<(i32, [i32; 4], i32, i32)> {
    let mut found: Vec<_> = engine
        .design()
        .pcb()
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Track(t) => Some((t.net, [t.start.x, t.start.y, t.end.x, t.end.y], t.width, t.layer.0)),
            BoardTrack::Via(_) => None,
        })
        .collect();
    found.sort();
    found
}

const CROSSING_STARTS: [&str; 3] = ["dddddddd-0000-4000-8000-000000000301", "dddddddd-0000-4000-8000-000000000303", "dddddddd-0000-4000-8000-000000000305"];

fn autoroute_each(engine: &mut Engine, fresh: bool, mode: &str) -> u64 {
    crate::router::pns_counters::reset();
    for pad in CROSSING_STARTS {
        engine.apply_batch(&[call("board.autoroute_selected", json!({ "items": [pad], "mode": mode }))]).unwrap();
        if fresh {
            engine.retire_route_tool();
        }
    }
    crate::router::pns_counters::get(crate::router::pns_counters::Counter::WorldBuilds)
}

#[test]
fn autoroute_commands_share_one_routing_world_and_route_as_a_fresh_world_does() {
    for mode in ["walkaround", "shove"] {
        let mut shared = crossing_board("route-shared");
        let mut fresh = crossing_board("route-fresh");
        let builds_shared = autoroute_each(&mut shared, false, mode);
        let builds_fresh = autoroute_each(&mut fresh, true, mode);
        assert_eq!((builds_shared, builds_fresh), (1, 3), "{mode}");
        assert!(!track_snapshot(&shared).is_empty());
        assert_eq!(track_snapshot(&shared), track_snapshot(&fresh), "{mode}");
    }
}

#[test]
fn board_route_commands_share_one_routing_world_and_route_as_a_fresh_world_does() {
    let run = |fresh: bool| {
        let mut engine = crossing_board("route-board-route");
        crate::router::pns_counters::reset();
        for (from, to, net) in [((10.0, 10.0), (40.0, 30.0), "NA"), ((10.0, 30.0), (40.0, 10.0), "NB"), ((25.0, 5.0), (25.0, 35.0), "NC")] {
            let _ = engine.apply_batch(&[call("board.route", json!({ "from": mm(from.0, from.1), "to": mm(to.0, to.1), "net": net }))]);
            if fresh {
                engine.retire_route_tool();
            }
        }
        (crate::router::pns_counters::get(crate::router::pns_counters::Counter::WorldBuilds), track_snapshot(&engine))
    };
    let (builds_shared, shared) = run(false);
    let (builds_fresh, fresh) = run(true);
    assert_eq!((builds_shared, builds_fresh), (1, 3));
    assert!(!shared.is_empty());
    assert_eq!(shared, fresh);
}

#[test]
fn an_edit_or_an_undo_retires_the_shared_routing_world() {
    let mut engine = crossing_board("route-retire");
    let builds = |engine: &mut Engine, pad: &str| {
        crate::router::pns_counters::reset();
        engine.apply_batch(&[call("board.autoroute_selected", json!({ "items": [pad] }))]).unwrap();
        crate::router::pns_counters::get(crate::router::pns_counters::Counter::WorldBuilds)
    };
    assert_eq!(builds(&mut engine, CROSSING_STARTS[0]), 1);
    assert_eq!(builds(&mut engine, CROSSING_STARTS[1]), 0);
    engine.undo().unwrap();
    assert_eq!(builds(&mut engine, CROSSING_STARTS[1]), 1, "an undo changes the board under the world");
    let ids: Vec<String> = engine.design().pcb().tracks.iter().map(|track| track.uuid().to_string()).collect();
    engine.apply_batch(&[call("item.delete", json!({ "ids": ids }))]).unwrap();
    assert_eq!(builds(&mut engine, CROSSING_STARTS[2]), 1, "an edit changes the board under the world");
}

#[test]
fn interactive_routes_share_one_routing_world_after_a_commit_and_route_as_a_fresh_world_does() {
    let run = |fresh: bool| {
        let mut engine = crossing_board("route-interactive");
        crate::router::pns_counters::reset();
        for (from, to, net) in [((10.0, 10.0), (40.0, 30.0), "NA"), ((10.0, 30.0), (40.0, 10.0), "NB"), ((25.0, 5.0), (25.0, 35.0), "NC")] {
            step(&mut engine, "route.start", json!({ "at": mm(from.0, from.1), "net": net }));
            step(&mut engine, "route.move", json!({ "at": mm(to.0, to.1) }));
            step(&mut engine, "route.fix", json!({ "at": mm(to.0, to.1) }));
            if fresh {
                engine.retire_route_tool();
            }
        }
        (crate::router::pns_counters::get(crate::router::pns_counters::Counter::WorldBuilds), track_snapshot(&engine))
    };
    let (builds_shared, shared) = run(false);
    let (builds_fresh, fresh) = run(true);
    assert_eq!((builds_shared, builds_fresh), (1, 3));
    assert!(!shared.is_empty());
    assert_eq!(shared, fresh);
}

#[test]
fn the_autorouter_completes_connections_in_one_undo_step_and_the_same_way_every_time() {
    let run = || {
        let mut engine = crossing_board("route-autorouter");
        let applied = engine.apply_batch(&[call("board.autoroute", json!({}))]).unwrap();
        let output = applied.output[0].clone();
        (engine, output)
    };
    let (mut engine, output) = run();
    assert_eq!(output["connections"], 3, "{output}");
    assert_eq!(output["routed"], 3, "{output}");
    assert!(output["failed"].as_array().unwrap().is_empty(), "{output}");
    let (segments, _) = tracks(&engine);
    assert!(segments >= 3);
    let again = run().0;
    assert_eq!(track_snapshot(&engine), track_snapshot(&again));
    engine.undo().unwrap();
    assert_eq!(tracks(&engine), (0, 0));
}

#[test]
fn an_autoroute_beside_the_engine_ends_like_the_command_and_is_one_undo_step() {
    let mut by_command = crossing_board("route-autorouter-command");
    let applied = by_command.apply_batch(&[call("board.autoroute", json!({}))]).unwrap();

    let mut engine = crossing_board("route-autorouter-beside");
    let job = crate::core::job::Job::default();
    let done = engine.autoroute_input(&json!({})).unwrap().run(&job).unwrap();
    assert_eq!(job.progress(), (3, 3));
    assert_eq!(tracks(&engine), (0, 0), "the run does not touch the engine");
    assert!(engine.hand_over_autorouted(done));
    let merged = engine.apply_batch(&[call("board.merge_autorouted", json!({}))]).unwrap();
    assert_eq!(merged.output[0], applied.output[0]);
    assert_eq!(track_snapshot(&engine), track_snapshot(&by_command));
    engine.undo().unwrap();
    assert_eq!(tracks(&engine), (0, 0));
}

#[test]
fn a_cancelled_autoroute_tries_no_connection_and_a_result_for_an_edited_board_is_not_kept() {
    let mut engine = crossing_board("route-autorouter-cancel");
    let job = crate::core::job::Job::default();
    job.cancel();
    let done = engine.autoroute_input(&json!({})).unwrap().run(&job).unwrap();
    assert!(engine.hand_over_autorouted(done));
    let applied = engine.apply_batch(&[call("board.merge_autorouted", json!({}))]).unwrap();
    let output = &applied.output[0];
    assert_eq!((output["cancelled"].clone(), output["routed"].clone(), output["connections"].clone()), (json!(true), json!(0), json!(3)), "{output}");
    assert_eq!(tracks(&engine), (0, 0));

    let done = engine.autoroute_input(&json!({})).unwrap().run(&crate::core::job::Job::default()).unwrap();
    engine.apply_batch(&[call("board.autoroute", json!({ "nets": ["NC"] }))]).unwrap();
    assert!(!engine.hand_over_autorouted(done), "the board changed since the run began");
    assert!(engine.apply_batch(&[call("board.merge_autorouted", json!({}))]).is_err(), "and there is nothing to merge");
}

#[test]
fn the_autorouter_keeps_to_the_nets_it_is_given_and_refuses_an_unknown_net() {
    let mut engine = crossing_board("route-autorouter-nets");
    let applied = engine.apply_batch(&[call("board.autoroute", json!({ "nets": ["NC"] }))]).unwrap();
    assert_eq!(applied.output[0]["connections"], 1);
    assert!(track_snapshot(&engine).iter().all(|(net, ..)| engine.design().pcb().nets[*net as usize] == "NC"));
    assert!(engine.apply_batch(&[call("board.autoroute", json!({ "nets": ["NOPE"] }))]).is_err());
}

#[test]
fn the_autorouter_changes_layers_with_a_via_when_the_ends_share_no_layer() {
    let mut engine = board("route-autorouter-via", &format!("{} {}", footprint(1, (10.0, 10.0), SMD_FRONT), footprint(2, (30.0, 20.0), SMD_BACK)));
    let applied = engine.apply_batch(&[call("board.autoroute", json!({}))]).unwrap();
    assert_eq!(applied.output[0]["routed"], 1, "{}", applied.output[0]);
    assert!(applied.output[0]["vias"].as_u64().unwrap() >= 1);
    assert!(tracks(&engine).1 >= 1);
    let in_a_pad = |at: V2| [(10_000_000, 10_000_000), (30_000_000, 20_000_000)].iter().any(|&(x, y): &(i32, i32)| (at.x - x).abs() < 500_000 && (at.y - y).abs() < 500_000);
    assert!(engine.design().pcb().tracks.iter().all(|track| !matches!(track, BoardTrack::Via(via) if in_a_pad(via.pos))), "no via in a surface pad");
}

#[test]
fn the_autorouter_places_the_via_along_the_route_when_no_via_fits_at_its_far_end() {
    let no_vias = "(zone (net 0) (net_name \"\") (layers \"F.Cu\" \"B.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000002\") (name \"V\") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (keepout (tracks allowed) (vias not_allowed) (pads allowed) (copperpour allowed) (footprints allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts (xy 25 15) (xy 35 15) (xy 35 25) (xy 25 25))))";
    let mut engine = board("route-autorouter-site", &format!("{} {} {no_vias}", footprint(1, (10.0, 10.0), SMD_FRONT), footprint(2, (30.0, 20.0), SMD_BACK)));
    let applied = engine.apply_batch(&[call("board.autoroute", json!({}))]).unwrap();
    assert_eq!(applied.output[0]["routed"], 1, "{}", applied.output[0]);
    assert!(engine.design().pcb().tracks.iter().any(|track| matches!(track, BoardTrack::Via(via) if via.pos.x < 25_000_000)));
}

#[test]
fn the_autorouter_goes_under_a_wall_on_the_other_layer_and_comes_back() {
    let wall = "(zone (net 0) (net_name \"\") (layers \"F.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000003\") (name \"W\") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (keepout (tracks not_allowed) (vias not_allowed) (pads allowed) (copperpour allowed) (footprints allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts (xy 19 -300) (xy 21 -300) (xy 21 300) (xy 19 300))))";
    let far = SMD_FRONT.replace("000000000201", "000000000204");
    let mut engine = board("route-autorouter-wall", &format!("{} {} {wall}", footprint(1, (10.0, 10.0), SMD_FRONT), footprint(2, (30.0, 10.0), &far)));
    let applied = engine.apply_batch(&[call("board.autoroute", json!({}))]).unwrap();
    assert_eq!(applied.output[0]["routed"], 1, "{}", applied.output[0]);
    assert_eq!(applied.output[0]["vias"], 2, "{}", applied.output[0]);
}

#[test]
fn the_autorouter_takes_an_inner_layer_when_both_outer_layers_are_walled_off() {
    let wall = "(zone (net 0) (net_name \"\") (layers \"F.Cu\" \"B.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000004\") (name \"W\") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (keepout (tracks not_allowed) (vias not_allowed) (pads allowed) (copperpour allowed) (footprints allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts (xy 19 -300) (xy 21 -300) (xy 21 300) (xy 19 300))))";
    let mut empty = crate::pcb::board::Board::default();
    empty.set_copper_layer_count(4);
    let dir = std::env::temp_dir().join(format!("kelvin-route-inner-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("b.kicad_pcb");
    std::fs::write(&file, crate::pcb::write_board(&empty)).unwrap();
    let mut engine = Engine::open(&file).unwrap();
    let far = SMD_FRONT.replace("000000000201", "000000000204");
    let text = format!("{} {} {wall}", footprint(1, (10.0, 10.0), SMD_FRONT), footprint(2, (30.0, 10.0), &far));
    engine.apply_batch(&[call("item.add", json!({ "document": "b.kicad_pcb", "text": text }))]).unwrap();
    let applied = engine.apply_batch(&[call("board.autoroute", json!({}))]).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(applied.output[0]["routed"], 1, "{}", applied.output[0]);
    assert!(engine.design().pcb().tracks.iter().any(|track| matches!(track, BoardTrack::Track(track) if track.layer != crate::pcb::layer::F_CU && track.layer != B_CU)));
}

#[test]
fn the_autorouter_routes_a_differential_pair_as_a_pair_when_asked_and_keeps_it_matched() {
    let mut engine = pair_board("route-pair-auto");
    let p = engine.design().pcb().find_net_by_name("CLK_P").unwrap();
    let n = engine.design().pcb().find_net_by_name("CLK_N").unwrap();
    let applied = engine.apply_batch(&[call("board.autoroute", json!({ "nets": ["CLK_P", "CLK_N"], "pairs": true }))]).unwrap();
    let output = applied.output[0].clone();
    assert!(output["failed"].as_array().unwrap().is_empty(), "{output}");
    let length = |segments: Vec<(V2, V2, i32)>| -> f64 { segments.iter().map(|(a, b, _)| f64::from(b.x - a.x).hypot(f64::from(b.y - a.y))).sum() };
    let (on_p, on_n) = (length(pair_segments(&engine, p)), length(pair_segments(&engine, n)));
    assert!(on_p > 0.0 && (on_p - on_n).abs() < 250_000.0, "{on_p} {on_n} {output}");
}

#[test]
fn a_cancelled_autoroute_tries_no_pair() {
    let mut engine = pair_board("route-pair-cancel");
    let job = crate::core::job::Job::default();
    job.cancel();
    let done = engine.autoroute_input(&json!({ "nets": ["CLK_P", "CLK_N"], "pairs": true })).unwrap().run(&job).unwrap();
    assert!(engine.hand_over_autorouted(done));
    let output = engine.apply_batch(&[call("board.merge_autorouted", json!({}))]).unwrap().output[0].clone();
    assert_eq!(output["routed"], 0, "{output}");
    assert_eq!(tracks(&engine), (0, 0));
}

#[test]
fn the_routing_world_equals_a_fresh_world_after_routes_rollbacks_edits_undo_and_redo() {
    let mut engine = crossing_board("route-world-digest");
    let agree = |engine: &mut Engine, what: &str| {
        if let Some((session, fresh)) = engine.route_world_digests() {
            assert_eq!(session, fresh, "{what}");
        }
    };
    engine.apply_batch(&[call("board.autoroute", json!({ "nets": ["NA"], "shove": true }))]).unwrap();
    assert!(engine.route_world_digests().is_some(), "the world outlives the autoroute");
    agree(&mut engine, "after the first autoroute");
    engine.apply_batch(&[call("board.autoroute", json!({ "nets": ["NB", "NC"], "shove": true }))]).unwrap();
    agree(&mut engine, "after the second autoroute");
    let blank = pair_board("route-world-digest-rollback");
    let mut tool = blank.router_inputs().build(blank.design().pcb()).unwrap();
    let fresh = tool.world_digest();
    tool.set_diff_pair(true);
    tool.start(V2::new(10_000_000, 10_000_000), crate::router::pns_item::NetHandle::NULL).unwrap();
    tool.move_to(V2::new(20_000_000, 10_400_000));
    assert!(tool.pair_head_fixable());
    tool.fix(V2::new(20_000_000, 10_400_000));
    tool.abort();
    assert!(!tool.idle(), "the fix left a commit");
    assert_ne!(tool.world_digest(), fresh, "and a segment in the world");
    assert!(tool.discard_commits());
    assert_eq!(tool.world_digest(), fresh, "rolling back a fixed segment in place restores the world");
    engine.undo().unwrap();
    agree(&mut engine, "after the undo");
    engine.redo().unwrap();
    agree(&mut engine, "after the redo");
    let ids: Vec<String> = engine.design().pcb().footprints.iter().take(1).map(|f| f.uuid.to_string()).collect();
    engine.apply_batch(&[call("item.move", json!({ "ids": ids, "dx": 1_000_000, "dy": 0 }))]).unwrap();
    agree(&mut engine, "after a footprint moved");
    engine.apply_batch(&[call("board.autoroute", json!({}))]).unwrap();
    agree(&mut engine, "after an autoroute that follows the move");
}

#[test]
fn a_route_takes_pad_names_and_a_refusal_names_the_blocking_item_in_mm_with_a_next_step() {
    let smd = |index: u32, net: &str, at: (f64, f64)| footprint(index, at, &pair_pad(index, net));
    let tht = |index: u32, at: (f64, f64)| footprint(index, at, &format!("(pad \"1\" thru_hole circle (at 0 0) (size 1.6 1.6) (drill 0.8) (layers \"*.Cu\") (net \"N1\") (uuid \"dddddddd-0000-4000-8000-00000000040{index}\"))"));
    let mut engine = board("route-names", &format!("{} {}", smd(1, "N1", (10.0, 10.0)), smd(2, "N1", (30.0, 20.0))));
    engine.apply_batch(&[call("board.route", json!({ "from": "P1:1", "to": "P2:1" }))]).unwrap();
    assert!(tracks(&engine).0 > 0);

    let mut covered = board("route-covered", &format!("{} {} {}", smd(1, "N1", (10.0, 10.0)), smd(2, "N1", (30.0, 20.0)), smd(3, "N2", (10.3, 10.0))));
    let message = covered.apply_batch(&[call("board.route", json!({ "from": "P1:1", "to": "P2:1" }))]).unwrap_err().error.to_string();
    assert!(message.contains("violates DRC") && message.contains("pad P3.1 (net N2) at [10.3, 10] mm") && message.contains("stops at [10, 10] mm") && message.contains("next: "), "{message}");

    let wall = "(segment (start 20 -20) (end 20 50) (width 0.5) (layer \"F.Cu\") (net \"N2\") (uuid \"dddddddd-0000-4000-8000-000000000501\"))";
    let mut walled = board("route-walled", &format!("{} {} {wall}", tht(1, (10.0, 10.0)), tht(2, (30.0, 10.0))));
    let message = walled.apply_batch(&[call("board.route", json!({ "from": "P1:1", "to": "P2:1" }))]).unwrap_err().error.to_string();
    assert!(message.contains("track of net N2 on F.Cu") && message.contains("next: pass layer:\"B.Cu\", tried and it routes"), "{message}");
    walled.apply_batch(&[call("board.route", json!({ "from": "P1:1", "to": "P2:1", "layer": "B.Cu" }))]).unwrap();
}

fn assert_routed_pair(output: &Value, connections: u64) {
    assert_eq!((output["routed"].as_u64(), output["connections"].as_u64()), (Some(connections), Some(connections)), "{output}");
    let pair = &output["pairs"][0];
    assert!(pair["skew_nm"].as_i64().unwrap() <= pair["skew_limit_nm"].as_i64().unwrap(), "{output}");
    assert!(pair["coupled_share"].as_f64().unwrap() >= 0.5, "{output}");
}

#[test]
fn one_autoroute_call_routes_stickhubs_usb_pair_with_staggered_vias_and_matched_lengths() {
    let (mut engine, pair, dir) = stickhub_without_its_usb_pair("auto");
    let fills = |engine: &Engine| engine.design().pcb().zones.iter().map(|zone| format!("{:?}", zone.fills)).collect::<Vec<_>>();
    let before = fills(&engine);
    let applied = engine.apply_batch(&[call("board.autoroute", json!({ "nets": ["/D+", "/D-"], "pairs": true }))]).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let output = &applied.output[0];
    assert_routed_pair(output, 4);
    assert!(output["pairs"][0]["vias"].as_array().unwrap().iter().all(|vias| vias.as_u64().unwrap() >= 2), "{output}");
    assert!(pair.iter().all(|&net| !pair_segments(&engine, net).is_empty()));
    assert!(fills(&engine) != before, "the zones are filled again around the new copper");
    let plug = (143_900_000..=156_100_000, 108_500_000);
    for track in engine.design().pcb().tracks.iter().filter(|track| pair.contains(&track.net())) {
        if let BoardTrack::Via(via) = track {
            assert!(!plug.0.contains(&via.pos.x) || via.pos.y + 250_000 <= plug.1, "a via among the contacts of J1 at {:?}", via.pos);
        }
    }
}

#[test]
fn a_pair_that_splits_around_back_side_pads_is_routed_coupled_and_tuned() {
    let pad = |index: u32, net: &str, layer: &str| pair_pad(index, net).replace("F.Cu", layer);
    let pads = [
        footprint(1, (10.0, 10.0), &pad(1, "CLK_P", "F.Cu")),
        footprint(2, (10.0, 10.8), &pad(2, "CLK_N", "F.Cu")),
        footprint(3, (25.0, 9.0), &pad(3, "CLK_P", "B.Cu")),
        footprint(4, (25.0, 12.0), &pad(4, "CLK_N", "B.Cu")),
        footprint(5, (40.0, 10.0), &pad(5, "CLK_P", "F.Cu")),
        footprint(6, (42.0, 10.8), &pad(6, "CLK_N", "F.Cu")),
    ];
    let mut engine = board("route-pair-split", &pads.join(" "));
    let applied = engine.apply_batch(&[call("board.autoroute", json!({ "nets": ["CLK_P", "CLK_N"], "pairs": true }))]).unwrap();
    let output = &applied.output[0];
    assert_routed_pair(output, 4);
}

#[test]
fn the_autorouter_places_no_via_among_the_contacts_of_an_edge_connector() {
    let courtyard = "(fp_rect (start -4 -3) (end 7 3) (stroke (width 0.05) (type default)) (fill no) (layer \"F.CrtYd\") (uuid \"dddddddd-0000-4000-8000-000000000401\"))";
    let finger = "(pad \"1\" connect rect (at 3 0) (size 6 1) (layers \"F.Cu\") (net \"N1\") (uuid \"dddddddd-0000-4000-8000-000000000402\"))";
    let mut engine = board("route-edge-contacts", &format!("{} {}", footprint(1, (30.0, 10.0), &format!("{courtyard} {finger}")), footprint(2, (28.0, 10.0), SMD_BACK)));
    let applied = engine.apply_batch(&[call("board.autoroute", json!({}))]).unwrap();
    assert_eq!(applied.output[0]["routed"], 1, "{}", applied.output[0]);
    let vias: Vec<V2> = engine.design().pcb().tracks.iter().filter_map(|track| if let BoardTrack::Via(via) = track { Some(via.pos) } else { None }).collect();
    assert!(!vias.is_empty());
    let outside = |at: V2| at.x < 25_800_000 || at.x > 37_200_000 || at.y < 6_800_000 || at.y > 13_200_000;
    assert!(vias.iter().all(|&at| outside(at)), "{vias:?}");
}
