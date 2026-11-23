use super::keymap::Action;
use super::stage;
use super::tools::Active;
use super::{BOARD, State, View};

fn board_state() -> State {
    let mut s = State::blank();
    s.ui.view = View::Board;
    s.canvases[BOARD].set_viewport([1000.0, 800.0]);
    s
}

#[test]
fn automatic_panning_moves_the_view_while_a_tool_holds_the_pointer_at_the_edge_and_stops_with_the_tool() {
    let mut s = board_state();
    s.ui.common.input_auto_pan = true;
    s.tools.active = Some(Active::Delete);
    let before = s.canvases[BOARD].world_at([500.0, 400.0]);
    stage::auto_pan(&mut s, BOARD, [1000.0, 400.0]);
    assert!(s.canvases[BOARD].step(0.0), "the first frame pans");
    assert!(s.canvases[BOARD].step(0.008), "the next frame pans again");
    let after = s.canvases[BOARD].world_at([500.0, 400.0]);
    assert!(after[0] > before[0] && after[1] == before[1], "the view pans to the right only: {before:?} {after:?}");

    s.tools.active = None;
    stage::stop_idle_auto_pan(&mut s);
    assert!(!s.canvases[BOARD].step(0.016), "without a tool the view stays");

    s.tools.active = Some(Active::Delete);
    s.ui.common.input_auto_pan = false;
    stage::auto_pan(&mut s, BOARD, [1000.0, 400.0]);
    assert!(!s.canvases[BOARD].step(0.02), "the setting off pans nothing");
}

#[test]
fn zoom_in_keeps_the_point_under_the_pointer_and_with_the_center_on_zoom_setting_moves_it_to_the_middle() {
    let mut s = board_state();
    let pointer = [200.0, 150.0];
    s.ui.pointer = Some([200.0, 150.0]);
    let under = s.canvases[BOARD].world_at(pointer);
    s.ui.common.input_center_on_zoom = false;
    s.run(Action::ZoomIn);
    let (center, points_per_nm) = s.canvases[BOARD].destination();
    let mid = [center[0] + (pointer[0] - 500.0) / points_per_nm, center[1] + (pointer[1] - 400.0) / points_per_nm];
    assert!((mid[0] - under[0]).abs() < 1.0 && (mid[1] - under[1]).abs() < 1.0, "the point under the pointer stays: {mid:?} {under:?}");
    assert_eq!(s.pointer_warp, None, "the pointer stays where it is");

    let mut s = board_state();
    s.ui.pointer = Some([200.0, 150.0]);
    s.ui.common.input_center_on_zoom = true;
    s.run(Action::ZoomIn);
    let (center, _) = s.canvases[BOARD].destination();
    assert!((center[0] - under[0]).abs() < 1.0 && (center[1] - under[1]).abs() < 1.0, "the view centres on the point: {center:?} {under:?}");
    let [width, height] = s.canvases[BOARD].viewport();
    assert_eq!(s.pointer_warp, Some([width as f32 / 2.0, height as f32 / 2.0]), "and the pointer goes to the middle of the canvas");
    assert_eq!(s.ui.pointer, s.pointer_warp);
    s.ui.pointer = Some([200.0, 150.0]);
    s.ui.pointer_window = Some([260.0, 190.0]);
    s.run(Action::ZoomOut);
    assert_eq!(s.pointer_warp, Some([width as f32 / 2.0 + 60.0, height as f32 / 2.0 + 40.0]), "the warp is in window points: the canvas stands at an offset from the window");
}
