use std::sync::Arc;
use std::time::Instant;

use kelvin_engine::core::Call;
use kelvin_engine::core::checks::DrcInput;
use serde_json::json;

use super::keymap::Action;
use super::plot_board_tests::board_copy;
use super::{State, find_bar, history, library_load};

const BUDGET_MS: f64 = 0.1;

struct Clock {
    rows: Vec<(String, f64)>,
}

impl Clock {
    fn on_the_frame<T>(&mut self, action: &str, work: impl FnOnce() -> T) -> T {
        let started = Instant::now();
        let result = work();
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        eprintln!("FRAME-BLOCK {action}: {ms:.3} ms");
        self.rows.push((action.to_owned(), ms));
        result
    }

    fn best_of<S>(&mut self, state: &mut S, runs: usize, action: &str, mut work: impl FnMut(&mut S), mut between: impl FnMut(&mut S)) {
        let mut times = Vec::new();
        for _ in 0..runs {
            let started = Instant::now();
            work(state);
            times.push(started.elapsed().as_secs_f64() * 1000.0);
            between(state);
        }
        let best = times.iter().copied().fold(f64::MAX, f64::min);
        eprintln!("FRAME-BLOCK {action}, best of {runs}: {best:.3} ms (all {times:.3?})");
        self.rows.push((format!("{action}, best of {runs}"), best));
    }

    fn over_budget(&self) -> Vec<String> {
        self.rows.iter().filter(|(_, ms)| *ms > BUDGET_MS).map(|(action, ms)| format!("{action}: {ms:.3} ms")).collect()
    }
}

fn move_first_footprint(s: &mut State, dx: i64) {
    let engine = s.engine.as_mut().unwrap();
    let footprint = engine.design().pcb().footprints[0].uuid.to_string();
    engine.apply_batch(&[Call { command: "item.move".into(), args: json!({ "ids": [footprint], "dx": dx }) }]).unwrap();
}

fn finish_save(s: &mut State, clock: &mut Clock, action: &str) {
    let started = Instant::now();
    let mut worst = 0.0_f64;
    while s.saving.is_some() {
        let call = Instant::now();
        s.take_saved();
        worst = worst.max(call.elapsed().as_secs_f64() * 1000.0);
        assert!(started.elapsed().as_secs() < 900, "the save did not end");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    eprintln!("FRAME-BLOCK {action}: {worst:.3} ms");
    clock.rows.push((action.to_owned(), worst));
}

#[test]
#[ignore = "opens the jetson board: run it by name"]
fn what_the_frame_thread_waits_for_on_the_jetson_board() {
    let mut clock = Clock { rows: Vec::new() };
    let project = crate::test_ref::demo("jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pro");
    let mut s = State::blank();
    s.open_for_test(std::path::Path::new(project));
    s.waker = Some(Arc::new(|| {}));
    s.first_frame = true;
    s.start_first_save_backup();
    s.engine.as_mut().unwrap().wait_for_first_save_backup();

    let first_footprint = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    let one = std::collections::HashSet::from([first_footprint]);
    clock.best_of(&mut s, 5, "selection: select one footprint (shared selection path)", |s| s.set_selection(one.clone()), |s| s.set_selection(Default::default()));
    s.set_selection(one.clone());
    clock.best_of(&mut s, 5, "selection: focus on it", |s| s.focus_on_selection(), |_| {});
    s.set_selection(Default::default());
    let every: std::collections::HashSet<_> = s.engine.as_ref().unwrap().design().pcb().footprints.iter().map(|footprint| footprint.uuid).collect();
    clock.best_of(&mut s, 3, "selection: select every footprint", |s| s.set_selection(every.clone()), |s| s.set_selection(Default::default()));
    s.set_selection(every.clone());
    clock.on_the_frame("selection: clear every footprint", || s.set_selection(Default::default()));
    clock.on_the_frame("find: open the bar", || find_bar::open(&mut s));
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("R1");
    clock.on_the_frame("find: first Find Next (the search starts)", || find_bar::search(&mut s, true));
    let started = Instant::now();
    loop {
        let call = Instant::now();
        let taken = find_bar::poll(&mut s);
        if taken {
            let ms = call.elapsed().as_secs_f64() * 1000.0;
            eprintln!("FRAME-BLOCK find: the frame that takes the result: {ms:.3} ms");
            clock.rows.push(("find: the frame that takes the result".to_owned(), ms));
            break;
        }
        assert!(started.elapsed().as_secs() < 60, "the search did not end");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    clock.best_of(&mut s, 5, "find: Find Next again", |s| find_bar::search(s, true), |_| {});
    clock.best_of(&mut s, 5, "find: Find Previous", |s| find_bar::search(s, false), |_| {});

    move_first_footprint(&mut s, 1_270_000);
    clock.on_the_frame("save: Ctrl+S after one move", || s.save());
    finish_save(&mut s, &mut clock, "save: the frame that takes the finished write");

    let (mut starts, mut finishes) = (Vec::new(), Vec::new());
    for _ in 0..5 {
        move_first_footprint(&mut s, 1_270_000);
        let mut one = Clock { rows: Vec::new() };
        one.on_the_frame("save", || s.save());
        starts.push(one.rows[0].1);
        finish_save(&mut s, &mut one, "finish");
        finishes.push(one.rows[1].1);
    }
    let mut spawns = Vec::new();
    for _ in 0..50 {
        let started = Instant::now();
        let handle = std::thread::Builder::new().name("kelvin-probe".into()).spawn(|| {}).unwrap();
        spawns.push(started.elapsed().as_secs_f64() * 1000.0);
        handle.join().unwrap();
    }
    eprintln!("FLOOR spawn a thread, best of fifty: {:.3} ms", spawns.iter().copied().fold(f64::MAX, f64::min));
    let best = |times: &[f64]| times.iter().copied().fold(f64::MAX, f64::min);
    eprintln!("FRAME-BLOCK save: Ctrl+S, best of five: {:.3} ms (all {starts:.3?})", best(&starts));
    eprintln!("FRAME-BLOCK save: the frame that takes the write, best of five: {:.3} ms (all {finishes:.3?})", best(&finishes));
    clock.rows.push(("save: Ctrl+S, best of five".to_owned(), best(&starts)));
    clock.rows.push(("save: the frame that takes the write, best of five".to_owned(), best(&finishes)));

    move_first_footprint(&mut s, 1_270_000);
    clock.on_the_frame("autosave: first frame after an edit", || s.autosave_tick(0.0));
    clock.on_the_frame("autosave: frame when it falls due", || s.autosave_tick(1.0e9));
    s.finish_autosave_for_test();

    let revision = s.engine.as_ref().unwrap().revision();
    let (engine, sheets) = (s.engine.as_ref().unwrap(), s.sheets.as_ref().unwrap());
    let schematic = engine.design().schematic.as_ref().unwrap();
    let mut next = revision + 1_000_000;
    clock.best_of(&mut next, 5, "schematic hover: the first move after an edit (every move before)", |next| drop(sheets.dangling_at(*next, schematic)), |next| *next += 1);
    clock.on_the_frame("schematic hover: every later move", || sheets.dangling_at(next - 1, schematic));

    let mut inputs = Vec::new();
    clock.best_of(&mut s, 5, "checks: the copy of the board for the check or its report", |s| inputs.push(DrcInput::new(s.engine.as_ref().unwrap())), |_| {});
    drop(inputs);
    s.checks.refill_zones = false;
    clock.on_the_frame("checks: Run DRC, the frame of the key", || s.run_drc());
    let checking = Instant::now();
    let mut worst = 0.0_f64;
    while s.checks.running.is_some() {
        let call = Instant::now();
        s.take_check(&mut rune::Tx::default());
        worst = worst.max(call.elapsed().as_secs_f64() * 1000.0);
        assert!(checking.elapsed().as_secs() < 1800, "the check did not end");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    eprintln!("FRAME-BLOCK checks: the frame that takes the result: {worst:.3} ms (the check took {:.1} s)", checking.elapsed().as_secs_f64());
    clock.rows.push(("checks: the frame that takes the result".to_owned(), worst));

    clock.on_the_frame("zone fill: the key B (the fill runs beside the frame)", || s.fill_all_zones());
    let filling = Instant::now();
    loop {
        let call = Instant::now();
        let taken = s.take_zone_fill();
        if taken {
            let ms = call.elapsed().as_secs_f64() * 1000.0;
            eprintln!("FRAME-BLOCK zone fill: the frame that takes the fills: {ms:.3} ms (the fill took {:.1} s)", filling.elapsed().as_secs_f64());
            clock.rows.push(("zone fill: the frame that takes the fills".to_owned(), ms));
            break;
        }
        assert!(filling.elapsed().as_secs() < 1800, "the fill did not end");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let mut worst = 0.0_f64;
    let merging = Instant::now();
    while s.engine.is_none() {
        let call = Instant::now();
        s.hand_shown_board_over();
        worst = worst.max(call.elapsed().as_secs_f64() * 1000.0);
        if s.engine_running() {
            std::thread::sleep(std::time::Duration::from_millis(2));
            continue;
        }
        let call = Instant::now();
        s.take_engine_back();
        worst = worst.max(call.elapsed().as_secs_f64() * 1000.0);
        assert!(merging.elapsed().as_secs() < 900, "the fills were not applied");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    eprintln!("FRAME-BLOCK zone fill: the frames while the engine merges the fills (worst): {worst:.3} ms (the merge took {:.1} s)", merging.elapsed().as_secs_f64());
    clock.rows.push(("zone fill: the frames while the engine merges the fills".to_owned(), worst));
    clock.on_the_frame("zone fill: the frame that applies the fills", || s.finish_edit());

    clock.on_the_frame("history: entries of the bar for one frame", || history::view(&s).is_some());
    clock.on_the_frame("history: scrub back one entry", || s.scrub_to(0));

    clock.on_the_frame("libraries: start loading the footprint libraries", || library_load::start(&mut s, library_load::Then::Chooser));
    s.finish_library_load();

    let over = clock.over_budget();
    assert!(over.is_empty(), "frames held for more than {BUDGET_MS} ms:\n{}", over.join("\n"));
}

#[test]
fn a_second_find_next_for_the_same_text_runs_no_command_and_an_edit_asks_again() {
    let (directory, mut s) = board_copy("pf-ux-find");
    s.run(Action::Find);
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("R1");
    s.run(Action::FindNext);
    assert!(!s.last_output.is_null(), "the first search runs the command");
    s.last_output = serde_json::Value::Null;
    s.run(Action::FindNext);
    assert!(s.last_output.is_null(), "the hit list of the first search was kept");
    s.run(Action::FindPrevious);
    assert!(s.last_output.is_null(), "Find Previous steps in the same list");
    move_first_footprint(&mut s, 1_270_000);
    s.run(Action::FindNext);
    assert!(!s.last_output.is_null(), "an edit of the board asks again");
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("C1");
    s.last_output = serde_json::Value::Null;
    s.run(Action::FindNext);
    assert!(!s.last_output.is_null(), "another text asks again");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_history_bar_builds_its_list_once_for_each_state_of_the_history() {
    let (directory, mut s) = board_copy("pf-ux-history");
    move_first_footprint(&mut s, 1_270_000);
    let before = history::built();
    for _ in 0..5 {
        assert!(history::view(&s).is_some());
    }
    assert_eq!(history::built() - before, 1, "five views of one state");
    move_first_footprint(&mut s, 1_270_000);
    history::view(&s);
    history::view(&s);
    assert_eq!(history::built() - before, 2, "an edit makes one more");
    s.scrub_to(0);
    history::view(&s);
    assert_eq!(history::built() - before, 3, "so does a step back");
    let _ = std::fs::remove_dir_all(&directory);
}

fn beside(s: &mut State) {
    s.waker = Some(Arc::new(|| {}));
    s.first_frame = true;
}

fn poll_until(s: &mut State, until: impl Fn(&State) -> bool) {
    let started = Instant::now();
    while !until(s) {
        find_bar::poll(s);
        assert!(started.elapsed().as_secs() < 30, "the search did not end");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn a_search_runs_beside_the_frame_and_an_outdated_result_is_dropped() {
    let (directory, mut s) = board_copy("pf-ux-find-beside");
    beside(&mut s);
    s.run(Action::Find);
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("R1");
    let (_, touches) = kelvin_engine::frame_guard::watching(|| find_bar::search(&mut s, true));
    assert!(touches.is_empty(), "the frame ran {touches:?}");
    assert!(s.selected.is_empty(), "nothing is selected before the result comes");
    poll_until(&mut s, |s| !s.selected.is_empty());
    assert!(matches!(s.find_bar.as_ref().unwrap().status, find_bar::Status::Found { .. }));

    std::sync::Arc::make_mut(&mut s.selected).clear();
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("C1");
    find_bar::search(&mut s, true);
    move_first_footprint(&mut s, 1_270_000);
    let started = Instant::now();
    while started.elapsed().as_millis() < 1500 {
        find_bar::poll(&mut s);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(s.selected.is_empty(), "the result of a search that the edit outdated is dropped");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_click_on_the_board_leaves_the_sheet_highlight_for_when_the_sheet_is_shown() {
    let (directory, mut s) = board_copy("pf-ux-emphasis");
    s.set_view(super::View::Board);
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    s.set_selection(std::collections::HashSet::from([footprint]));
    assert!(s.sheets.as_ref().unwrap().emphasis_stale, "the hidden sheet was not repainted");
    assert!(!s.catch_up_sheet_emphasis(), "nor is it while the board stays");
    s.set_view(super::View::Schematic);
    s.catch_up_sheet_emphasis();
    assert!(!s.sheets.as_ref().unwrap().emphasis_stale, "showing the sheet repaints it");
    let _ = std::fs::remove_dir_all(&directory);
}
