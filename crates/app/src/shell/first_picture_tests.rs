use std::collections::HashSet;

use kelvin_app::canvas::picture::Capture;
use kelvin_engine::cache::kpic;
use kelvin_engine::core::Call;

use super::first_picture::Shown;
use super::layout_tests::rect_of;
use super::right_drag_tests::{board, centre};
use super::{BOARD, State, View, frame_drawn};

fn armed() -> rune::Runtime<State> {
    let (mut rt, _) = board();
    rt.update(|s: &mut State, _| {
        s.connecting = None;
        s.set_selection(HashSet::new());
        s.canvases[BOARD].capture = Some(Capture::new(|_, _, _| {}));
        frame_drawn(s, 7);
        assert!(s.canvases[BOARD].capture.as_ref().is_some_and(|capture| capture.settled), "an untouched board is ready to be kept");
    });
    rt
}

fn press(_: &mut State) -> u64 {
    8
}

fn select(s: &mut State) -> u64 {
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    s.set_selection(HashSet::from([id]));
    7
}

fn edit(s: &mut State) -> u64 {
    let call = Call { command: "schematic.set_page_settings".into(), args: serde_json::json!({ "title": "edited" }) };
    s.engine.as_mut().unwrap().apply_batch(&[call]).unwrap();
    7
}

fn leave_the_board(s: &mut State) -> u64 {
    s.set_view(View::Schematic);
    7
}

#[test]
fn the_board_is_not_kept_after_a_press_a_selection_an_edit_or_a_view_switch() {
    let touches: [(&str, fn(&mut State) -> u64); 4] = [("a press or a key", press), ("a selection", select), ("an edit", edit), ("a view switch", leave_the_board)];
    for (what, touch) in touches {
        let mut rt = armed();
        rt.update(move |s: &mut State, _| {
            let presses = touch(s);
            frame_drawn(s, presses);
            assert!(s.canvases[BOARD].capture.is_none(), "{what}");
        });
    }
}

#[test]
fn every_button_and_key_press_is_counted() {
    let (mut rt, at) = board();
    let mut counts = vec![rt.pressed_and_typed()];
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    counts.push(rt.pressed_and_typed());
    rt.secondary_down(at.0, at.1);
    rt.secondary_up(at.0, at.1);
    counts.push(rt.pressed_and_typed());
    rt.button_down(at.0, at.1, rune::PointerButton::Middle);
    counts.push(rt.pressed_and_typed());
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    counts.push(rt.pressed_and_typed());
    assert!(counts.windows(2).all(|pair| pair[1] > pair[0]), "{counts:?}");
}

fn covered(until: f64) -> (rune::Runtime<State>, (f32, f32)) {
    let (mut rt, at) = board();
    rt.update(move |s: &mut State, _| {
        let picture = kpic::Picture { size: [2, 2], points: [1000, 700], rgba: vec![255; 16] };
        s.canvases[BOARD].drawn_whole = false;
        s.cover_picture = Some((Shown::new(picture), until));
    });
    (rt, at)
}

#[test]
fn the_cover_stays_until_the_board_has_drawn_whole() {
    let (mut rt, _) = covered(f64::MAX);
    rt.frame(1.0 / 60.0);
    rect_of(&rt, "cover-picture");
    rt.update(|s: &mut State, _| {
        frame_drawn(s, 0);
        assert!(s.cover_picture.is_some(), "the board has not drawn whole");
        s.canvases[BOARD].drawn_whole = true;
        frame_drawn(s, 0);
        assert!(s.cover_picture.is_none());
    });
}

#[test]
fn the_cover_goes_at_its_deadline_when_the_board_never_draws_whole() {
    let (mut rt, _) = covered(0.0);
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    rt.update(|s: &mut State, _| assert!(s.cover_picture.is_none()));
}

#[test]
fn a_drag_and_a_click_reach_the_board_through_the_cover() {
    let (mut rt, at) = covered(f64::MAX);
    rt.frame(1.0 / 60.0);
    let cover = rect_of(&rt, "cover-picture");
    assert!(at.0 > cover[0] && at.0 < cover[0] + cover[2] && at.1 > cover[1] && at.1 < cover[1] + cover[3], "the pointer is over the cover");
    let before = centre(&mut rt);
    rt.secondary_down(at.0, at.1);
    rt.pointer_move(at.0 + 60.0, at.1 + 30.0);
    rt.frame(1.0 / 60.0);
    rt.secondary_up(at.0 + 60.0, at.1 + 30.0);
    rt.frame(1.0 / 60.0);
    assert_ne!(centre(&mut rt), before, "the right drag panned the board under the cover");
    rt.secondary_down(at.0, at.1);
    rt.secondary_up(at.0, at.1);
    rt.frame(1.0 / 60.0);
    rt.update(|s: &mut State, _| assert!(s.palette.menu.is_some(), "the right click opened the board's menu"));
}
