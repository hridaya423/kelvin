use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use kelvin_engine::core::{Autorouted, Call};
use kelvin_engine::core::job::Job;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use serde_json::{Value, json};

use super::super::Active;
use super::super::autoroute_card;
use super::super::super::State;
use super::{Route, advance};

const ROUTER_STACK: usize = 8 << 20;

pub struct AutorouteRun {
    pub(in crate::shell::tools) job: Arc<Job>,
    items: Vec<Kiid>,
    shove: bool,
    result: Receiver<Result<Autorouted, String>>,
}

impl AutorouteRun {
    pub(super) fn shown(job: Arc<Job>) -> AutorouteRun {
        let (send, result) = channel();
        std::mem::forget(send);
        AutorouteRun { job, items: Vec::new(), shove: false, result }
    }
}

pub fn autoroute_selected(s: &mut State) {
    if s.tools.active.is_some() {
        return;
    }
    let selected = s.shown_selection();
    start(s, &selected, false);
}

pub fn route_again(s: &mut State, items: Vec<Kiid>, shove: bool) {
    if matches!(s.tools.active, Some(Active::Route(_))) {
        super::super::cancel(s);
    }
    if s.tools.active.is_some() {
        return s.toast("Autoroute", "Finish the current tool, then route again.", false);
    }
    start(s, &items, shove);
}

fn arguments(items: &[Kiid], shove: bool) -> Value {
    let mut args = json!({ "items": items.iter().map(Kiid::to_string).collect::<Vec<_>>() });
    if shove {
        args["shove"] = Value::Bool(true);
    }
    args
}

fn start(s: &mut State, selected: &[Kiid], shove: bool) {
    if !matches!(s.ui.view, crate::shell::View::Board) || s.tools.autoroute_run.is_some() {
        return;
    }
    let Some(items) = s.engine.as_ref().map(|engine| engine.routable_items(selected)).filter(|items| !items.is_empty()) else { return };
    autoroute_card::close(s);
    s.last_output = Value::Null;
    let args = arguments(&items, shove);
    if s.waker.is_none() {
        return apply(s, Call { command: "board.autoroute".into(), args }, items, shove);
    }
    let input = match s.engine.as_ref().map(|engine| engine.autoroute_input(&args)) {
        Some(Ok(input)) => input,
        Some(Err(error)) => return s.toast("Not done", error.to_string(), false),
        None => return,
    };
    let job = Arc::new(Job::default());
    let (send, result) = channel();
    let (running, waker) = (job.clone(), s.waker.clone());
    let started = std::thread::Builder::new().name("kelvin-autoroute".into()).stack_size(ROUTER_STACK).spawn(move || {
        let _ = send.send(input.run(&running).map_err(|error| error.to_string()));
        if let Some(waker) = waker {
            waker();
        }
    });
    match started {
        Ok(_) => s.tools.autoroute_run = Some(AutorouteRun { job, items, shove, result }),
        Err(error) => s.toast("Not done", error.to_string(), false),
    }
}

pub fn stop(s: &mut State) -> bool {
    let Some(run) = s.tools.autoroute_run.as_ref() else { return false };
    run.job.cancel();
    true
}

pub fn forget(s: &mut State) {
    autoroute_card::close(s);
    if let Some(run) = s.tools.autoroute_run.take() {
        run.job.cancel();
    }
}

pub fn take(s: &mut State) -> bool {
    if s.away.is_some() || s.tools.active.is_some() || !s.tools.select.at_rest() || s.engine.as_ref().is_none_or(|engine| engine.drafting()) {
        return false;
    }
    let Some(run) = &s.tools.autoroute_run else { return false };
    let (items, shove) = (run.items.clone(), run.shove);
    let done = match run.result.try_recv() {
        Ok(done) => done,
        Err(TryRecvError::Empty) => return false,
        Err(TryRecvError::Disconnected) => Err("The autoroute stopped before it finished.".to_string()),
    };
    s.tools.autoroute_run = None;
    match done {
        Ok(done) => {
            if s.engine.as_mut().is_some_and(|engine| engine.hand_over_autorouted(done)) {
                apply(s, Call { command: "board.merge_autorouted".into(), args: json!({}) }, items, shove);
            } else {
                s.toast("Autoroute", "The board changed while it routed, so the routes were not kept. Run it again.", false);
            }
        }
        Err(error) => s.toast("Not done", error, false),
    }
    true
}

fn apply(s: &mut State, call: Call, items: Vec<Kiid>, shove: bool) {
    match s.engine_apply(call) {
        Ok(_) => finished(s, items, shove),
        Err(error) => s.toast("Not done", error, false),
    }
}

fn finished(s: &mut State, items: Vec<Kiid>, shove: bool) {
    let output = std::mem::take(&mut s.last_output);
    let routed = output["routed"].as_u64().unwrap_or(0);
    let failed: Vec<Value> = output["failed"].as_array().cloned().unwrap_or_default();
    s.last_output = json!({ "routed": routed, "failed": failed });
    autoroute_card::report(s, routed, &failed);
    autoroute_card::offer_again(s, items, shove);
    if output["cancelled"].as_bool().unwrap_or(false) {
        s.toast("Autoroute", format!("Stopped: {routed} connections routed."), false);
        return;
    }
    if !failed.is_empty() {
        let queue: VecDeque<V2> = failed.iter().filter_map(|entry| Some(V2::new(i32::try_from(entry["at"][0].as_i64()?).ok()?, i32::try_from(entry["at"][1].as_i64()?).ok()?))).collect();
        if s.ui.view == crate::shell::View::Board {
            hand_over(s, queue);
        }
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
    fn only_a_run_that_may_move_tracks_asks_for_shove() {
        let items = [Kiid::default()];
        assert_eq!(arguments(&items, false), json!({ "items": [items[0].to_string()] }));
        assert_eq!(arguments(&items, true), json!({ "items": [items[0].to_string()], "shove": true }));
    }

    #[test]
    fn a_result_for_a_board_that_changed_while_it_routed_is_not_kept() {
        let (mut s, pad) = one_open_connection();
        s.set_selection(std::iter::once(pad).collect());
        autoroute_selected(&mut s);
        let drawing = s.engine.as_ref().unwrap().design().pcb().drawings[0].uuid();
        s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [drawing.to_string()] }) }).unwrap();
        let tracks = s.engine.as_ref().unwrap().design().pcb().tracks.len();
        wait(&mut s);
        assert_eq!(s.engine.as_ref().unwrap().design().pcb().tracks.len(), tracks);
        assert!(s.tools.active.is_none() && s.last_output.get("routed").is_none(), "{}", s.last_output);
    }

    #[test]
    fn leaving_the_project_stops_the_run_and_takes_no_result_of_it() {
        let (mut s, pad) = one_open_connection();
        s.set_selection(std::iter::once(pad).collect());
        autoroute_selected(&mut s);
        let job = s.tools.autoroute_run.as_ref().unwrap().job.clone();
        s.forget_work_beside_the_frame();
        assert!(job.cancelled());
        assert!(s.tools.autoroute_run.is_none() && !take(&mut s));
    }

    #[test]
    fn stop_cancels_the_job_of_a_running_autoroute_and_does_nothing_without_one() {
        let mut s = State::blank();
        assert!(!stop(&mut s));
        let job = Arc::new(Job::default());
        s.tools.autoroute_run = Some(AutorouteRun::shown(job.clone()));
        assert!(stop(&mut s));
        assert!(job.cancelled());
    }

    #[test]
    fn frames_run_under_16_ms_and_esc_stops_while_an_autoroute_routes_beside_them() {
        let (mut rt, _) = crate::shell::right_drag_tests::board();
        let mut tracks = 0;
        rt.update(|s: &mut State, _| {
            s.first_frame = true;
            s.waker = Some(Arc::new(|| {}));
            let ids: Vec<String> = s.engine.as_ref().unwrap().design().pcb().tracks.iter().map(|track| track.uuid().to_string()).collect();
            s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": ids }) }).unwrap();
            let footprints = s.engine.as_ref().unwrap().design().pcb().footprints.iter().map(|footprint| footprint.uuid).collect();
            s.set_selection(footprints);
        });
        let began = std::time::Instant::now();
        for frame in 0.. {
            rt.frame(1.0 / 120.0);
            if frame >= 120 && rt.state.away.is_none() && rt.state.engine.is_some() {
                break;
            }
            assert!(began.elapsed() < std::time::Duration::from_secs(60), "the engine comes back after the delete");
        }
        rt.update(|s: &mut State, _| {
            tracks = s.engine.as_ref().unwrap().design().pcb().tracks.len();
            autoroute_selected(s);
        });
        let s = &rt.state;
        let job = s.tools.autoroute_run.as_ref().unwrap_or_else(|| panic!("the run started: engine {} away {} tool {} selected {}", s.engine.is_some(), s.away.is_some(), s.tools.active.is_some(), s.shown_selection().len())).job.clone();
        let mut times = Vec::new();
        for _ in 0..40 {
            let began = std::time::Instant::now();
            rt.frame(1.0 / 120.0);
            times.push(began.elapsed());
        }
        assert!(rt.state.tools.autoroute_run.is_some(), "the run lasts longer than the frames measured");
        assert!(rt.state.away.is_none() && rt.state.engine.is_some(), "the engine stays with the frame");
        times.sort();
        assert!(times[times.len() - 2] < std::time::Duration::from_millis(16), "{times:?}");
        rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
        rt.frame(1.0 / 120.0);
        assert!(job.cancelled(), "Esc reaches the app while it routes");
        let began = std::time::Instant::now();
        while rt.state.tools.autoroute_run.is_some() {
            assert!(began.elapsed() < std::time::Duration::from_secs(60), "the cancelled run ends");
            std::thread::sleep(std::time::Duration::from_millis(5));
            rt.frame(1.0 / 120.0);
        }
        let (done, total) = job.progress();
        assert!(total == 0 || done < total, "stopped early: {done} of {total}");
        assert!(rt.state.engine.as_ref().unwrap().design().pcb().tracks.len() >= tracks);
    }

    fn one_open_connection() -> (State, Kiid) {
        let mut s = State::blank();
        s.install(open::open(std::path::Path::new(pic_path()), s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        let track = s
            .engine
            .as_ref()
            .unwrap()
            .design()
            .pcb()
            .tracks
            .iter()
            .find_map(|t| match t {
                BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000 => Some(t.uuid),
                _ => None,
            })
            .unwrap();
        s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [track.to_string()] }) }).unwrap();
        let design = s.engine.as_ref().unwrap().design();
        let pad = design.pcb().item_uuid(design.connectivity().unwrap().unconnected_edges()[0].source);
        s.waker = Some(Arc::new(|| {}));
        (s, pad)
    }

    fn wait(s: &mut State) {
        let began = std::time::Instant::now();
        while s.tools.autoroute_run.is_some() {
            take(s);
            assert!(began.elapsed() < std::time::Duration::from_secs(120), "the run ends");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    #[test]
    fn a_run_that_ends_while_another_view_shows_starts_no_router_there() {
        let (mut s, pad) = one_open_connection();
        s.set_selection(std::iter::once(pad).collect());
        autoroute_selected(&mut s);
        assert!(s.tools.autoroute_run.is_some());
        s.set_view(crate::shell::View::Schematic);
        wait(&mut s);
        assert!(s.tools.active.is_none(), "{}", s.last_output);
    }

    #[test]
    fn a_graphic_in_the_selection_does_not_stop_the_autoroute() {
        let (mut s, pad) = one_open_connection();
        let graphic = {
            let board = s.engine.as_ref().unwrap().design().pcb();
            board.drawings.iter().map(|drawing| drawing.uuid()).next().expect("the board has a drawing")
        };
        s.set_selection([pad, graphic].into_iter().collect());
        assert_eq!(s.shown_selection().len(), 2);
        autoroute_selected(&mut s);
        assert!(s.tools.autoroute_run.is_some(), "the run started");
        wait(&mut s);
    }
}
