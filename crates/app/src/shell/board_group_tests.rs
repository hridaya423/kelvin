use std::collections::HashSet;
use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use serde_json::json;

use super::keymap::Action;
use super::palette::{Target, disabled};
use super::tools::{Area, Modifiers, click_at_cursor, editor, per_point, screen};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

struct Fixture {
    s: State,
    first: Kiid,
    second: Kiid,
    outside: Kiid,
    group: Kiid,
}

fn track(s: &mut State, y: i64) -> Kiid {
    s.engine_call(Call { command: "board.add_track".into(), args: json!({ "layer": "F.Cu", "start": [150_000_000, y], "end": [160_000_000, y], "width": 250_000 }) });
    std::mem::take(&mut s.last_added).into_iter().next().expect("the track is added")
}

fn fixture() -> Option<Fixture> {
    Path::new(PIC).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    let (first, second, outside) = (track(&mut s, 90_000_000), track(&mut s, 93_000_000), track(&mut s, 110_000_000));
    s.engine_call(Call { command: "board_item.group".into(), args: json!({ "ids": [first.to_string(), second.to_string()] }) });
    let group = s.engine.as_ref().unwrap().design().pcb().groups.last().expect("the group exists").uuid;
    Some(Fixture { s, first, second, outside, group })
}

fn picked(s: &State, x: i32, y: i32) -> Vec<Kiid> {
    editor(s).point(s, V2::new(x, y), 5.0 * per_point(s), Modifiers::default()).kept.into_iter().map(|candidate| candidate.id).collect()
}

fn on(first: bool) -> (i32, i32) {
    (155_000_000, if first { 90_000_000 } else { 93_000_000 })
}

#[test]
fn a_click_on_a_member_of_a_group_selects_the_group_and_a_box_takes_the_group_in_place_of_its_members() {
    let Some(f) = fixture() else { return crate::test_skip::skipped() };
    let (x, y) = on(true);
    assert_eq!(picked(&f.s, x, y), [f.group], "the click on a member takes the group");
    assert_eq!(picked(&f.s, 155_000_000, 110_000_000), [f.outside], "a track of no group stays itself");
    let area = Area::Rect { lo: V2::new(149_000_000, 89_000_000), hi: V2::new(161_000_000, 94_000_000), touching: false };
    assert_eq!(editor(&f.s).area(&f.s, &area), [f.group], "the box takes the group once");
}

#[test]
fn enter_group_selects_the_members_and_leave_group_selects_the_group_again() {
    let Some(mut f) = fixture() else { return crate::test_skip::skipped() };
    f.s.set_selection(HashSet::from([f.group]));
    assert!(disabled(&f.s, &Target::Command(Action::GroupEnter)).is_none(), "one selected group can be entered");
    assert!(disabled(&f.s, &Target::Command(Action::GroupLeave)).is_some(), "no group is entered yet");
    f.s.run(Action::GroupEnter);
    assert_eq!(f.s.entered_group(), Some(f.group));
    assert_eq!(f.s.selected, HashSet::from([f.first, f.second]), "the members of the group are selected");
    let (x, y) = on(true);
    assert_eq!(picked(&f.s, x, y), [f.first], "inside the group a click takes the member");
    assert!(picked(&f.s, 155_000_000, 110_000_000).is_empty(), "an item outside the group cannot be taken");
    f.s.run(Action::GroupLeave);
    assert_eq!(f.s.entered_group(), None);
    assert_eq!(f.s.selected, HashSet::from([f.group]), "leaving selects the group");
}

#[test]
fn a_click_outside_the_entered_group_leaves_it_and_escape_leaves_it_after_the_selection_is_cleared() {
    let Some(mut f) = fixture() else { return crate::test_skip::skipped() };
    f.s.set_selection(HashSet::from([f.group]));
    f.s.run(Action::GroupEnter);
    f.s.ui.pointer = Some(screen(&f.s, V2::new(155_000_000, 110_000_000)));
    click_at_cursor(&mut f.s, false);
    assert_eq!(f.s.entered_group(), None, "a click outside the bounding box of the group leaves it");
    assert_eq!(f.s.selected, HashSet::from([f.outside]), "and selects the item under the click");
    f.s.set_selection(HashSet::from([f.group]));
    f.s.run(Action::GroupEnter);
    super::tools::cancel(&mut f.s);
    assert!(f.s.selected.is_empty() && f.s.entered_group().is_some(), "the first Escape clears the selection");
    super::tools::cancel(&mut f.s);
    assert_eq!(f.s.entered_group(), None, "the second Escape leaves the group");
}

#[test]
fn a_double_click_on_a_member_of_a_group_enters_the_group() {
    let Some(mut f) = fixture() else { return crate::test_skip::skipped() };
    let (x, y) = on(true);
    f.s.ui.pointer = Some(screen(&f.s, V2::new(x, y)));
    click_at_cursor(&mut f.s, false);
    assert_eq!(f.s.selected, HashSet::from([f.group]), "the first click selects the group {:?} {:?}", f.first, f.second);
    click_at_cursor(&mut f.s, true);
    assert_eq!(f.s.entered_group(), Some(f.group));
    assert_eq!(f.s.selected, HashSet::from([f.first, f.second]));
}

#[test]
fn a_group_that_is_selected_on_its_own_or_entered_gets_the_frame_of_kicads_painter_and_a_group_that_is_neither_gets_none() {
    let Some(mut f) = fixture() else { return crate::test_skip::skipped() };
    let frames = |s: &State| super::tools::overlay(s).len();
    assert_eq!(frames(&f.s), 0, "no group is selected or entered");
    f.s.set_selection(HashSet::from([f.group]));
    assert_eq!(frames(&f.s), 1, "a selected group has the frame, and no tab because it has no name");
    f.s.engine_call(Call { command: "board_group.set".into(), args: json!({ "id": f.group.to_string(), "name": "Power stage" }) });
    f.s.zoom_to_selection(false);
    assert_eq!(frames(&f.s), 2, "a named group that is wide enough for its name has the tab and the name");
    f.s.run(Action::GroupEnter);
    assert_eq!(f.s.selected, HashSet::from([f.first, f.second]));
    assert_eq!(frames(&f.s), 2, "the entered group keeps its frame while its members are selected");
    f.s.set_selection(HashSet::new());
    assert_eq!(frames(&f.s), 2, "the frame does not depend on the selection while the group is entered");
    f.s.run(Action::GroupLeave);
    f.s.set_selection(HashSet::new());
    assert_eq!(frames(&f.s), 0, "after leaving and clearing the selection the frame is gone");
}

#[test]
fn a_group_selected_on_its_own_and_an_entered_group_get_the_frame_and_the_members_of_an_entered_group_do_not() {
    let Some(mut f) = fixture() else { return crate::test_skip::skipped() };
    assert!(super::tools::group_frame::overlay(&f.s).is_empty(), "no frame while no group is selected or entered");
    f.s.set_selection(HashSet::from([f.group]));
    assert_eq!(super::tools::group_frame::overlay(&f.s).len(), 1, "a group selected on its own gets the frame");
    f.s.run(Action::GroupEnter);
    assert_eq!(f.s.entered_group(), Some(f.group));
    assert_eq!(f.s.selected, HashSet::from([f.first, f.second]));
    assert_eq!(super::tools::group_frame::overlay(&f.s).len(), 1, "the entered group keeps its frame while its members are selected");
    f.s.run(Action::GroupLeave);
    f.s.set_selection(HashSet::from([f.outside]));
    assert!(super::tools::group_frame::overlay(&f.s).is_empty(), "the frame goes with the selection");
}
