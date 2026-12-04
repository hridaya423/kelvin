use std::collections::VecDeque;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use serde_json::{Value, json};

use super::super::Active;
use super::super::autoroute_card;
use super::super::super::State;
use super::{Route, advance};

pub(super) struct AutorouteRun {
    items: VecDeque<String>,
    item: String,
    anchors: VecDeque<V2>,
    layer: String,
    mode: &'static str,
    routed: u64,
    failed: Vec<Value>,
    group_open: bool,
}

pub fn autoroute_selected(s: &mut State) {
    if !matches!(s.ui.view, crate::shell::View::Board) || s.engine.is_none() || s.tools.active.is_some() {
        return;
    }
    let items: VecDeque<String> = s.shown_selection().iter().map(Kiid::to_string).collect();
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()) else { return };
    if items.is_empty() {
        return;
    }
    autoroute_card::close(s);
    let run = AutorouteRun { items, item: String::new(), anchors: VecDeque::new(), layer, mode: s.tools.router_mode.name(), routed: 0, failed: Vec::new(), group_open: false };
    autoroute_continue(s, run);
}

pub(super) fn autoroute_continue(s: &mut State, mut run: AutorouteRun) {
    loop {
        let Some(at) = run.anchors.pop_front() else {
            let Some(item) = run.items.pop_front() else { break };
            let Some(engine) = s.engine.as_ref() else { return };
            let answer = engine.query("board.route_selected_anchors", &json!({ "items": [item] })).unwrap_or(Value::Null);
            run.anchors = answer["anchors"].as_array().into_iter().flatten().filter_map(|anchor| Some(V2::new(i32::try_from(anchor["at"][0].as_i64()?).ok()?, i32::try_from(anchor["at"][1].as_i64()?).ok()?))).collect();
            run.item = item;
            continue;
        };
        let call = Call { command: "board.autoroute_selected".into(), args: json!({ "items": [run.item], "at": [at.x, at.y], "layer": run.layer, "mode": run.mode }) };
        if let Err(error) = s.engine_apply_with(call, run.group_open) {
            s.toast("Not done", error, false);
            return;
        }
        let routed_now = s.last_output["routed"].as_u64().unwrap_or(0);
        run.routed += routed_now;
        let failed: Vec<Value> = s.last_output["failed"].as_array().cloned().unwrap_or_default();
        run.group_open = routed_now > 0 && failed.is_empty();
        run.failed.extend(failed.iter().cloned());
        s.last_output = json!({ "routed": run.routed, "failed": run.failed });
        autoroute_card::report(s, run.routed, &run.failed);
        if !failed.is_empty() {
            let queue: VecDeque<V2> = failed.iter().filter_map(|entry| Some(V2::new(i32::try_from(entry["at"][0].as_i64()?).ok()?, i32::try_from(entry["at"][1].as_i64()?).ok()?))).collect();
            s.tools.select.cancel();
            s.set_selection(Default::default());
            s.tools.active = Some(Active::Route(Route { queue, looping: true, original_layer: Some(s.doc.active_layer), autoroute: Some(Box::new(run)), ..Route::default() }));
            advance(s);
            return;
        }
    }
    let (routed, failed) = (run.routed, run.failed.len());
    let text = match (routed, failed) {
        (0, 0) => "Nothing to route for the selection.".to_string(),
        (routed, 0) => format!("{routed} connections routed."),
        (routed, failed) => format!("{routed} connections routed, {failed} finished by hand."),
    };
    s.toast("Autoroute", text, false);
}

pub fn finish_by_hand(s: &mut State) {
    let queue: VecDeque<V2> = s.last_output["failed"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(V2::new(i32::try_from(entry["at"][0].as_i64()?).ok()?, i32::try_from(entry["at"][1].as_i64()?).ok()?)))
        .collect();
    hand_over(s, queue);
}

pub fn hand_over(s: &mut State, queue: VecDeque<V2>) {
    if queue.is_empty() {
        return;
    }
    s.tools.select.cancel();
    s.set_selection(Default::default());
    s.tools.active = Some(Active::Route(Route { queue, looping: true, original_layer: Some(s.doc.active_layer), ..Route::default() }));
    advance(s);
}

#[cfg(test)]
mod tests {
    use kelvin_engine::pcb::track::BoardTrack;

    use super::*;
    use crate::shell::open;

    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

    #[test]
    fn the_next_selected_item_is_autorouted_after_the_hand_over_of_a_failed_connection_ends() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(open::open(path, s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        let horizontal: Vec<Kiid> = {
            let board = s.engine.as_ref().unwrap().design().pcb();
            board
                .tracks
                .iter()
                .filter_map(|t| match t {
                    BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000 => Some(t.uuid),
                    _ => None,
                })
                .take(2)
                .collect()
        };
        assert_eq!(horizontal.len(), 2, "the board has two horizontal tracks");
        let ids: Vec<String> = horizontal.iter().map(Kiid::to_string).collect();
        s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": ids }) }).unwrap();
        let (first, second) = {
            let design = s.engine.as_ref().unwrap().design();
            let board = design.board.as_ref().map(|(_, board)| &**board).unwrap();
            let edges = design.connectivity().unwrap().unconnected_edges();
            let first = edges.first().expect("the deleted tracks left connections");
            let second = edges.iter().find(|edge| edge.source != first.source && edge.source != first.target && edge.target != first.source && edge.target != first.target).expect("a second connection on other pads");
            ((first.source_pos, board.item_uuid(first.source)), board.item_uuid(second.source))
        };
        let before = s.engine.as_ref().unwrap().design().pcb().tracks.len();
        let layer = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()).unwrap();
        let run = AutorouteRun { items: VecDeque::from([second.to_string()]), item: first.1.to_string(), anchors: VecDeque::new(), layer, mode: "walkaround", routed: 0, failed: Vec::new(), group_open: false };
        s.tools.active = Some(Active::Route(Route { queue: VecDeque::from([first.0]), looping: true, original_layer: Some(s.doc.active_layer), autoroute: Some(Box::new(run)), ..Route::default() }));
        advance(&mut s);
        assert!(matches!(&s.tools.active, Some(Active::Route(route)) if route.looping && route.routing), "the hand over of the failed connection waits for the hand");
        assert_eq!(s.engine.as_ref().unwrap().design().pcb().tracks.len(), before, "the next item is not routed before the hand over ends");
        super::super::cancel_current_item(&mut s);
        assert!(s.tools.active.is_none(), "the run is over when the last item is done");
        let after = s.engine.as_ref().unwrap().design().pcb().tracks.len();
        let routed = s.last_output["routed"].as_u64().unwrap();
        let failed = s.last_output["failed"].as_array().unwrap().len();
        assert!(routed + failed as u64 >= 1, "the next item was tried: {}", s.last_output);
        assert_eq!(routed > 0, after > before, "{}", s.last_output);
    }

    #[test]
    fn the_connections_that_a_run_autoroutes_without_a_failure_are_one_undo_step() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(open::open(path, s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        let horizontal: Vec<Kiid> = {
            let board = s.engine.as_ref().unwrap().design().pcb();
            board
                .tracks
                .iter()
                .filter_map(|t| match t {
                    BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000 => Some(t.uuid),
                    _ => None,
                })
                .take(2)
                .collect()
        };
        let ids: Vec<String> = horizontal.iter().map(Kiid::to_string).collect();
        s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": ids }) }).unwrap();
        let pads: Vec<Kiid> = {
            let design = s.engine.as_ref().unwrap().design();
            let board = design.board.as_ref().map(|(_, board)| &**board).unwrap();
            let edges = design.connectivity().unwrap().unconnected_edges();
            let first = edges.first().expect("the deleted tracks left connections");
            let second = edges.iter().find(|edge| edge.source != first.source && edge.source != first.target && edge.target != first.source && edge.target != first.target).expect("a second connection on other pads");
            vec![board.item_uuid(first.source), board.item_uuid(second.source)]
        };
        let before = s.engine.as_ref().unwrap().design().pcb().tracks.len();
        s.set_selection(pads.into_iter().collect());
        autoroute_selected(&mut s);
        assert!(s.tools.active.is_none(), "both connections routed without a hand over: {}", s.last_output);
        assert_eq!(s.last_output["routed"].as_u64(), Some(2), "{}", s.last_output);
        assert!(s.engine.as_ref().unwrap().design().pcb().tracks.len() > before);
        s.history_apply(false).unwrap();
        assert_eq!(s.engine.as_ref().unwrap().design().pcb().tracks.len(), before, "one undo takes the tracks of both connections back");
    }

    #[test]
    fn escape_in_the_hand_over_ends_the_whole_run() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(open::open(path, s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        let layer = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()).unwrap();
        let run = AutorouteRun { items: VecDeque::from(["aaaaaaaa-0000-4000-8000-000000000001".to_string()]), item: String::new(), anchors: VecDeque::new(), layer, mode: "walkaround", routed: 0, failed: Vec::new(), group_open: false };
        s.tools.active = Some(Active::Route(Route { queue: VecDeque::from([V2::new(0, 0)]), looping: true, autoroute: Some(Box::new(run)), ..Route::default() }));
        super::super::cancel(&mut s);
        assert!(s.tools.active.is_none());
    }
}
