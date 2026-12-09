use std::path::Path;

use super::layout_tests::{rect_of, runtime};
use super::{State, View, open};

use crate::test_ref::pic_project as pic_path;

#[test]
fn the_more_button_of_the_schematic_strip_opens_the_flyout_under_it_and_a_second_press_closes_it() {
    let path = Path::new(pic_path());
    let mut rt = runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Schematic);
    });
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let [x, y, w, h] = rect_of(&rt, "sch-tool-more");
    let centre = (x + w / 2.0, y + h / 2.0);
    rt.pointer_down(centre.0, centre.1);
    rt.pointer_up(centre.0, centre.1);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    let [menu_x, menu_y, menu_w, _] = rect_of(&rt, "context-menu");
    assert!(menu_y >= y + h, "the flyout starts at {menu_y}, under the button that ends at {}", y + h);
    assert!((menu_x + menu_w - (x + w)).abs() < 1.0, "the flyout ends at {}, where the button ends: {}", menu_x + menu_w, x + w);
    rt.pointer_down(centre.0, centre.1);
    rt.pointer_up(centre.0, centre.1);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    let mut open = false;
    rt.update(|s: &mut State, _| open = s.palette.menu.is_some());
    assert!(!open, "a second press on the button closes the flyout");
}
