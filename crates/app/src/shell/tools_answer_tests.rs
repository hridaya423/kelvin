use rune::{Key, KeyEvent, Mods};

use super::focus_tests::frames;
use super::right_drag_tests::board;
use super::{State, View};

fn shown(rt: &rune::Runtime<State>, key: &str) -> bool {
    rt.elements().into_iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn text(letter: &str) -> KeyEvent {
    KeyEvent { key: Key::Text(letter.to_owned()), mods: Mods::default() }
}

fn command(letter: char, shift: bool) -> KeyEvent {
    KeyEvent { key: Key::Command(letter), mods: Mods { shift, ..super::test_keys::primary() } }
}

fn schematic() -> (rune::Runtime<State>, (f32, f32)) {
    let (mut rt, at) = board();
    rt.update(|s: &mut State, _| s.set_view(View::Schematic));
    frames(&mut rt, 30);
    rt.pointer_move(at.0, at.1);
    frames(&mut rt, 2);
    (rt, at)
}


#[test]
fn a_footprint_chosen_with_the_pointer_off_the_canvas_goes_to_the_last_place_of_the_pointer() {
    let (mut rt, at) = board();
    let corner = (at.0 + 200.0, at.1 + 150.0);
    rt.pointer_move(corner.0, corner.1);
    frames(&mut rt, 2);
    let before = rt.state.engine.as_ref().unwrap().design().pcb().footprints.len();
    rt.update(|s: &mut State, _| {
        s.ui.pointer = None;
        super::tools::footprint_chosen(s, "Resistor_SMD:R_0603_1608Metric".to_owned());
    });
    frames(&mut rt, 2);
    let design = rt.state.engine.as_ref().unwrap().design();
    let placed = design.pcb().footprints.last().expect("a footprint is placed");
    assert_eq!(design.pcb().footprints.len(), before + 1);
    let canvas = &rt.state.canvases[super::BOARD];
    let world = canvas.world_at([f64::from(corner.0 - canvas_left(&rt)), f64::from(corner.1 - canvas_top(&rt))]);
    let reach = 5.0 * 1.0e6;
    assert!((f64::from(placed.pos.x) - world[0]).abs() < reach && (f64::from(placed.pos.y) - world[1]).abs() < reach, "the footprint is at {:?}, the pointer was at {world:?}", placed.pos);
}

fn canvas_left(rt: &rune::Runtime<State>) -> f32 {
    super::layout_tests::rect_of(rt, &format!("canvas{}", super::BOARD))[0]
}

fn canvas_top(rt: &rune::Runtime<State>) -> f32 {
    super::layout_tests::rect_of(rt, &format!("canvas{}", super::BOARD))[1]
}


fn pic() -> State {
    use crate::test_ref::pic_project as pic_path;
    let mut s = State::blank();
    s.install(super::open::open(std::path::Path::new(pic_path()), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.fit(View::Board, false);
    s
}

