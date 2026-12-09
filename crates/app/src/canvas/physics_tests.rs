use kelvin_render::Scene;
use rune::{Drag, Phase};

use crate::canvas::Canvas;

fn canvas() -> Canvas {
    let mut canvas = Canvas::new(Scene::new([0.0; 3]), [0.0, 0.0], 1e-4);
    canvas.set_viewport([1000.0, 800.0]);
    canvas
}

fn pointer(canvas: &mut Canvas, phase: Phase, dx: f32, at: f64) {
    let mut drag = Drag::at_point(phase, 500.0 + dx, 400.0, 1000.0, 800.0, 1);
    (drag.start_x, drag.start_y, drag.dx, drag.dy) = (500.0, 400.0, dx, 0.0);
    canvas.drag(&drag, at);
}

fn flick(canvas: &mut Canvas, points_per_frame: f32, held: f64) -> [f64; 2] {
    pointer(canvas, Phase::Down, 0.0, 0.0);
    for frame in 1..=6 {
        pointer(canvas, Phase::Move, points_per_frame * frame as f32, f64::from(frame) / 60.0);
    }
    pointer(canvas, Phase::Up, points_per_frame * 6.0, 0.1 + held);
    canvas.center
}

#[test]
fn canvas_coast_cases() {
    let cases: &[(&str, fn())] = &[
        ("a_flick_keeps_the_view_going_in_the_same_direction_and_slows_it_down", || {
    let mut canvas = canvas();
    let released = flick(&mut canvas, 20.0, 0.0);
    assert!(canvas.step(0.1 + 1.0 / 60.0));
    let first = canvas.center[0];
    canvas.step(0.1 + 2.0 / 60.0);
    let second = canvas.center[0];
    assert!(first < released[0] && second < first, "{released:?} {first} {second}");
    assert!(released[0] - first > first - second, "each frame travels less than the one before");
    let mut at = 0.1 + 2.0 / 60.0;
    while canvas.step(at) {
        at += 1.0 / 60.0;
    }
    assert!(at < 3.0, "the decay is short: {at}");
}),
        ("a_slow_release_or_a_pause_before_the_release_leaves_the_view_where_it_was_put", || {
    let mut slow = canvas();
    let released = flick(&mut slow, 0.5, 0.0);
    assert!(!slow.step(0.2));
    assert_eq!(slow.center, released);
    let mut paused = canvas();
    let released = flick(&mut paused, 20.0, 0.25);
    assert!(!paused.step(0.4));
    assert_eq!(paused.center, released);
}),
        ("zoom_scroll_and_a_press_stop_the_coast_and_reduced_motion_never_starts_it", || {
    for stop in [|c: &mut Canvas| c.zoom_about([500.0, 400.0], 1.0), |c: &mut Canvas| c.pan_by(0.0, 0.0), |c: &mut Canvas| c.halt()] {
        let mut canvas = canvas();
        flick(&mut canvas, 20.0, 0.0);
        stop(&mut canvas);
        let stopped = canvas.center;
        assert!(!canvas.step(0.2));
        assert_eq!(canvas.center, stopped);
    }
    let mut calm = canvas();
    calm.calm = true;
    let released = flick(&mut calm, 20.0, 0.0);
    assert!(!calm.step(0.2));
    assert_eq!(calm.center, released);
    calm.fly_to(([5e6, 5e6], 2e-4), rune::Spring::new(0.2, 0.0));
    calm.step(0.3);
    assert_eq!((calm.center, calm.points_per_nm), ([5e6, 5e6], 2e-4), "a flight lands at once");
}),
    ];
    for (label, case) in cases {
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(*case)) {
            let message = if let Some(text) = payload.downcast_ref::<String>() {
                text.clone()
            } else if let Some(text) = payload.downcast_ref::<&str>() {
                (*text).to_owned()
            } else {
                String::new()
            };
            panic!("{label}: {message}");
        }
    }
}


#[test]
fn zoom_holds_the_point_under_the_pointer_also_in_a_mirrored_view_and_at_the_zoom_limit() {
    for mirror in [false, true] {
        let mut canvas = canvas();
        canvas.scene.mirror = mirror;
        for factor in [1.4, 0.2, 1e9, 1e-12] {
            let point = [120.0, 640.0];
            let held = canvas.world_at(point);
            canvas.zoom_about(point, factor);
            let after = canvas.world_at(point);
            assert!((after[0] - held[0]).abs() * canvas.points_per_nm < 1e-6 && (after[1] - held[1]).abs() * canvas.points_per_nm < 1e-6, "{mirror} {factor}: {held:?} {after:?}");
        }
    }
}
