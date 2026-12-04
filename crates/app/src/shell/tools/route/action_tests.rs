use std::collections::HashSet;
use std::path::Path;

use super::*;

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    Some(s)
}

fn routing_from_an_unrouted_pad() -> Option<State> {
    let mut s = board()?;
    let (id, _) = unrouted_pad(&mut s);
    s.set_selection(HashSet::from([id]));
    s.run(Action::RouteSelected);
    assert!(route(&mut s).is_some_and(|r| r.routing), "Route Selected starts a route at the unrouted pad");
    Some(s)
}

#[test]
fn the_layer_pair_action_opens_the_card_for_the_pair_and_a_set_pair_step_keeps_the_default_pair_unnamed() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    assert!(!s.tools.pair_card);
    s.run(Action::RouteLayerPair);
    assert!(s.tools.pair_card, "the action opens the layer pair card");
    assert!(s.tools.via_card.is_none() && s.tools.sizes.is_none(), "one card at a time");
    session_step(&mut s, "route.set_layer_pair", json!({ "top": "F.Cu", "bottom": "B.Cu" }), "Layer pair").unwrap();
    assert_eq!(super::super::pair_card::suffix(&s), "", "the default pair adds nothing to the route title");
    assert!(session_step(&mut s, "route.set_layer_pair", json!({ "top": "In1.Cu", "bottom": "B.Cu" }), "Layer pair").is_err(), "a layer that the board does not have is refused");
    super::super::pair_card::close(&mut s);
    assert!(!s.tools.pair_card);
}

#[test]
fn the_custom_size_action_opens_the_size_card_with_the_current_custom_sizes() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    assert!(s.tools.sizes.is_none());
    s.run(Action::RouteCustomSize);
    assert!(s.tools.sizes.is_some(), "the action opens the track and via size card");
    session_step(&mut s, "route.set_sizes", json!({ "choice": "custom", "width": 400_000, "via_diameter": 900_000, "via_drill": 500_000 }), "Sizes").unwrap();
    let sizes = s.engine.as_ref().unwrap().route_sizes();
    assert_eq!((sizes.custom_track_width, sizes.custom_via_size.diameter, sizes.custom_via_size.drill), (400_000, 900_000, 500_000));
    s.run(Action::RouteCustomSize);
    assert!(s.tools.sizes.is_some(), "the card opens again with the new values");
    super::super::size_card::close(&mut s);
    assert!(s.tools.sizes.is_none());
}

#[test]
fn the_via_actions_open_the_layer_card_of_their_via_type_only_while_a_route_runs() {
    let Some(mut idle) = board() else { return crate::test_skip::skipped() };
    idle.run(Action::RouteSelectLayerVia);
    assert!(idle.tools.via_card.is_none(), "no route, no card");
    let Some(mut s) = routing_from_an_unrouted_pad() else { return crate::test_skip::skipped() };
    for (action, via_type) in [(Action::RouteSelectLayerVia, "through"), (Action::RouteSelectLayerBlindVia, "blind"), (Action::RouteSelectLayerMicroVia, "micro")] {
        s.run(action);
        assert_eq!(s.tools.via_card, Some(via_type), "{via_type}");
        assert!(!s.tools.pair_card && s.tools.sizes.is_none());
    }
    super::super::via_card::close(&mut s);
    place_via_on(&mut s, "through", "B.Cu");
    let preview = &route(&mut s).expect("the route goes on").preview;
    assert!(preview.items.iter().any(|item| matches!(item.shape, PreviewShape::Via { .. })), "the head carries the via that the card placed");
}

#[test]
fn the_break_track_action_splits_the_track_under_the_pointer_in_one_undo_step() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let count = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, b)| b.tracks.len()).unwrap();
    let middle = s
        .engine
        .as_ref()
        .and_then(|e| e.design().board.as_ref())
        .and_then(|(_, board)| {
            board.tracks.iter().find_map(|t| match t {
                BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 8_000_000 => Some(V2::new((t.start.x + t.end.x) / 2, t.start.y)),
                _ => None,
            })
        })
        .expect("the board has a long horizontal track");
    s.selected.clear();
    s.ui.pointer = Some(screen(&s, middle));
    let before = count(&s);
    s.run(Action::BreakTrack);
    assert_eq!(count(&s), before + 1, "the action splits the track at the pointer");
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before, "one undo step");
}

#[test]
fn route_selected_and_from_end_start_a_looping_route_and_skip_goes_on_to_the_next_anchor() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let (id, _) = unrouted_pad(&mut s);
    for (action, from_end) in [(Action::RouteSelected, false), (Action::RouteSelectedFromEnd, true)] {
        s.set_selection(HashSet::from([id]));
        s.run(action);
        assert!(route(&mut s).is_some_and(|r| r.routing && r.looping && r.from_end() == from_end), "{action:?}");
        let queued = route(&mut s).map_or(0, |r| r.queue.len());
        s.run(Action::RouteCancelItem);
        assert!(queued == 0 || route(&mut s).is_some(), "skipping an item goes on while the queue holds another");
        cancel(&mut s);
        assert!(s.tools.active.is_none(), "Escape ends the loop");
    }
}

fn two_unrouted_pads(s: &mut State) -> (Kiid, Kiid) {
    let (first, _) = unrouted_pad(s);
    let tracks: Vec<Kiid> = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, b)| b.tracks.iter().filter_map(|t| matches!(t, BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000).then(|| t.uuid())).collect()).unwrap();
    s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [tracks[0].to_string()] }) }).unwrap();
    let design = s.engine.as_ref().unwrap().design();
    let board = design.board.as_ref().map(|(_, board)| &**board).unwrap();
    let pads: Vec<Kiid> = design.connectivity().unwrap().unconnected_edges().into_iter().map(|edge| board.item_uuid(edge.source)).filter(|id| *id != first).collect();
    (first, pads[0])
}

#[test]
fn route_selected_visits_the_anchors_in_the_order_that_the_items_were_selected() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let (a, b) = two_unrouted_pads(&mut s);
    let anchor = |s: &State, id: Kiid| {
        let answer = s.engine.as_ref().unwrap().query("board.route_selected_anchors", &json!({ "items": [id.to_string()] })).unwrap();
        V2::new(answer["anchors"][0]["at"][0].as_i64().unwrap() as i32, answer["anchors"][0]["at"][1].as_i64().unwrap() as i32)
    };
    for (clicked_first, clicked_second) in [(a, b), (b, a)] {
        s.set_selection(HashSet::from([clicked_first]));
        s.set_selection(HashSet::from([clicked_first, clicked_second]));
        s.run(Action::RouteSelected);
        let queue: Vec<V2> = route(&mut s).expect("the loop runs").queue.iter().copied().collect();
        assert_eq!(queue.first().copied(), Some(anchor(&s, clicked_second)), "the item that was clicked second waits behind the first");
        cancel(&mut s);
        s.tools.active = None;
    }
}

#[test]
fn a_route_of_route_selected_is_one_undo_step() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let (id, _) = unrouted_pad(&mut s);
    let other = s.engine.as_ref().unwrap().query("board.route_selected_anchors", &json!({ "items": [id.to_string()] })).unwrap()["anchors"][0]["other"].clone();
    let target = V2::new(other[0].as_i64().unwrap() as i32, other[1].as_i64().unwrap() as i32);
    let count = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, b)| b.tracks.len()).unwrap();
    let before = count(&s);
    s.set_selection(HashSet::from([id]));
    s.run(Action::RouteSelected);
    assert!(route(&mut s).is_some_and(|r| r.routing));
    let point = screen(&s, target);
    moved(&mut s, point, Mods::default());
    s.run(Action::RouteFinish);
    assert!(count(&s) > before, "finishing the route places the tracks");
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before, "one undo step takes the whole route back");
}

#[test]
fn breaking_a_locked_track_asks_first_and_the_confirmation_breaks_it_in_one_undo_step() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let count = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, b)| b.tracks.len()).unwrap();
    let track = first_long_track(&s).expect("the board has a long horizontal track");
    s.engine_apply(Call { command: "board_item.lock".into(), args: json!({ "ids": [track.to_string()], "mode": "lock" }) }).unwrap();
    s.set_selection(HashSet::from([track]));
    let middle = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, board)| {
        board.tracks.iter().find_map(|t| match t {
            BoardTrack::Track(t) if t.uuid == track => Some(V2::new((t.start.x + t.end.x) / 2, t.start.y)),
            _ => None,
        })
    });
    s.ui.pointer = Some(screen(&s, middle.expect("the track")));
    let before = count(&s);
    s.run(Action::BreakTrack);
    assert_eq!(count(&s), before, "a locked track is not broken before the answer");
    assert!(s.tools.break_ask.is_some(), "the confirmation waits");
    super::super::break_card::close(&mut s);
    assert!(s.tools.break_ask.is_none() && count(&s) == before, "Cancel leaves the track");
    s.run(Action::BreakTrack);
    assert!(s.tools.break_ask.is_some(), "the confirmation waits again");
    let mut tx = rune::Tx::default();
    super::super::break_card::on_key(&mut s, &rune::KeyEvent { key: rune::Key::Enter, mods: rune::Mods::default() }, &mut tx);
    assert!(s.tools.break_ask.is_none(), "Enter answers the confirmation");
    assert!(count(&s) > before, "Break Track splits the locked track");
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before, "one undo step");
}

#[test]
fn the_track_drag_setting_chooses_what_the_mouse_drag_of_a_track_does_and_the_keys_keep_their_mode() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let track = first_long_track(&s).expect("the board has a long horizontal track");
    for (setting, router_drag, free_angle) in [(0, false, false), (1, true, false), (2, true, true)] {
        s.ui.pcbnew.editing_track_drag_action = setting;
        s.set_selection(HashSet::from([track]));
        super::super::edit::start(&mut s, [400.0, 300.0], true);
        match &s.tools.active {
            Some(Active::Route(r)) => assert_eq!((r.dragging(), r.free_angle()), (router_drag, free_angle), "setting {setting}"),
            Some(Active::Move(_)) => assert!(!router_drag, "setting {setting} moves the track"),
            _ => panic!("setting {setting} starts nothing"),
        }
        cancel(&mut s);
        s.tools.active = None;
    }
    s.ui.pcbnew.editing_track_drag_action = 2;
    s.set_selection(HashSet::from([track]));
    s.ui.pointer = Some([400.0, 300.0]);
    s.run(Action::DragTrack45);
    assert!(route(&mut s).is_some_and(|r| r.dragging() && !r.free_angle()), "the D key drags in 45 degree mode whatever the setting says, as KiCad's action does");
}

#[test]
fn the_layer_card_of_a_via_opens_at_the_end_point_of_the_track() {
    let Some(mut s) = routing_from_an_unrouted_pad() else { return crate::test_skip::skipped() };
    s.canvases[crate::shell::BOARD].set_viewport([1440.0, 860.0]);
    let end = head_end(&s).expect("the route has a head end");
    let point = screen(&s, end);
    let viewport = s.canvases[editor(&s).canvas()].viewport();
    assert!(point[0] > 8.0 && point[1] > 8.0 && f64::from(point[0]) < viewport[0] - 240.0 && f64::from(point[1]) < viewport[1] - 200.0, "the head end lies inside the view for this board: {point:?}");
    s.run(Action::RouteSelectLayerVia);
    assert_eq!(s.tools.via_card, Some("through"));
    let layers = super::super::pair_card::names(&s).len();
    assert_eq!(super::super::via_card::origin(&s, layers), point, "the card origin is the screen point of the head end");
}

#[test]
fn the_arrow_keys_walk_the_rows_of_the_size_card_and_enter_chooses_the_row() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let press = |s: &mut State, key: rune::Key| super::super::size_card::on_key(s, &rune::KeyEvent { key, mods: Mods::default() }, &mut rune::Tx::default());
    s.run(Action::RouteCustomSize);
    assert!(!press(&mut s, rune::Key::Enter), "Enter before a row is walked is left to the fields");
    assert!(press(&mut s, rune::Key::Down) && press(&mut s, rune::Key::Down), "Down walks to the second row");
    assert!(press(&mut s, rune::Key::Enter), "Enter chooses the walked row");
    assert!(s.tools.sizes.is_none(), "the choice closes the card");
    let sizes = s.engine.as_ref().unwrap().route_sizes();
    assert!(!sizes.use_connected_track_width && !sizes.use_custom_track_via && sizes.track_width_index == 0 && sizes.via_size_index == 0, "the second row is Use net class values");
    s.run(Action::RouteCustomSize);
    assert!(press(&mut s, rune::Key::Up), "Up from no row walks to the last row");
    assert!(press(&mut s, rune::Key::Enter));
    let sizes = s.engine.as_ref().unwrap().route_sizes();
    assert_eq!(sizes.via_size_index, sizes.via_dimensions.len() - 1, "the last row is the last via size");
}

fn head_shape(s: &mut State) -> Vec<String> {
    route(s).expect("the route goes on").preview.items.iter().map(|item| format!("{:?}", item.shape)).collect()
}

#[test]
fn the_corner_mode_actions_set_the_corner_of_the_head_and_the_switch_walks_the_four_modes() {
    let Some(mut s) = routing_from_an_unrouted_pad() else { return crate::test_skip::skipped() };
    for (action, mode) in [
        (Action::RouteCornerArc90, "rounded_90"),
        (Action::RouteCorner90, "mitered_90"),
        (Action::RouteCornerArc45, "rounded_45"),
        (Action::RouteCorner45, "mitered_45"),
    ] {
        s.run(action);
        assert_eq!(corner_mode(&s).as_deref(), Some(mode), "{action:?}");
    }
    let start = corner_mode(&s).unwrap();
    let mut walked = Vec::new();
    for _ in 0..4 {
        s.run(Action::RouteCornerNext);
        walked.push(corner_mode(&s).unwrap());
    }
    assert_eq!(walked.last(), Some(&start), "four switches come back to the first mode");
    walked.sort();
    walked.dedup();
    assert_eq!(walked.len(), 4, "the switch visits each of the four modes");
}

#[test]
fn the_switch_posture_action_swaps_the_straight_and_the_diagonal_part_of_the_head() {
    let Some(mut s) = routing_from_an_unrouted_pad() else { return crate::test_skip::skipped() };
    let end = head_end(&s).expect("the route has a head end");
    let point = screen(&s, V2::new(end.x - 6_000_000, end.y + 2_500_000));
    moved(&mut s, point, Mods::default());
    let first = head_shape(&mut s);
    s.run(Action::RouteSwitchPosture);
    let flipped = head_shape(&mut s);
    assert_ne!(first, flipped, "the head changes shape");
    s.run(Action::RouteSwitchPosture);
    assert_eq!(head_shape(&mut s), first, "a second switch brings the first posture back");
}

#[test]
fn the_via_actions_end_the_head_in_a_via_and_a_second_press_takes_the_via_back() {
    for action in [Action::RoutePlaceVia, Action::RoutePlaceBlindVia, Action::RoutePlaceMicroVia] {
        let Some(mut s) = routing_from_an_unrouted_pad() else { return crate::test_skip::skipped() };
        let end = head_end(&s).expect("the route has a head end");
        let point = screen(&s, V2::new(end.x + 6_000_000, end.y + 2_500_000));
        moved(&mut s, point, Mods::default());
        let placing = |s: &mut State| route(s).map(|r| r.placing_via);
        assert_eq!(placing(&mut s), Some(false));
        s.run(action);
        assert_eq!(placing(&mut s), Some(true), "{action:?} ends the head in a via");
        s.run(action);
        assert_eq!(placing(&mut s), Some(false), "{action:?} a second time takes the via back");
    }
}

#[test]
fn the_nine_router_actions_have_the_keys_of_kicad() {
    let s = State::blank();
    for (action, chord) in [
        (Action::RoutePlaceVia, "v"),
        (Action::RoutePlaceBlindVia, "alt+shift+v"),
        (Action::RoutePlaceMicroVia, "mod+v"),
        (Action::RouteSwitchPosture, "slash"),
        (Action::RouteCornerNext, "mod+slash"),
        (Action::RouteCorner45, "mod+w"),
        (Action::RouteCorner90, "mod+alt+w"),
        (Action::RouteCornerArc45, "mod+shift+w"),
        (Action::RouteCornerArc90, "alt+w"),
    ] {
        assert_eq!(s.keymap.caps(action), rune::Keybind::new(chord).chords()[0].keycaps_on(rune::KeyPlatform::current()), "{action:?}");
    }
}
