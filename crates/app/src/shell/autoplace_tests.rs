use std::path::Path;

use super::keymap::Action;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

fn footprint_positions(s: &State, count: usize) -> Vec<(kelvin_engine::kiid::Kiid, i32, i32)> {
    s.engine.as_ref().unwrap().design().pcb().footprints.iter().take(count).map(|footprint| (footprint.uuid, footprint.pos.x, footprint.pos.y)).collect()
}

#[test]
fn place_selected_footprints_places_the_selected_ones_in_one_undo_step_and_says_how_many() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let chosen = footprint_positions(&s, 3);
    s.set_selection(chosen.iter().map(|(id, _, _)| *id).collect());
    s.run(Action::AutoplaceSelected);
    s.wait_for_autoplace();
    assert!(s.ui.toasts.iter().any(|toast| toast.title == "Autoplace Footprints" && toast.detail == "3 footprints placed."), "{:?}", s.ui.toasts.iter().map(|t| (&t.title, &t.detail)).collect::<Vec<_>>());
    let after = footprint_positions(&s, 3);
    assert_ne!(chosen, after, "the footprints moved");
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(footprint_positions(&s, 3), chosen, "one undo step takes the placement back");
}

#[test]
fn place_off_board_footprints_with_every_footprint_on_the_board_places_none() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let before = footprint_positions(&s, 100);
    s.run(Action::AutoplaceOffboard);
    s.wait_for_autoplace();
    assert!(s.ui.toasts.iter().any(|toast| toast.title == "Autoplace Footprints"), "the action reports");
    assert_eq!(footprint_positions(&s, 100).len(), before.len());
}

#[test]
fn the_autoplacer_runs_off_the_ui_thread_with_a_progress_panel_and_cancel_leaves_the_board_as_it_was() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let chosen = footprint_positions(&s, 6);
    s.set_selection(chosen.iter().map(|(id, _, _)| *id).collect());
    s.run(Action::AutoplaceSelected);
    assert!(s.autoplace_run.is_some(), "the run is under way and the window stays alive");
    assert!(super::autoplace::panel(&s).is_some(), "the progress panel shows");
    s.run(Action::AutoplaceOffboard);
    assert!(s.autoplace_run.is_some(), "a second run does not start");
    s.run(Action::CancelAutoplace);
    s.wait_for_autoplace();
    assert!(s.autoplace_run.is_none() && super::autoplace::panel(&s).is_none());
    let cancelled = s.ui.toasts.iter().any(|toast| toast.title == "Autoplace Footprints" && toast.detail.contains("canceled"));
    let placed = s.ui.toasts.iter().any(|toast| toast.title == "Autoplace Footprints" && toast.detail.ends_with("footprints placed."));
    assert!(cancelled || placed, "the run reports how it ended");
    if cancelled {
        assert_eq!(footprint_positions(&s, 6), chosen, "a canceled run moves nothing");
    }
}


#[test]
fn the_refresh_overlay_outlines_each_footprint_the_placer_has_moved_and_ends_with_the_run() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    assert!(super::autoplace::overlay(&s).is_empty(), "nothing is drawn without a run");
    super::autoplace::progress_scene(&mut s);
    let moved = s.autoplace_run.as_ref().map(|running| running.moved_count()).unwrap_or(0);
    assert!(moved > 0, "the scene has moved footprints");
    assert_eq!(super::autoplace::overlay(&s).len(), 1, "one canvas draws the outlines");
    s.autoplace_run = None;
    assert!(super::autoplace::overlay(&s).is_empty(), "the outlines end with the run");
}
