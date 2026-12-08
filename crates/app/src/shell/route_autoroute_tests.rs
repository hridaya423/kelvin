use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::pcb::track::BoardTrack;
use serde_json::json;

use super::tools::{self, Active};
use super::{State, View, open};

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

#[test]
fn a_connection_that_autoroute_could_not_finish_is_handed_to_the_router_and_escape_ends_the_hand_over() {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = super::View::Board;
    let track = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        board
            .tracks
            .iter()
            .find_map(|t| match t {
                BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000 => Some(t.uuid),
                _ => None,
            })
            .expect("the board has a horizontal track")
    };
    s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [track.to_string()] }) }).unwrap();
    let at = s.engine.as_ref().unwrap().design().connectivity().unwrap().unconnected_edges().into_iter().next().expect("the deleted track left a connection").source_pos;
    s.last_output = json!({ "routed": 0, "failed": [{ "net": "n", "at": [at.x, at.y], "reason": "no way" }] });
    tools::finish_failed_autoroute(&mut s);
    assert!(matches!(&s.tools.active, Some(Active::Route(route)) if route.looping() && route.routing()), "the router waits for the hand to finish the connection");
    tools::cancel(&mut s);
    assert!(s.tools.active.is_none(), "Escape ends the hand over");
}

fn board_with_one_open_connection() -> (State, kelvin_engine::geom::V2) {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.ui.view = super::View::Board;
    let track = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        board
            .tracks
            .iter()
            .find_map(|t| match t {
                BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000 => Some(t.uuid),
                _ => None,
            })
            .expect("the board has a horizontal track")
    };
    s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [track.to_string()] }) }).unwrap();
    let at = s.engine.as_ref().unwrap().design().connectivity().unwrap().unconnected_edges().into_iter().next().expect("the deleted track left a connection").source_pos;
    (s, at)
}

#[test]
fn the_result_of_an_autoroute_run_with_failures_is_a_card_that_names_each_failed_connection_and_reaches_it() {
    let (mut s, at) = board_with_one_open_connection();
    let failed = [json!({ "net": "RX_CE", "at": [at.x, at.y], "reason": "no way" }), json!({ "net": "GND", "at": [0, 0], "reason": "" })];
    tools::autoroute_card_report(&mut s, 3, &failed);
    let (head, rows) = tools::autoroute_summary(&s).expect("the failures are shown");
    assert_eq!(head, "Autoroute: 3 routed, 2 failed");
    assert_eq!(rows, ["RX_CE · no way", "GND · no route found"]);

    tools::reach_failed_connection(&mut s, 0);
    assert!(matches!(&s.tools.active, Some(Active::Route(route)) if route.looping() && route.routing()), "a row hands its connection to the router");
    assert!(tools::autoroute_summary(&s).is_some(), "the card stays while the hand works");
    tools::cancel(&mut s);
    assert!(s.tools.active.is_none() && tools::autoroute_summary(&s).is_some(), "the first Escape ends the hand over and keeps the card");
    tools::cancel(&mut s);
    assert!(tools::autoroute_summary(&s).is_none(), "the next Escape closes the card");
}

fn bar_the_way(s: &mut State) {
    let edge = s.engine.as_ref().unwrap().design().connectivity().unwrap().unconnected_edges().into_iter().next().unwrap();
    let (a, b) = (edge.source_pos, edge.target_pos);
    let (x, y) = (f64::from(a.x + b.x) / 2e6, f64::from(a.y + b.y) / 2e6);
    let (half_x, half_y) = if (a.x - b.x).abs() >= (a.y - b.y).abs() { (0.25, 100.0) } else { (100.0, 0.25) };
    let text = format!(
        "(zone (net \"\") (layers \"F.Cu\" \"B.Cu\") (uuid \"eeeeeeee-0000-4000-8000-000000000501\") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (filled_areas_thickness no) \
         (keepout (tracks not_allowed) (vias not_allowed) (pads allowed) (copperpour allowed) (footprints allowed)) (polygon (pts (xy {l} {t}) (xy {r} {t}) (xy {r} {d}) (xy {l} {d}))))",
        l = x - half_x,
        r = x + half_x,
        t = y - half_y,
        d = y + half_y,
    );
    s.engine_apply(Call { command: "item.add".into(), args: json!({ "document": "pic_programmer.kicad_pcb", "text": text }) }).unwrap();
}

#[test]
fn the_neck_ring_of_a_connection_goes_when_the_connection_is_completed_by_hand() {
    let (mut s, _) = board_with_one_open_connection();
    s.ui.view = View::Board;
    let (net, a, b) = {
        let design = s.engine.as_ref().unwrap().design();
        let edge = design.connectivity().unwrap().unconnected_edges().into_iter().next().unwrap();
        (design.pcb().nets[edge.net as usize].clone(), edge.source_pos, edge.target_pos)
    };
    let neck = json!({ "at": [a.x, a.y], "layer": "F.Cu", "short_nm": 48_000, "blocker_net": "GND" });
    tools::autoroute_card_report(&mut s, 0, &[json!({ "net": net, "at": [a.x, a.y], "to": [b.x, b.y], "reason": "no way", "neck": neck })]);
    assert_eq!(tools::autoroute_necks(&s).len(), 1);
    let mm = |nm: i32| f64::from(nm) / 1e6;
    let text = format!("(segment (start {} {}) (end {} {}) (width 0.25) (layer \"B.Cu\") (net \"{net}\") (uuid \"eeeeeeee-0000-4000-8000-000000000502\"))", mm(a.x), mm(a.y), mm(b.x), mm(b.y));
    s.engine_apply(Call { command: "item.add".into(), args: json!({ "document": "pic_programmer.kicad_pcb", "text": text }) }).unwrap();
    assert!(tools::autoroute_necks(&s).is_empty());
    assert!(tools::autoroute_summary(&s).is_some(), "the card stays");
}

#[test]
fn the_card_and_its_marks_go_when_the_run_is_undone_and_stay_when_a_later_edit_is_undone() {
    let (mut s, at) = board_with_one_open_connection();
    let neck = json!({ "at": [at.x, at.y], "layer": "F.Cu", "short_nm": 48_000, "blocker_net": "GND" });
    let text = |index: u32| format!("(segment (start 10 {index}) (end 12 {index}) (width 0.25) (layer \"B.Cu\") (net \"\") (uuid \"eeeeeeee-0000-4000-8000-00000000060{index}\"))");
    let add = |s: &mut State, index: u32| {
        s.engine_apply(Call { command: "item.add".into(), args: json!({ "document": "pic_programmer.kicad_pcb", "text": text(index) }) }).unwrap();
    };
    add(&mut s, 1);
    tools::autoroute_card_report(&mut s, 1, &[json!({ "net": "A", "at": [at.x, at.y], "reason": "no way", "neck": neck })]);
    add(&mut s, 2);
    s.history_apply(false).unwrap();
    assert_eq!(tools::autoroute_necks(&s).len(), 1, "the copper of the run is still on the board");
    s.history_apply(false).unwrap();
    assert!(tools::autoroute_summary(&s).is_none() && tools::autoroute_necks(&s).is_empty(), "the run is undone");
    s.history_apply(true).unwrap();
    assert!(tools::autoroute_summary(&s).is_none());
}

#[test]
fn a_real_run_that_fails_shows_the_failed_connection_in_the_card_and_a_run_without_failure_clears_it() {
    let (mut s, _) = board_with_one_open_connection();
    let pad = {
        let design = s.engine.as_ref().unwrap().design();
        let board = design.board.as_ref().map(|(_, board)| &**board).unwrap();
        board.item_uuid(design.connectivity().unwrap().unconnected_edges()[0].source)
    };
    bar_the_way(&mut s);
    s.set_selection(std::iter::once(pad).collect());
    tools::autoroute_selected(&mut s);
    assert_eq!(s.last_output["routed"].as_u64(), Some(0), "{}", s.last_output);
    let (head, rows) = tools::autoroute_summary(&s).expect("the failure is shown where the user looks");
    assert_eq!(head, "Autoroute: 0 routed, 1 failed");
    assert_eq!(rows.len(), 1);
    assert!(rows[0].starts_with("VCC"), "{rows:?}");
    assert!(matches!(&s.tools.active, Some(Active::Route(route)) if route.looping()), "the failed connection waits for the hand");

    tools::cancel(&mut s);
    tools::cancel(&mut s);
    assert!(s.tools.active.is_none() && tools::autoroute_summary(&s).is_none());
    tools::autoroute_card_report(&mut s, 0, &[json!({ "net": "A", "at": [0, 0], "reason": "no way" })]);
    s.set_selection(Default::default());
    tools::autoroute_selected(&mut s);
    assert!(tools::autoroute_summary(&s).is_some(), "a run with nothing selected does not start and keeps the card");
    s.set_selection(std::iter::once(pad).collect());
    tools::autoroute_selected(&mut s);
    assert!(tools::autoroute_summary(&s).is_some_and(|(head, _)| head == "Autoroute: 0 routed, 1 failed"), "a new run replaces the old card");
}

#[test]
fn the_finish_action_ends_the_route_session_and_keeps_the_tracks_that_it_laid() {
    let (mut s, at) = board_with_one_open_connection();
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    let (target, tracks_before) = {
        let design = s.engine.as_ref().unwrap().design();
        (design.connectivity().unwrap().unconnected_edges().into_iter().next().unwrap().target_pos, design.pcb().tracks.len())
    };
    tools::autoroute_card_report(&mut s, 0, &[json!({ "net": "RX_CE", "at": [at.x, at.y], "reason": "no way" })]);
    tools::reach_failed_connection(&mut s, 0);
    assert!(tools::routing_now(&s), "the router has the connection");
    let point = tools::screen(&s, target);
    tools::moved(&mut s, point, &mut rune::Tx::default());
    s.run(super::keymap::Action::RouteFinish);
    assert!(!tools::routing_now(&s), "Finish ends the route session");
    let tracks = &s.engine.as_ref().unwrap().design().pcb().tracks;
    assert!(tracks.len() > tracks_before, "the route leaves its tracks on the board");
    assert!(tracks[tracks_before..].iter().all(|t| matches!(t, BoardTrack::Track(t) if t.net == 1)), "the new tracks carry the net of the connection");
    assert!(matches!(&tracks[tracks_before], BoardTrack::Track(t) if t.start == at), "the first track starts at the failed connection");
}

#[test]
fn a_connection_with_a_neck_is_marked_where_it_is_too_narrow() {
    let (mut s, at) = board_with_one_open_connection();
    let neck = json!({ "at": [at.x + 1_000_000, at.y], "layer": null, "via": true, "short_nm": 47_200, "proven": true, "blocker_net": "+3.3V", "gap_nm": 351_000, "needed_nm": 399_000 });
    let track = json!({ "at": [at.x, at.y], "layer": "B.Cu", "via": false, "short_nm": 70_000, "proven": false, "blocker_net": null, "gap_nm": null, "needed_nm": null });
    let failed = [
        json!({ "net": "RX_CE", "at": [at.x, at.y], "reason": "no path", "neck": neck }),
        json!({ "net": "TX", "at": [at.x, at.y], "reason": "no path", "neck": track }),
        json!({ "net": "GND", "at": [0, 0], "reason": "no way" }),
    ];
    tools::autoroute_card_report(&mut s, 0, &failed);
    let (_, rows) = tools::autoroute_summary(&s).unwrap();
    assert_eq!(rows, ["RX_CE · no room for a via by +3.3V (48 µm)", "TX · no room on B.Cu (70 µm)", "GND · no way"]);
    let marks = tools::autoroute_necks(&s);
    assert_eq!(marks, [(kelvin_engine::geom::V2::new(at.x + 1_000_000, at.y), "48 µm too narrow".to_owned()), (at, "70 µm too narrow".to_owned())]);
    s.ui.view = super::View::Schematic;
    assert!(tools::autoroute_necks(&s).is_empty(), "the marks belong to the board");
    s.ui.view = super::View::Board;
    tools::cancel(&mut s);
    assert!(tools::autoroute_necks(&s).is_empty(), "closing the card takes the marks away");
}

fn board_with_a_walled_in_connection() -> (State, kelvin_engine::kiid::Kiid) {
    let (mut s, _) = board_with_one_open_connection();
    let (pad, far) = {
        let design = s.engine.as_ref().unwrap().design();
        let board = design.board.as_ref().map(|(_, board)| &**board).unwrap();
        let edge = design.connectivity().unwrap().unconnected_edges().into_iter().next().unwrap();
        (board.item_uuid(edge.source), edge.target_pos)
    };
    let square = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(x, y)| [far.x + x * 1_500_000, far.y + y * 1_500_000]);
    let args = json!({ "layer": "F.Cu", "points": square, "settings": { "layers": ["F.Cu", "B.Cu"], "keepout_tracks": true, "keepout_vias": true } });
    s.engine_apply(Call { command: "board.add_rule_area".into(), args }).unwrap();
    (s, pad)
}

#[test]
fn route_again_runs_the_same_items_and_the_new_card_keeps_the_tick() {
    let (mut s, pad) = board_with_a_walled_in_connection();
    s.set_selection(std::iter::once(pad).collect());
    tools::autoroute_selected(&mut s);
    assert_eq!(tools::autoroute_moves(&s), Some(false), "a run starts without leave to move tracks: {}", s.last_output);
    tools::toggle_autoroute_moves(&mut s);
    assert_eq!(tools::autoroute_moves(&s), Some(true));
    tools::autoroute_again(&mut s);
    assert_eq!(s.last_output["failed"].as_array().map(Vec::len), Some(1), "the wall holds with leave to move tracks: {}", s.last_output);
    assert_eq!(tools::autoroute_moves(&s), Some(true), "{}", s.last_output);
}

#[test]
fn the_card_and_the_neck_marks_do_not_follow_into_another_project() {
    let (mut s, at) = board_with_one_open_connection();
    let neck = json!({ "at": [at.x, at.y], "layer": "F.Cu", "short_nm": 48_000, "blocker_net": "GND" });
    tools::autoroute_card_report(&mut s, 0, &[json!({ "net": "VCC", "at": [at.x, at.y], "reason": "no path", "neck": neck })]);
    assert_eq!(tools::autoroute_necks(&s).len(), 1);
    let other = crate::test_ref::demo("complex_hierarchy/complex_hierarchy.kicad_pro");
    s.install(open::open(Path::new(other), s.look(), None).unwrap());
    s.ui.view = View::Board;
    assert!(tools::autoroute_necks(&s).is_empty(), "neck marks of the left board are drawn on the new one: {:?}", tools::autoroute_necks(&s));
    assert!(tools::autoroute_summary(&s).is_none(), "the card of the left board stays: {:?}", tools::autoroute_summary(&s));
}

#[test]
fn a_neck_mark_returns_when_an_undo_opens_the_connection_again() {
    let (mut s, _) = board_with_one_open_connection();
    let (net, a, b) = {
        let design = s.engine.as_ref().unwrap().design();
        let edge = design.connectivity().unwrap().unconnected_edges().into_iter().next().unwrap();
        (design.pcb().nets[edge.net as usize].clone(), edge.source_pos, edge.target_pos)
    };
    let neck = json!({ "at": [a.x, a.y], "layer": "F.Cu", "short_nm": 48_000, "blocker_net": "GND" });
    tools::autoroute_card_report(&mut s, 0, &[json!({ "net": net, "at": [a.x, a.y], "to": [b.x, b.y], "reason": "no way", "neck": neck })]);
    let mm = |nm: i32| f64::from(nm) / 1e6;
    let text = format!("(segment (start {} {}) (end {} {}) (width 0.25) (layer \"B.Cu\") (net \"{net}\") (uuid \"eeeeeeee-0000-4000-8000-000000000503\"))", mm(a.x), mm(a.y), mm(b.x), mm(b.y));
    s.engine_apply(Call { command: "item.add".into(), args: json!({ "document": "pic_programmer.kicad_pcb", "text": text }) }).unwrap();
    assert!(tools::autoroute_necks(&s).is_empty());
    s.run(super::keymap::Action::Undo);
    assert_eq!(tools::autoroute_necks(&s).len(), 1, "the connection is open again and the card still lists it");
}

#[test]
fn the_press_of_autoroute_and_the_frames_beside_the_route_stay_under_a_frame_of_work() {
    use super::export_frame_tests::{held, open_in_runtime, timed};
    let mut rt = open_in_runtime(crate::test_ref::demo("stickhub/StickHub.kicad_pro"));
    rt.update(|s: &mut State, _| {
        let ids: Vec<String> = s.engine.as_ref().unwrap().design().pcb().tracks.iter().map(|track| track.uuid().to_string()).collect();
        s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": ids }) }).unwrap();
        let footprints = s.engine.as_ref().unwrap().design().pcb().footprints.iter().map(|footprint| footprint.uuid).collect();
        s.set_selection(footprints);
    });
    let began = std::time::Instant::now();
    for frame in 0.. {
        rt.frame(1.0 / 60.0);
        if frame >= 120 && rt.state.away.is_none() && rt.state.engine.is_some() {
            break;
        }
        assert!(began.elapsed().as_secs() < 120, "the engine comes back after the delete");
    }
    let mut touched = Vec::new();
    let press = timed(|| {
        rt.update(|s: &mut State, _| touched = kelvin_engine::frame_guard::watching(|| tools::autoroute_selected(s)).1);
    });
    assert!(tools::autoroute_running(&rt.state), "the route runs beside the frame: {touched:?} {}", rt.state.last_output);
    assert!(touched.iter().all(|touch| !touch.starts_with("edit:")), "the press edited the board on the frame: {touched:?}");
    let mut over: Vec<String> = held("autoroute press", press).into_iter().collect();
    for _ in 0..30 {
        let took = timed(|| {
            rt.frame(1.0 / 60.0);
        });
        over.extend(held("autoroute frame", took));
    }
    assert!(tools::autoroute_running(&rt.state), "the run lasts longer than the frames measured");
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    let began = std::time::Instant::now();
    while tools::autoroute_running(&rt.state) {
        assert!(began.elapsed().as_secs() < 600, "the cancelled run ends");
        std::thread::sleep(std::time::Duration::from_millis(5));
        rt.frame(1.0 / 60.0);
    }
    assert!(over.is_empty(), "{over:?}");
}
