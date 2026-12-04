use std::collections::HashMap;
use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::track::BoardTrack;
use serde_json::json;

use super::keymap::Action;
use super::tools::Active;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn wait_for_connectivity(s: &mut State) {
    let started = std::time::Instant::now();
    while s.connecting.is_some() {
        assert!(started.elapsed().as_secs() < 60, "the connectivity was not built in time");
        s.take_connected();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn loaded() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    wait_for_connectivity(&mut s);
    Some(s)
}

fn dragging(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Route(route)) if route.dragging())
}

fn moved(s: &mut State, at: V2) {
    let point = super::tools::screen(s, at);
    super::tools::moved(s, point, &mut rune::Tx::default());
}

#[test]
fn the_setting_warp_mouse_to_anchor_makes_a_single_footprint_drag_start_at_its_anchor() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    let (moving, from, onto) = super::tools::conflicting_pair(&s).unwrap();
    let far = V2::new(600_000_000, 0);
    let conflicts = |s: &mut State, warp: bool| {
        s.ui.common.input_warp_mouse_on_move = warp;
        s.set_selection([moving].into_iter().collect());
        s.ui.pointer = Some(super::tools::screen(s, from + far));
        s.run(Action::DragTrack45);
        assert!(dragging(s));
        moved(s, onto + far);
        let found = s.engine.as_ref().unwrap().route_courtyard_conflicts().unwrap();
        super::tools::cancel(s);
        found
    };
    assert!(!conflicts(&mut s, false).is_empty(), "without the warp the footprint moves by the way of the cursor");
    assert!(conflicts(&mut s, true).is_empty(), "with the warp the anchor goes to the cursor, which is far from the other footprint");
}

#[test]
fn a_footprint_drag_hides_the_ratsnest_of_its_pads_and_draws_the_lines_from_the_moved_pads_when_show_module_ratsnest_is_on() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    s.engine_call(Call { command: "board.delete_items".into(), args: json!({ "tracks": true, "zones": true }) });
    wait_for_connectivity(&mut s);
    let (moving, from, onto) = super::tools::conflicting_pair(&s).unwrap();
    let shown = |s: &State| s.pcb.as_ref().unwrap().ratsnest_lines();
    let before = shown(&s);
    assert!(before > 0, "the board has ratsnest lines");
    s.ui.pcbnew.pcb_display_ratsnest_footprint = false;
    s.set_selection([moving].into_iter().collect());
    s.ui.pointer = Some(super::tools::screen(&s, from));
    s.run(Action::DragTrack45);
    moved(&mut s, onto);
    assert_eq!((super::tools::dynamic_ratsnest_lines(&s), shown(&s)), (0, before), "the setting off leaves the ratsnest as it is");
    super::tools::cancel(&mut s);
    s.ui.pcbnew.pcb_display_ratsnest_footprint = true;
    s.set_selection([moving].into_iter().collect());
    s.ui.pointer = Some(super::tools::screen(&s, from));
    s.run(Action::DragTrack45);
    moved(&mut s, onto);
    assert!(super::tools::dynamic_ratsnest_lines(&s) > 0, "the pads of the moving footprint have lines");
    assert!(shown(&s) < before, "the lines of the moving pads are hidden: {} of {before}", shown(&s));
    super::tools::cancel(&mut s);
    assert_eq!(shown(&s), before, "the lines come back when the drag ends");
}

#[test]
fn the_move_tool_hides_the_ratsnest_of_the_pads_of_a_moving_footprint_and_draws_the_lines_from_the_moved_pads() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    s.engine_call(Call { command: "board.delete_items".into(), args: json!({ "tracks": true, "zones": true }) });
    wait_for_connectivity(&mut s);
    let (moving, from, onto) = super::tools::conflicting_pair(&s).unwrap();
    let shown = |s: &State| s.pcb.as_ref().unwrap().ratsnest_lines();
    let lines = |s: &State| {
        assert!(matches!(s.tools.active, Some(Active::Move(_))), "the move tool runs");
        super::tools::dynamic_ratsnest_lines(s)
    };
    let before = shown(&s);
    assert!(before > 0, "the board has ratsnest lines");
    s.ui.pcbnew.pcb_display_ratsnest_footprint = false;
    s.set_selection([moving].into_iter().collect());
    s.ui.pointer = Some(super::tools::screen(&s, from));
    s.run(Action::Move);
    moved(&mut s, onto);
    assert_eq!((lines(&s), shown(&s)), (0, before), "the setting off leaves the ratsnest as it is");
    super::tools::cancel(&mut s);
    s.ui.pcbnew.pcb_display_ratsnest_footprint = true;
    s.set_selection([moving].into_iter().collect());
    s.ui.pointer = Some(super::tools::screen(&s, from));
    s.run(Action::Move);
    moved(&mut s, onto);
    assert!(lines(&s) > 0, "the pads of the moving footprint have lines");
    assert!(shown(&s) < before, "the lines of the moving pads are hidden: {} of {before}", shown(&s));
    super::tools::cancel(&mut s);
    assert_eq!(shown(&s), before, "the lines come back when the move ends");
}

#[test]
fn the_move_tool_draws_the_local_ratsnest_of_a_moving_track_and_hides_the_lines_at_its_ends() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    let (track, from) = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        board.tracks.iter().find_map(|track| if let BoardTrack::Track(t) = track { (t.net > 0 && t.mid.is_none() && (t.end - t.start).x.abs() > 2_000_000).then_some((t.uuid, t.start)) } else { None }).expect("the board has a track with a net")
    };
    let away = from + V2::new(0, 30_000_000);
    let shown = |s: &State| s.pcb.as_ref().unwrap().ratsnest_lines();
    s.ui.pcbnew.pcb_display_ratsnest_footprint = false;
    s.set_selection([track].into_iter().collect());
    s.ui.pointer = Some(super::tools::screen(&s, from));
    s.run(Action::Move);
    moved(&mut s, away);
    assert_eq!(super::tools::dynamic_ratsnest_lines(&s), 0, "the setting off draws no local ratsnest");
    super::tools::cancel(&mut s);
    s.ui.pcbnew.pcb_display_ratsnest_footprint = true;
    let before = shown(&s);
    s.set_selection([track].into_iter().collect());
    s.ui.pointer = Some(super::tools::screen(&s, from));
    s.run(Action::Move);
    moved(&mut s, away);
    assert!(super::tools::dynamic_ratsnest_lines(&s) > 0, "the moving track has lines to its net");
    assert!(shown(&s) <= before);
    super::tools::cancel(&mut s);
    assert_eq!(shown(&s), before, "the lines come back when the move ends");
}

fn corner_of_two_tracks(s: &State) -> Option<(V2, Kiid)> {
    let board = s.engine.as_ref()?.design().pcb();
    let mut ends: HashMap<(i32, i32), Vec<(Kiid, i32)>> = HashMap::new();
    let mut vias: Vec<V2> = Vec::new();
    for track in &board.tracks {
        match track {
            BoardTrack::Track(t) if t.mid.is_none() => {
                ends.entry((t.start.x, t.start.y)).or_default().push((t.uuid, t.net));
                ends.entry((t.end.x, t.end.y)).or_default().push((t.uuid, t.net));
            }
            BoardTrack::Via(v) => vias.push(v.pos),
            _ => {}
        }
    }
    let pads: Vec<V2> = board.footprints.iter().flat_map(|f| f.pads.iter().map(|p| p.pos)).collect();
    let segments: Vec<(Kiid, V2, V2)> = board.tracks.iter().filter_map(|t| if let BoardTrack::Track(t) = t { Some((t.uuid, t.start, t.end)) } else { None }).collect();
    let near = |at: V2, limit: f64| {
        let apart = |p: V2| f64::from(p.x - at.x).hypot(f64::from(p.y - at.y));
        vias.iter().chain(pads.iter()).any(|&p| apart(p) < limit)
    };
    let crowded = |at: V2, mine: [Kiid; 2]| {
        segments.iter().filter(|(id, _, _)| !mine.contains(id)).any(|&(_, a, b)| {
            let (dx, dy) = (f64::from(b.x - a.x), f64::from(b.y - a.y));
            let length = dx.hypot(dy).max(1.0);
            let along = (((f64::from(at.x - a.x)) * dx + f64::from(at.y - a.y) * dy) / (length * length)).clamp(0.0, 1.0);
            f64::from(a.x) + along * dx - f64::from(at.x) < 1_500_000.0 && f64::from(a.y) + along * dy - f64::from(at.y) < 1_500_000.0 && (f64::from(a.x) + along * dx - f64::from(at.x)).hypot(f64::from(a.y) + along * dy - f64::from(at.y)) < 1_500_000.0
        })
    };
    ends.into_iter()
        .filter(|((x, y), items)| items.len() == 2 && items[0].0 != items[1].0 && items[0].1 == items[1].1 && !near(V2::new(*x, *y), 1_500_000.0) && !crowded(V2::new(*x, *y), [items[0].0, items[1].0]))
        .map(|((x, y), items)| (V2::new(x, y), items[0].0))
        .min_by_key(|(at, _)| (at.x, at.y))
}

#[test]
fn with_nothing_selected_a_drag_on_the_corner_of_two_tracks_of_one_net_picks_one_of_them() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    let (corner, _) = corner_of_two_tracks(&s).expect("the board has a corner of two tracks");
    s.ui.pointer = Some(super::tools::screen(&s, corner));
    s.run(Action::DragTrack45);
    assert!(dragging(&s), "the neighbouring segment filter trims the two tracks to one, so no menu opens");
}

#[test]
fn while_a_footprint_moves_its_ratsnest_is_brighter_and_the_static_lines_take_half_their_opacity() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    s.engine_call(Call { command: "board.delete_items".into(), args: json!({ "tracks": true, "zones": true }) });
    wait_for_connectivity(&mut s);
    let (moving, from, onto) = super::tools::conflicting_pair(&s).unwrap();
    let static_colors = |s: &State| s.pcb.as_ref().unwrap().ratsnest_colors();
    assert!(static_colors(&s).is_empty(), "the lines have the layer colour while nothing moves");
    s.ui.pcbnew.pcb_display_ratsnest_footprint = true;
    s.set_selection([moving].into_iter().collect());
    s.ui.pointer = Some(super::tools::screen(&s, from));
    s.run(Action::Move);
    moved(&mut s, onto);
    assert!(super::tools::dynamic_ratsnest_lines(&s) > 0);
    let dimmed = static_colors(&s);
    assert!(!dimmed.is_empty(), "the static lines take their own colour while a local ratsnest exists");
    let dynamic = s.pcb.as_ref().unwrap().dynamic_ratsnest_color(1);
    assert!(dimmed.iter().all(|color| color[3] < dynamic[3]), "the moving lines have the opacity of the layer plus 0.3 and the static lines half of it: {dimmed:?} against {dynamic:?}");
    super::tools::cancel(&mut s);
    assert!(static_colors(&s).is_empty(), "the colour of the layer comes back when the move ends");
}
