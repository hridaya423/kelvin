use std::collections::HashSet;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::track::BoardTrack;
use serde_json::json;

use super::keymap::Action;
use kelvin_engine::core::Call;
use super::{State, View};

fn board_state(unrouted: bool) -> Option<State> {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    if unrouted {
        s.engine_call(Call { command: "board.delete_items".into(), args: json!({ "tracks": true, "zones": true }) });
    }
    Some(s)
}

fn answer(s: &State, query: &str, from: &Kiid) -> HashSet<Kiid> {
    let reply = s.engine.as_ref().unwrap().query(query, &json!({ "ids": [from.to_string()] })).unwrap();
    reply["items"].as_array().unwrap().iter().map(|id| Kiid::parse(id.as_str().unwrap()).unwrap()).collect()
}

fn footprint_with_lines(s: &State, query: &str) -> (Kiid, HashSet<Kiid>) {
    let ids: Vec<Kiid> = s.engine.as_ref().unwrap().design().pcb().footprints.iter().map(|f| f.uuid).collect();
    ids.into_iter().map(|id| { let found = answer(s, query, &id); (id, found) }).find(|(_, found)| !found.is_empty()).expect("a footprint with unrouted lines")
}

#[test]
fn select_unconnected_adds_the_footprints_at_the_ends_of_the_lines_and_grab_unconnected_moves_the_nearest() {
    let Some(mut s) = board_state(true) else { return crate::test_skip::skipped() };
    let (from, ends) = footprint_with_lines(&s, "board.select_unconnected");
    s.set_selection(HashSet::from([from]));
    s.run(Action::SelectUnconnected);
    assert!(s.selected.contains(&from) && ends.iter().all(|id| s.selected.contains(id)), "the selection keeps the footprint and gains the ends");
    let (from, nearest) = footprint_with_lines(&s, "board.grab_unconnected");
    s.set_selection(HashSet::from([from]));
    s.ui.pointer = Some([300.0, 300.0]);
    s.run(Action::GrabUnconnected);
    assert!(nearest.iter().all(|id| s.selected.contains(id)) && !s.selected.contains(&from), "the nearest footprints replace the selection");
    assert!(s.tools.active.is_some(), "the move tool carries them");
}

#[test]
fn deselect_net_removes_the_items_of_the_net_of_the_selected_items_from_the_selection() {
    let Some(mut s) = board_state(false) else { return crate::test_skip::skipped() };
    let track = s.engine.as_ref().unwrap().design().pcb().tracks.iter().find_map(|t| match t { BoardTrack::Track(track) if track.net > 0 => Some(track.uuid), _ => None }).unwrap();
    s.set_selection(HashSet::from([track]));
    s.run(Action::SelectNet);
    assert!(s.selected.len() > 1, "the net holds more than one item");
    s.run(Action::DeselectNet);
    assert!(s.selected.is_empty(), "every item of the net leaves the selection: {}", s.selected.len());
}
