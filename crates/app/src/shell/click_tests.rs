use std::path::Path;

use kelvin_engine::geom::V2;
use kelvin_engine::pcb::track::BoardTrack;

use super::keymap::Action;
use super::tools::{self, Active};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_click_and_double_click_actions_select_at_the_cursor_and_open_the_inspector_and_a_running_tool_keeps_them() {
    if !Path::new(PIC).is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.set_view(View::Board);
    let at = s.engine.as_ref().unwrap().design().pcb().tracks.iter().find_map(|track| match track {
        BoardTrack::Track(track) => Some(V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2)),
        _ => None,
    }).expect("the board has a track");
    s.canvases[super::BOARD].jump_to(([f64::from(at.x), f64::from(at.y)], 2e-5));
    s.ui.pointer = Some(tools::screen(&s, at));
    s.ui.inspector_open = false;

    s.run(Action::CursorClick);
    assert!(!s.selected.is_empty(), "the click selects the item at the cursor");
    assert!(!s.ui.inspector_open);
    s.run(Action::CursorDblClick);
    assert!(s.ui.inspector_open, "the double click opens the properties of the selection");

    s.set_selection(Default::default());
    s.tools.active = Some(Active::Delete);
    s.run(Action::CursorClick);
    assert!(s.selected.is_empty(), "a running tool owns the click");
}

fn click_tracks_with_the_delete_tool(s: &mut State) -> (usize, usize) {
    let design = s.engine.as_ref().unwrap().design();
    let midpoints: Vec<V2> = design.pcb().tracks.iter().filter_map(|track| match track {
        BoardTrack::Track(track) => Some(V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2)),
        _ => None,
    }).take(40).collect();
    let count = |s: &State| s.engine.as_ref().unwrap().design().pcb().tracks.len();
    let before = count(s);
    s.tools.active = Some(Active::Delete);
    for at in midpoints {
        s.canvases[super::BOARD].jump_to(([f64::from(at.x), f64::from(at.y)], 2e-5));
        s.ui.pointer = Some(tools::screen(s, at));
        s.run(Action::CursorClick);
        if count(s) < before {
            break;
        }
    }
    (before, count(s))
}

#[test]
fn the_click_action_gives_a_running_tool_a_press_and_a_release_at_the_cursor_once_the_canvas_took_a_press() {
    if !Path::new(PIC).is_file() {
        return;
    }
    let mut rt = super::layout_tests::runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Board);
    });
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let canvas = super::layout_tests::rect_of(&rt, &format!("canvas{}", super::BOARD));
    let centre = (canvas[0] + canvas[2] / 2.0, canvas[1] + canvas[3] / 2.0);
    let (mut before, mut after) = (0, 0);
    rt.update(|s: &mut State, _| (before, after) = click_tracks_with_the_delete_tool(s));
    assert_eq!(before, after, "no press reached the canvas yet, so the keyboard click has no template to start from");
    rt.update(|s: &mut State, _| s.tools.active = None);
    rt.pointer_down(centre.0, centre.1);
    rt.pointer_up(centre.0, centre.1);
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    rt.update(|s: &mut State, _| assert!(s.tools.press.is_some(), "the press at {centre:?} reached the tools"));
    rt.update(|s: &mut State, _| (before, after) = click_tracks_with_the_delete_tool(s));
    assert_eq!(after, before - 1, "the Delete tool removes the track under the cursor on the keyboard click");
}
