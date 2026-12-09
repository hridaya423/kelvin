use super::right_drag_tests::{board};use super::{BOARD, State};


fn scale(rt: &mut rune::Runtime<State>) -> f64 {
    let mut scale = 0.0;
    rt.update(|s: &mut State, _| scale = s.canvases[BOARD].points_per_nm);
    scale
}





#[test]
fn the_wheel_zooms_by_the_step_of_the_zoom_speed_setting_and_accelerates_a_second_notch() {
    let (mut rt, at) = board();
    rt.update(|s: &mut State, _| {
        s.ui.common.input_zoom_speed_auto = false;
        s.ui.common.input_zoom_acceleration = false;
        s.ui.common.input_zoom_speed = 4;
    });
    let before = scale(&mut rt);
    rt.wheel_event(rune::WheelEvent::new(0.0, 10.0).at(at.0, at.1));
    rt.frame(1.0 / 60.0);
    let ratio = scale(&mut rt) / before;
    assert!((ratio - 1.12).abs() < 1e-6, "ten points are rotation 30, 30 times 0.004 is a step of 0.12: {ratio}");

    rt.update(|s: &mut State, _| s.ui.common.input_zoom_acceleration = true);
    rt.frame(0.6);
    let before = scale(&mut rt);
    rt.wheel_event(rune::WheelEvent::new(0.0, 10.0).at(at.0, at.1));
    rt.frame(0.0);
    let first = scale(&mut rt) / before;
    rt.wheel_event(rune::WheelEvent::new(0.0, 10.0).at(at.0, at.1));
    rt.frame(0.0);
    let second = scale(&mut rt) / before / first;
    assert!((first - 1.05).abs() < 1e-6, "the first notch of a run is the minimum step: {first}");
    assert!(second > 1.5, "a second notch within the window zooms by 2.05 times the speed over 5: {second}");
}
