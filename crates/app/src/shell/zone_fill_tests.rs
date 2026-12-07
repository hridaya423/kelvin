use std::sync::Arc;
use std::time::Instant;

use kelvin_engine::core::Call;
use serde_json::json;

use super::keymap::Action;
use super::plot_board_tests::board_copy;
use super::State;

fn unfill(s: &mut State) {
    s.engine.as_mut().unwrap().apply_batch(&[Call { command: "zone.unfill".into(), args: json!({}) }]).unwrap();
}

fn zones(s: &State) -> Vec<kelvin_engine::pcb::zone::Zone> {
    s.engine.as_ref().unwrap().design().pcb().zones.iter().map(|zone| kelvin_engine::pcb::zone::Zone::clone(zone)).collect()
}

fn settle(s: &mut State) {
    s.finish_zone_fill_for_test();
    s.finish_edit();
    s.finish_board_rebuild();
}

fn said(s: &State, needle: &str) -> bool {
    s.ui.toasts.iter().any(|toast| toast.title.contains(needle) || toast.detail.contains(needle))
}

#[test]
fn the_zones_are_filled_beside_the_frame_with_the_fills_of_the_blocking_command_and_the_editor_stays_usable() {
    let (blocking_dir, mut blocking) = board_copy("pf-ux-fill-blocking");
    unfill(&mut blocking);
    blocking.engine.as_mut().unwrap().apply_batch(&[Call { command: "zone.fill".into(), args: json!({}) }]).unwrap();
    let wanted = zones(&blocking);
    assert!(wanted.iter().any(|zone| zone.fills.values().any(|fill| !fill.outlines.is_empty())), "the board has zones that fill");

    let (directory, mut s) = board_copy("pf-ux-fill-beside");
    unfill(&mut s);
    assert_ne!(zones(&s), wanted, "the zones start unfilled");
    s.waker = Some(Arc::new(|| {}));
    let started = Instant::now();
    s.fill_all_zones();
    let frame = started.elapsed();
    assert!(s.checks.fill.is_some() && s.engine.is_some(), "the fill runs beside the frame and the editor keeps its engine");
    assert!(frame.as_millis() < 50, "the key returns at once: {frame:?}");
    let jobs = s.background_jobs.jobs();
    assert!(jobs.len() == 1 && jobs[0].name == "Fill all zones" && jobs[0].cancellable, "the status bar lists the fill with a cancel: {jobs:?}");
    s.fill_all_zones();
    assert!(said(&s, "being filled already"), "a second key says so");
    settle(&mut s);
    assert!(s.background_jobs.jobs().is_empty(), "the job ends with the fill");
    assert_eq!(zones(&s), wanted, "zone for zone, the fills equal those of the blocking command");
    let _ = std::fs::remove_dir_all(&directory);
    let _ = std::fs::remove_dir_all(&blocking_dir);
}

#[test]
fn a_canceled_fill_leaves_the_zones_as_they_were_and_an_edit_during_the_fill_drops_its_result_with_a_message() {
    let (directory, mut s) = board_copy("pf-ux-fill-cancel");
    unfill(&mut s);
    let before = zones(&s);
    s.waker = Some(Arc::new(|| {}));
    s.fill_all_zones();
    s.run(Action::CancelCheck);
    settle(&mut s);
    assert_eq!(zones(&s), before, "the zones keep their state");
    assert!(said(&s, "Canceled"), "the toast says the fill was canceled");

    s.fill_all_zones();
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid.to_string();
    s.engine.as_mut().unwrap().apply_batch(&[Call { command: "item.move".into(), args: json!({ "ids": [footprint], "dx": 1_270_000 }) }]).unwrap();
    settle(&mut s);
    assert!(said(&s, "so the new fills were not kept"), "the toast says the board changed");
    assert!(zones(&s).iter().all(|zone| zone.fills.values().all(|fill| fill.outlines.is_empty())), "no stale fill landed");
    let _ = std::fs::remove_dir_all(&directory);
}
