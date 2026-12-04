use std::path::Path;

use serde_json::Value;

use super::model::ItemAction;
use super::palette::form;
use super::{State, open};

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

fn board() -> State {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s
}

fn args(s: &State) -> Value {
    s.palette.form.as_ref().expect("a form is open").call().args
}

#[test]
fn a_zone_without_a_net_never_removes_islands_and_the_choice_returns_with_a_net() {
    let mut s = board();
    super::inspector::scene(&mut s, "zone", false);
    s.item_action(ItemAction::ZoneProperties);
    s.palette.form.as_mut().unwrap().choose("island_removal", "always");
    form::check(&mut s);
    assert_eq!(args(&s)["island_removal"], "always", "a zone with a net keeps the choice");
    assert!(s.palette.form.as_mut().unwrap().fill("net", ""));
    form::check(&mut s);
    let blank = args(&s);
    assert_eq!(blank["island_removal"], "never", "a zone with no net never removes islands");
    assert!(blank.get("min_island_area").is_none(), "the area limit goes with the choice");
    assert!(s.palette.form.as_mut().unwrap().fill("net", "GND"));
    form::check(&mut s);
    assert_eq!(args(&s)["island_removal"], "always", "the net brings the choice back");
}
