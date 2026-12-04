use super::*;

#[test]
fn only_one_item_or_plain_tracks_can_be_dragged_as_can_inline_drag_decides() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    let board = s.engine.as_ref().unwrap().design().pcb();
    let tracks: Vec<Kiid> = board.tracks.iter().filter_map(|t| match t { BoardTrack::Track(t) if t.mid.is_none() => Some(t.uuid), _ => None }).take(2).collect();
    let vias: Vec<Kiid> = board.tracks.iter().filter_map(|t| match t { BoardTrack::Via(v) => Some(v.uuid), _ => None }).take(2).collect();
    assert!(tracks.len() == 2 && vias.len() == 2, "the board has tracks and vias");
    assert!(routable(&s, &tracks), "several plain tracks");
    assert!(routable(&s, &vias[..1]), "one via");
    assert!(!routable(&s, &vias), "several vias are not a drag in KiCad");
    assert!(!routable(&s, &[tracks[0], vias[0]]), "a track with a via is not a drag in KiCad");
}

#[test]
fn the_pair_dimensions_dialog_sets_the_custom_pair_of_the_router() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    pair_dimensions_scene(&mut s);
    let form = s.palette.form.as_mut().expect("the dialog opens");
    form.fill_length("width", 150_000);
    form.fill_length("gap", 220_000);
    form.toggle("via_gap_same", false);
    form.fill_length("via_gap", 300_000);
    crate::shell::palette::form::apply(&mut s);
    assert!(s.palette.form.is_none(), "OK closes the dialog");
    let pair = s.engine.as_ref().unwrap().route_sizes().custom_diff_pair;
    assert_eq!((pair.width, pair.gap, pair.via_gap), (150_000, 220_000, 300_000));
    open_pair_dimensions(&mut s);
    let values = s.palette.form.as_ref().unwrap().values();
    assert_eq!(values.get("gap").and_then(Value::as_i64), Some(220_000), "the dialog opens with the current pair");
}

#[test]
fn the_pair_action_starts_a_route_whose_head_is_two_tracks() {
    let path = std::path::Path::new("D:/kelvin/ref/kicad/qa/data/pcbnew/skew_within_diff_pairs_drc.kicad_pcb");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    scene(&mut s, "pair");
    let r = route(&mut s).expect("the routing tool is active");
    assert!(r.routing() && r.diff_pair(), "the pair route is in progress");
    assert!(r.preview.items.iter().filter(|item| item.head).count() >= 2, "the head holds two tracks");
}

#[test]
fn break_track_splits_the_track_under_the_pointer_in_one_undo_step() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    let count = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, b)| b.tracks.len()).unwrap();
    let middle = s
        .engine
        .as_ref()
        .and_then(|e| e.design().board.as_ref())
        .and_then(|(_, board)| {
            board.tracks.iter().find_map(|t| match t {
                BoardTrack::Track(t) if t.mid.is_none() && V2::new(t.end.x - t.start.x, 0).squared_euclidean_norm() > 8_000_000i64 * 8_000_000 && t.start.y == t.end.y => Some(V2::new((t.start.x + t.end.x) / 2, t.start.y)),
                _ => None,
            })
        })
        .expect("the board has a long horizontal track");
    s.selected.clear();
    s.ui.pointer = Some(screen(&s, middle));
    assert!(breakable(&s), "a track under the pointer needs no selection");
    let before = count(&s);
    break_track(&mut s);
    assert_eq!(count(&s), before + 1);
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before, "one undo step");
}

#[test]
fn the_width_keys_step_the_selected_tracks_through_the_size_list_when_no_tool_is_active() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    let width = |s: &State, id: Kiid| {
        let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| &**board).unwrap();
        board.tracks.iter().find_map(|track| match track {
            BoardTrack::Track(track) if track.uuid == id => Some(track.width),
            _ => None,
        })
    };
    let id = s.engine.as_ref().unwrap().design().board.as_ref().and_then(|(_, board)| board.tracks.iter().find_map(|track| matches!(track, BoardTrack::Track(_)).then(|| track.uuid()))).unwrap();
    s.engine_call(Call { command: "predefined_sizes.set".into(), args: json!({ "track_widths": [1_000_000, 1_200_000], "via_dimensions": [{ "diameter": 1_000_000, "drill": 500_000 }] }) });
    s.set_selection(std::iter::once(id).collect());
    assert!(steppable(&s).is_some());
    s.run(Action::RouteWidthNext);
    assert_eq!(width(&s, id), Some(1_000_000), "the key takes the first larger entry of the list");
    s.run(Action::RouteWidthNext);
    assert_eq!(width(&s, id), Some(1_200_000));
    s.run(Action::RouteWidthPrev);
    assert_eq!(width(&s, id), Some(1_000_000));
    s.history_apply(false).unwrap();
    assert_eq!(width(&s, id), Some(1_200_000), "one undo step for each press");
    s.set_selection(Default::default());
    assert!(steppable(&s).is_none(), "an empty selection steps nothing");
}

#[test]
fn the_router_settings_dialog_shows_the_engine_options_and_applies_them_without_a_board_change() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    settings_scene(&mut s, "shove");
    let form = s.palette.form.as_mut().expect("the dialog opens");
    assert_eq!(form.values().get("mode").and_then(Value::as_str), Some("shove"));
    form.toggle("shove_vias", false);
    let revision = s.engine.as_ref().unwrap().revision();
    crate::shell::palette::form::apply(&mut s);
    assert!(s.palette.form.is_none(), "OK closes the dialog");
    assert_eq!(s.engine.as_ref().unwrap().revision(), revision, "the settings are not a board change");
    assert!(s.tools.router_mode == Mode::Shove);
    let read = s.engine.as_mut().unwrap().route_settings().unwrap();
    assert_eq!((read["mode"].as_str(), read["shove_vias"].as_bool()), (Some("shove"), Some(false)));
    open_settings(&mut s);
    let again = s.palette.form.as_ref().unwrap().values();
    assert_eq!((again.get("mode").and_then(Value::as_str), again.get("shove_vias").and_then(Value::as_bool)), (Some("shove"), Some(false)), "the dialog opens with the current options");
}

#[test]
fn the_autoroute_action_routes_the_selected_pad_and_one_undo_step_takes_the_result_back() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    let track = {
        let board = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, board)| &**board).unwrap();
        board.tracks.iter().find_map(|t| match t {
            BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000 => Some(t.uuid),
            _ => None,
        })
    }
    .expect("the board has a horizontal track");
    s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [track.to_string()] }) }).unwrap();
    let (id, before) = {
        let design = s.engine.as_ref().unwrap().design();
        let edge = design.connectivity().unwrap().unconnected_edges().into_iter().next().expect("the deleted track left an unrouted connection");
        let board = design.board.as_ref().map(|(_, board)| &**board).unwrap();
        (board.item_uuid(edge.source), board.tracks.len())
    };
    s.set_selection(std::collections::HashSet::from([id]));
    assert!(crate::shell::palette::disabled(&s, &crate::shell::palette::Target::Command(Action::RouteAutoroute)).is_none());
    autoroute_selected(&mut s);
    let routed = s.last_output["routed"].as_u64().unwrap();
    let failed = s.last_output["failed"].as_array().unwrap().len() as u64;
    assert!(routed + failed >= 1, "the router tried the connection of the pad: {}", s.last_output);
    let after = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.tracks.len()).unwrap();
    assert_eq!(routed > 0, after > before);
    if routed > 0 {
        s.history_apply(false).unwrap();
        assert_eq!(s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.tracks.len()).unwrap(), before, "one undo step takes the routed tracks back");
    }
}
#[test]
fn route_selected_starts_a_route_at_the_unrouted_end_and_escape_ends_the_whole_loop() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    let (id, _) = unrouted_pad(&mut s);
    s.set_selection(std::collections::HashSet::from([id]));
    assert!(s.shown_selection().len() == 1);
    s.run(Action::RouteSelected);
    assert!(route(&mut s).is_some_and(|r| r.routing && r.looping), "the first anchor starts a route");
    assert!(s.shown_selection().is_empty(), "the selection is cleared, as KiCad does");
    cancel(&mut s);
    assert!(s.tools.active.is_none(), "Escape ends the loop");
}

#[test]
fn finishing_a_route_of_route_selected_goes_on_to_the_next_anchor_and_ends_with_the_last() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    let (id, _) = unrouted_pad(&mut s);
    s.set_selection(std::collections::HashSet::from([id]));
    s.run(Action::RouteSelected);
    let queued = route(&mut s).map_or(0, |r| r.queue.len());
    for _ in 0..=queued {
        if route(&mut s).is_none() {
            break;
        }
        cancel_current_item(&mut s);
    }
    assert!(s.tools.active.is_none(), "skipping each item ends the loop after the last one");
}
