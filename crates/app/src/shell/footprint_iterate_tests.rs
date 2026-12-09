use std::path::Path;

use super::keymap::Action;
use super::{FOOTPRINT, State, open};

use crate::test_ref::pic_project as pic_path;
const FIRST: &str = "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm";

fn editor() -> State {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.canvases[FOOTPRINT].set_viewport([1000.0, 700.0]);
    s.set_footprint_autozoom_for_test(true);
    s.open_library_footprint(FIRST.into(), true);
    s
}

fn names(s: &State) -> Vec<String> {
    s.engine.as_ref().unwrap().libraries().footprint_library("Package_SO").unwrap().infos.iter().map(|info| format!("Package_SO:{}", info.name)).collect()
}

#[test]
fn next_and_previous_footprint_walk_the_list_of_the_library_and_stop_at_its_ends() {
    let mut s = editor();
    let listed = names(&s);
    let at = listed.iter().position(|name| name == FIRST).expect("the footprint is listed");
    s.run(Action::NextFootprint);
    assert_eq!(s.footprint_editor.open.as_deref(), Some(listed[at + 1].as_str()), "next opens the following footprint");
    s.run(Action::PreviousFootprint);
    s.run(Action::PreviousFootprint);
    assert_eq!(s.footprint_editor.open.as_deref(), Some(listed[at - 1].as_str()));
    s.open_library_footprint(listed[0].clone(), true);
    s.run(Action::PreviousFootprint);
    assert_eq!(s.footprint_editor.open.as_deref(), Some(listed[0].as_str()), "the first footprint has no previous one");
    s.open_library_footprint(listed[listed.len() - 1].clone(), true);
    s.run(Action::NextFootprint);
    assert_eq!(s.footprint_editor.open.as_deref(), Some(listed[listed.len() - 1].as_str()), "the last footprint has no next one");
}

