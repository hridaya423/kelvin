use std::path::Path;

use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

pub(super) fn board() -> Option<(rune::Runtime<State>, (f32, f32))> {
    if !Path::new(PIC).is_file() {
        return None;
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
    Some((rt, (canvas[0] + canvas[2] / 2.0, canvas[1] + canvas[3] / 2.0)))
}

pub(super) fn centre(rt: &mut rune::Runtime<State>) -> [f64; 2] {
    let mut centre = [0.0; 2];
    rt.update(|s: &mut State, _| centre = s.canvases[super::BOARD].center);
    centre
}

#[test]
fn a_right_drag_pans_with_the_pan_setting_and_opens_no_menu_and_a_right_click_opens_the_menu() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    let before = centre(&mut rt);
    rt.secondary_down(at.0, at.1);
    rt.pointer_move(at.0 + 60.0, at.1 + 30.0);
    rt.frame(1.0 / 60.0);
    rt.secondary_up(at.0 + 60.0, at.1 + 30.0);
    rt.frame(1.0 / 60.0);
    let after = centre(&mut rt);
    assert_ne!(before, after, "the right drag moved the view");
    rt.update(|s: &mut State, _| assert!(s.palette.menu.is_none(), "a right press that moved opens no menu"));

    rt.secondary_down(at.0, at.1);
    rt.secondary_up(at.0, at.1);
    rt.frame(1.0 / 60.0);
    assert_eq!(centre(&mut rt), after, "a right click does not move the view");
    rt.update(|s: &mut State, _| assert!(s.palette.menu.is_some(), "a right click opens the context menu on release"));
}

#[test]
fn a_right_drag_does_nothing_with_the_setting_none_and_zooms_with_the_zoom_setting() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| s.ui.common.input_mouse_right = 0);
    let before = centre(&mut rt);
    rt.secondary_down(at.0, at.1);
    rt.pointer_move(at.0 + 60.0, at.1 + 30.0);
    rt.frame(1.0 / 60.0);
    rt.secondary_up(at.0 + 60.0, at.1 + 30.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(centre(&mut rt), before, "the setting none leaves the view");

    rt.update(|s: &mut State, _| s.ui.common.input_mouse_right = 1);
    let scale = {
        let mut scale = 0.0;
        rt.update(|s: &mut State, _| scale = s.canvases[super::BOARD].points_per_nm);
        scale
    };
    rt.secondary_down(at.0, at.1);
    rt.pointer_move(at.0, at.1 - 80.0);
    rt.frame(1.0 / 60.0);
    rt.secondary_up(at.0, at.1 - 80.0);
    rt.frame(1.0 / 60.0);
    let mut zoomed = 0.0;
    rt.update(|s: &mut State, _| zoomed = s.canvases[super::BOARD].points_per_nm);
    assert_ne!(zoomed, scale, "the zoom setting changes the scale");
}
