use rune::{Mods, PhysicalInput, PointerButton};

use super::right_drag_tests::{board, centre};
use super::{BOARD, State};

fn drag(rt: &mut rune::Runtime<State>, button: PointerButton, from: (f32, f32), to: (f32, f32)) {
    rt.button_down(from.0, from.1, button);
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        rt.pointer_move(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        rt.frame(1.0 / 60.0);
    }
    rt.button_up(to.0, to.1, button);
    rt.frame(1.0 / 60.0);
}

fn scale(rt: &mut rune::Runtime<State>) -> f64 {
    let mut scale = 0.0;
    rt.update(|s: &mut State, _| scale = s.canvases[BOARD].points_per_nm);
    scale
}

#[test]
fn a_middle_drag_pans_zooms_or_does_nothing_as_the_middle_button_setting_says() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    let before = centre(&mut rt);
    drag(&mut rt, PointerButton::Middle, at, (at.0 + 60.0, at.1 + 30.0));
    assert_ne!(centre(&mut rt), before, "the default setting pans");

    rt.update(|s: &mut State, _| s.ui.common.input_mouse_middle = 0);
    let still = centre(&mut rt);
    drag(&mut rt, PointerButton::Middle, at, (at.0 + 60.0, at.1 + 30.0));
    assert_eq!(centre(&mut rt), still, "the setting none leaves the view");

    rt.update(|s: &mut State, _| s.ui.common.input_mouse_middle = 1);
    let before_zoom = scale(&mut rt);
    drag(&mut rt, PointerButton::Middle, at, (at.0, at.1 - 80.0));
    assert_ne!(scale(&mut rt), before_zoom, "the zoom setting changes the scale");
}

#[test]
fn the_pan_modifier_pans_the_view_with_the_pointer_motion_while_the_key_is_held_and_not_after_it() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| s.ui.common.input_motion_pan_modifier = 307);
    rt.pointer_move(at.0, at.1);
    rt.frame(1.0 / 60.0);
    let before = centre(&mut rt);
    rt.pointer_move(at.0 + 40.0, at.1 + 20.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(centre(&mut rt), before, "without the key the pointer motion leaves the view");

    rt.physical_input(PhysicalInput::Modifiers(Mods { alt: true, ..Mods::default() }));
    rt.pointer_move(at.0 + 80.0, at.1 + 40.0);
    rt.frame(1.0 / 60.0);
    let panned = centre(&mut rt);
    assert_ne!(panned, before, "with the key held the motion pans the view");

    rt.physical_input(PhysicalInput::Modifiers(Mods::default()));
    rt.pointer_move(at.0 + 120.0, at.1 + 60.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(centre(&mut rt), panned, "the key is up again");
}

fn board_text(rt: &mut rune::Runtime<State>) -> String {
    let mut text = String::new();
    rt.update(|s: &mut State, _| text = s.engine.as_ref().unwrap().design().render(kelvin_engine::core::DocId::Board));
    text
}

#[test]
fn a_left_drag_from_an_unselected_item_moves_it_only_when_the_left_button_setting_is_drag_any() {
    use std::collections::HashSet;
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    let canvas = super::layout_tests::rect_of(&rt, &format!("canvas{BOARD}"));
    let mut start = (0.0f32, 0.0f32);
    let mut target = None;
    rt.update(|s: &mut State, _| {
        let (first, at) = {
            let board = s.engine.as_ref().unwrap().design().pcb();
            let first = board.footprints[0].uuid;
            let far = board.footprints.iter().skip(1).find(|f| (f.pos.x - board.footprints[0].pos.x).abs() > 20_000_000).unwrap();
            (first, far.pos)
        };
        s.canvases[BOARD].center = [f64::from(at.x), f64::from(at.y)];
        let local = super::tools::screen(s, at);
        start = (canvas[0] + local[0], canvas[1] + local[1]);
        s.set_selection(HashSet::from([first]));
        s.ui.common.input_mouse_left = -2;
        assert!(super::tools::select::drag_moves(s, local), "drag any finds an item under the point");
        target = s.selected.iter().next().copied();
        s.set_selection(HashSet::from([first]));
    });
    let (first, target) = {
        let mut first = None;
        rt.update(|s: &mut State, _| first = s.selected.iter().next().copied());
        (first.unwrap(), target.unwrap())
    };
    assert_ne!(first, target);
    rt.frame(1.0 / 60.0);
    let original = board_text(&mut rt);
    let reset = |rt: &mut rune::Runtime<State>, setting: i32, selection: Option<kelvin_engine::kiid::Kiid>| {
        rt.update(move |s: &mut State, _| {
            s.ui.common.input_mouse_left = setting;
            s.set_selection(selection.into_iter().collect());
        });
    };

    reset(&mut rt, -1, Some(first));
    drag(&mut rt, PointerButton::Primary, start, (start.0 + 50.0, start.1 + 30.0));
    assert_eq!(board_text(&mut rt), original, "drag selected: the unselected item stays and the rectangle is drawn");

    reset(&mut rt, 0, None);
    drag(&mut rt, PointerButton::Primary, start, (start.0 + 50.0, start.1 + 30.0));
    assert_eq!(board_text(&mut rt), original, "draw selection rectangle: nothing moves");

    reset(&mut rt, -2, Some(first));
    drag(&mut rt, PointerButton::Primary, start, (start.0 + 50.0, start.1 + 30.0));
    assert_ne!(board_text(&mut rt), original, "drag any: the item under the pointer moves");
    rt.update(|s: &mut State, _| assert!(s.selected.contains(&target) && !s.selected.contains(&first), "the item that moved is the selection"));
}

#[test]
fn the_wheel_zooms_by_the_step_of_the_zoom_speed_setting_and_accelerates_a_second_notch() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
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
