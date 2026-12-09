use super::*;

#[test]
fn only_one_item_or_plain_tracks_can_be_dragged_as_can_inline_drag_decides() {
    let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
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
fn the_pair_action_starts_a_route_whose_head_is_two_tracks() {
    let path = std::path::Path::new(crate::test_ref::corpus("kicad/qa/data/pcbnew/skew_within_diff_pairs_drc.kicad_pcb"));
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    scene(&mut s, "pair");
    let r = route(&mut s).expect("the routing tool is active");
    assert!(r.routing() && r.diff_pair(), "the pair route is in progress");
    assert!(r.preview.items.iter().filter(|item| item.head).count() >= 2, "the head holds two tracks");
}

#[test]
fn the_width_keys_step_the_selected_tracks_through_the_size_list_when_no_tool_is_active() {
    let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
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
fn route_selected_starts_a_route_at_the_unrouted_end_and_escape_ends_the_whole_loop() {
    let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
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
    let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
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
