use std::collections::HashSet;
use std::path::Path;

use super::*;

use crate::test_ref::pic_project as pic_path;

fn board() -> State {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    s
}

fn routing_from_an_unrouted_pad() -> State {
    let mut s = board();
    let (id, _) = unrouted_pad(&mut s);
    s.set_selection(HashSet::from([id]));
    s.run(Action::RouteSelected);
    assert!(route(&mut s).is_some_and(|r| r.routing), "Route Selected starts a route at the unrouted pad");
    s
}


#[test]
fn the_break_track_action_splits_the_track_under_the_pointer_in_one_undo_step() {
    let mut s = board();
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
    std::sync::Arc::make_mut(&mut s.selected).clear();
    s.ui.pointer = Some(screen(&s, middle));
    let before = count(&s);
    s.run(Action::BreakTrack);
    assert_eq!(count(&s), before + 1, "the action splits the track at the pointer");
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before, "one undo step");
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
    let mut s = board();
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
    let mut s = board();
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
    let mut s = board();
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


fn head_shape(s: &mut State) -> Vec<String> {
    route(s).expect("the route goes on").preview.items.iter().map(|item| format!("{:?}", item.shape)).collect()
}

