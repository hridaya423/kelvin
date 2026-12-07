use std::collections::VecDeque;
use std::sync::Arc;

use kelvin_engine::core::Call;
use kelvin_engine::core::job::Job;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use serde_json::{Value, json};

use super::super::Active;
use super::super::autoroute_card;
use super::super::super::State;
use super::super::super::engine_away::Preview;
use super::{Route, advance};

pub fn autoroute_selected(s: &mut State) {
    if !matches!(s.ui.view, crate::shell::View::Board) || s.engine.is_none() || s.tools.active.is_some() || s.tools.autoroute_job.is_some() {
        return;
    }
    let items: Vec<String> = s.shown_selection().iter().map(Kiid::to_string).collect();
    if items.is_empty() {
        return;
    }
    autoroute_card::close(s);
    let job = Arc::new(Job::default());
    if let Some(engine) = s.engine.as_mut() {
        engine.set_job(Some(job.clone()));
    }
    s.tools.autoroute_job = Some(job);
    s.last_output = Value::Null;
    s.engine_send(Call { command: "board.autoroute".into(), args: json!({ "items": items }) }, Preview::None, finished);
}

pub fn stop(s: &mut State) -> bool {
    let Some(job) = s.tools.autoroute_job.as_ref() else { return false };
    job.cancel();
    true
}

fn finished(s: &mut State) {
    s.tools.autoroute_job = None;
    if let Some(engine) = s.engine.as_mut() {
        engine.set_job(None);
    }
    let output = std::mem::take(&mut s.last_output);
    let routed = output["routed"].as_u64().unwrap_or(0);
    let failed: Vec<Value> = output["failed"].as_array().cloned().unwrap_or_default();
    s.last_output = json!({ "routed": routed, "failed": failed });
    autoroute_card::report(s, routed, &failed);
    if output["cancelled"].as_bool().unwrap_or(false) {
        s.toast("Autoroute", format!("Stopped: {routed} connections routed."), false);
        return;
    }
    if !failed.is_empty() {
        let queue: VecDeque<V2> = failed.iter().filter_map(|entry| Some(V2::new(i32::try_from(entry["at"][0].as_i64()?).ok()?, i32::try_from(entry["at"][1].as_i64()?).ok()?))).collect();
        hand_over(s, queue);
        return;
    }
    let text = match routed {
        0 => "Nothing to route for the selection.".to_string(),
        routed => format!("{routed} connections routed."),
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

    fn pic_path() -> &'static str {
        crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
    }

    #[test]
    fn the_connections_that_a_run_autoroutes_without_a_failure_are_one_undo_step() {
        let path = std::path::Path::new(pic_path());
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
    fn stop_cancels_the_job_of_a_running_autoroute_and_does_nothing_without_one() {
        let mut s = State::blank();
        assert!(!stop(&mut s));
        let job = Arc::new(Job::default());
        s.tools.autoroute_job = Some(job.clone());
        assert!(stop(&mut s));
        assert!(job.cancelled());
    }
}
