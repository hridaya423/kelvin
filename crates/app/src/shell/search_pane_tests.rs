use std::path::Path;

use rune::TextEdit;

use super::keymap::Action;
use super::search_pane;
use super::{State, View, open};

use crate::test_ref::pic_project as pic_path;

fn opened() -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.run(Action::ToggleSearch);
    s
}

fn search(s: &mut State, query: &str) {
    s.search_pane.as_mut().unwrap().query = TextEdit::new(query.to_owned());
    search_pane::refresh(s);
}

fn cells(s: &State, column: usize) -> Vec<String> {
    s.search_pane.as_ref().unwrap().rows.iter().map(|hit| hit.cells[column].clone()).collect()
}

#[test]
fn the_text_filters_the_rows_and_a_tab_lists_the_zones_nets_or_texts() {
    let mut s = opened();
    let all = s.search_pane.as_ref().unwrap().rows.len();
    search(&mut s, "r1*");
    let found = cells(&s, 0);
    assert!(!found.is_empty() && found.len() < all);
    assert!(found.iter().all(|reference| reference.to_lowercase().starts_with("r1")), "{found:?}");
    search_pane::set_tab(&mut s, 2);
    assert_eq!(s.search_pane.as_ref().unwrap().columns, ["Name", "Class"]);
    search(&mut s, "");
    assert!(cells(&s, 0).iter().any(|name| name == "No Net"), "the unconnected net is listed");
    assert_eq!(cells(&s, 0)[0], "/CLOCK-RB6", "the rows start in natural order of the first column");
    search_pane::set_tab(&mut s, 3);
    assert_eq!(s.search_pane.as_ref().unwrap().columns, ["Name", "Class"], "the Ratsnest tab lists nets");
    search_pane::set_tab(&mut s, 4);
    assert_eq!(s.search_pane.as_ref().unwrap().columns, ["Type", "Text", "Layer", "X", "Y"]);
    search_pane::set_tab(&mut s, 5);
    assert_eq!(s.search_pane.as_ref().unwrap().columns, ["Type", "Name", "X", "Y"]);
    search_pane::set_tab(&mut s, 1);
    assert_eq!(s.search_pane.as_ref().unwrap().columns[0], "Name");
}

#[test]
fn a_click_on_the_header_sorts_by_the_column_in_natural_order_and_a_second_click_reverses_it() {
    let mut s = opened();
    search_pane::sort_by(&mut s, 0);
    let up = cells(&s, 0);
    let position = |name: &str| up.iter().position(|reference| reference == name);
    assert!(position("R2") < position("R10"), "R2 comes before R10: {up:?}");
    search_pane::sort_by(&mut s, 0);
    let down = cells(&s, 0);
    assert_eq!(down, up.iter().rev().cloned().collect::<Vec<_>>());
}


fn sheet_opened() -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.run(Action::ToggleSearch);
    s
}


#[test]
fn control_and_shift_extend_the_selection_of_rows_and_the_rows_copy_as_tab_separated_lines() {
    use super::search_pane::Click;
    let mut s = opened();
    search_pane::click(&mut s, 0, Click::Replace);
    search_pane::click(&mut s, 3, Click::Toggle);
    assert_eq!(s.search_pane.as_ref().unwrap().selected, [0, 3]);
    let id = |s: &State, row: usize| kelvin_engine::kiid::Kiid::parse(&s.search_pane.as_ref().unwrap().rows[row].id).unwrap();
    assert!(s.selected.contains(&id(&s, 0)) && s.selected.contains(&id(&s, 3)), "both footprints are selected");
    search_pane::click(&mut s, 0, Click::Toggle);
    assert_eq!(s.search_pane.as_ref().unwrap().selected, [3]);
    assert!(!s.selected.contains(&id(&s, 0)), "the toggled row is deselected");
    search_pane::click(&mut s, 3, Click::Replace);
    search_pane::click(&mut s, 5, Click::Range);
    assert_eq!(s.search_pane.as_ref().unwrap().selected, [3, 4, 5]);
    assert!((3..=5).all(|row| s.selected.contains(&id(&s, row))));
    let copied = search_pane::copied_rows(&s);
    let rows = &s.search_pane.as_ref().unwrap().rows;
    assert_eq!(copied.lines().count(), 3);
    assert_eq!(copied.lines().next().unwrap(), rows[3].cells.join("\t"));
    search_pane::select_all(&mut s);
    assert_eq!(s.search_pane.as_ref().unwrap().selected.len(), s.search_pane.as_ref().unwrap().rows.len());
}


#[test]
fn the_x_and_y_columns_follow_the_display_origin_and_the_inverted_axes_of_the_preferences() {
    let mut s = opened();
    search(&mut s, "u1");
    let plain = (s.search_pane.as_ref().unwrap().rows[0].cells[3].clone(), s.search_pane.as_ref().unwrap().rows[0].cells[4].clone());
    s.ui.pcbnew.pcb_display_origin_invert_y_axis = true;
    search_pane::refresh(&mut s);
    let flipped = &s.search_pane.as_ref().unwrap().rows[0].cells;
    assert_eq!(flipped[3], plain.0);
    assert_eq!(flipped[4], format!("-{}", plain.1), "{plain:?} -> {:?}", flipped[4]);
}

