use std::collections::HashSet;

use kelvin_app::canvas::picture::Capture;
use kelvin_engine::cache::kpic;
use kelvin_engine::core::Call;

use super::first_picture::{Lookup, Shown};
use super::layout_tests::rect_of;
use super::right_drag_tests::{board, centre};
use super::open::Opening;
use super::{BOARD, State, View, after_frame, frame_drawn};
use crate::theme::space::STATUS_H;

const STAGE: [u32; 2] = [1440, 900 - STATUS_H as u32];

fn armed() -> rune::Runtime<State> {
    let (mut rt, _) = board();
    rt.update(|s: &mut State, _| {
        s.connecting = None;
        s.set_selection(HashSet::new());
        frame_drawn(s, 7);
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

fn picture(size: [u32; 2]) -> kpic::Picture {
    kpic::Picture { size, points: size, adapter: 0, rgba: vec![255; size[0] as usize * size[1] as usize * 4] }
}

fn on_screen(rt: &rune::Runtime<State>, key: &str) -> bool {
    rt.elements().iter().any(|element| element.key.as_deref() == Some(key))
}

fn frames(rt: &mut rune::Runtime<State>, count: usize) {
    for _ in 0..count {
        rt.frame(1.0 / 60.0);
    }
}

fn covered(until: f64) -> (rune::Runtime<State>, (f32, f32)) {
    let (mut rt, at) = board();
    rt.update(move |s: &mut State, _| {
        let picture = picture(STAGE);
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

#[test]
fn the_cover_leaves_a_window_that_has_come_to_rest() {
    let (mut rt, _) = covered(f64::MAX);
    frames(&mut rt, 1800);
    assert!(on_screen(&rt, "first-picture"));
    rt.state.canvases[BOARD].drawn_whole = true;
    after_frame(&mut rt, 0);
    frames(&mut rt, 1);
    assert!(!on_screen(&rt, "cover-picture"));
}

fn loading(width: f32, height: f32) -> rune::Runtime<State> {
    let mut rt = super::layout_tests::runtime(width, height);
    let (send, result) = std::sync::mpsc::channel();
    std::mem::forget(send);
    let mut lookup = Lookup::default();
    lookup.shown = Some(Shown::new(kpic::Picture { adapter: 3, ..picture(STAGE) }));
    rt.update(move |s: &mut State, _| {
        s.loads_wait = false;
        s.manager.shown = false;
        s.ui.view = View::Board;
        s.opening = Opening::Loading { path: "p.kicad_pro".into(), result, gpu: None, picture: lookup };
    });
    frames(&mut rt, 1);
    rt
}

fn drawn(rt: &rune::Runtime<State>) -> bool {
    matches!(&rt.state.opening, Opening::Loading { picture, .. } if picture.drawn)
}

#[test]
fn a_stored_picture_is_drawn_only_in_a_window_of_its_size_on_its_adapter() {
    let area = [STAGE[0] as f32, STAGE[1] as f32];
    let slot = rect_of(&board().0, &format!("canvas{BOARD}"));
    assert_eq!(slot, [0.0, 0.0, area[0], area[1]], "the area a picture covers is the board canvas's own");

    let mut rt = loading(1440.0, 900.0);
    assert_eq!(rect_of(&rt, "first-picture"), slot, "drawn before the adapter is known");
    after_frame(&mut rt, 3);
    frames(&mut rt, 1);
    assert!(on_screen(&rt, "first-picture") && drawn(&rt), "the adapter that drew it");
    after_frame(&mut rt, 5);
    frames(&mut rt, 1);
    assert!(!on_screen(&rt, "first-picture"), "another adapter");

    for (width, height) in [(1000.0, 660.0), (1700.0, 1000.0)] {
        let mut rt = loading(width, height);
        after_frame(&mut rt, 3);
        assert!(!on_screen(&rt, "first-picture") && !drawn(&rt), "a window of {width} by {height}");
    }

    let shown = Shown::new(picture(STAGE));
    assert!(shown.fits(area, 1.0, 0));
    assert!(!shown.fits(area, 1.5, 0), "the same points at another scale");
    assert!(!shown.fits(area.map(|side| side / 1.5), 1.5, 0), "the same pixels at another scale");
}

fn installed() -> rune::Runtime<State> {
    let (mut rt, _) = board();
    rt.update(|s: &mut State, _| {
        s.connecting = None;
        s.set_selection(HashSet::new());
        s.canvases[BOARD].capture = Some(Capture::new(|_, _, _| {}));
    });
    rt
}

#[test]
fn a_key_handled_in_the_frame_of_the_install_ends_the_capture() {
    let mut rt = installed();
    let layer = rt.state.doc.active_layer.0;
    rt.key(rune::KeyEvent { key: rune::Key::PageDown, mods: rune::Mods::default() });
    frames(&mut rt, 1);
    assert_ne!(rt.state.doc.active_layer.0, layer, "the key changed the active layer");
    after_frame(&mut rt, 0);
    assert!(rt.state.canvases[BOARD].capture.is_none());
}

#[test]
fn the_press_count_of_an_open_is_the_one_of_its_first_loading_frame() {
    let mut rt = loading(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        let Opening::Loading { picture, .. } = &mut s.opening else { panic!("still loading") };
        picture.presses = None;
        frame_drawn(s, 3);
        frame_drawn(s, 4);
        let Opening::Loading { picture, .. } = &s.opening else { panic!("still loading") };
        assert_eq!(picture.presses, Some(3));
    });
}

#[test]
fn the_capture_waits_until_a_restyle_beside_the_frame_is_applied() {
    let mut rt = installed();
    rt.update(|s: &mut State, _| {
        s.waker = Some(std::sync::Arc::new(|| {}));
        s.first_frame = true;
        s.show_appearance();
        assert!(s.rebuilding.is_some(), "the appearance of a reload is applied on a thread");
    });
    let settled = |rt: &rune::Runtime<State>| rt.state.canvases[BOARD].capture.as_ref().map(|capture| capture.settled);
    after_frame(&mut rt, 0);
    assert_eq!(settled(&rt), Some(false), "armed, and not settled while the restyle runs");
    for _ in 0..600 {
        if rt.state.rebuilding.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        frames(&mut rt, 1);
    }
    after_frame(&mut rt, 0);
    assert_eq!(settled(&rt), Some(true));
}
