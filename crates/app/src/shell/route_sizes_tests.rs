use std::path::Path;

use super::keymap::Action;
use super::{State, View, open};

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

#[test]
fn the_auto_track_width_action_switches_the_width_of_the_starting_track_on_and_off() {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    let connected = |s: &State| s.engine.as_ref().unwrap().route_sizes().use_connected_track_width;
    let start = connected(&s);
    s.run(Action::RouteAutoWidth);
    assert_eq!(connected(&s), !start, "the first press switches the setting");
    s.run(Action::RouteAutoWidth);
    assert_eq!(connected(&s), start, "the second press switches it back");
}
