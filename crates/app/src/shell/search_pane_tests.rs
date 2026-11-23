use std::path::Path;

use rune::TextEdit;

use super::keymap::Action;
use super::search_pane;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).parent().filter(|directory| directory.is_dir())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.run(Action::ToggleSearch);
    Some(s)
}

fn search(s: &mut State, query: &str) {
    s.search_pane.as_mut().unwrap().query = TextEdit::new(query.to_owned());
    search_pane::refresh(s);
}

fn cells(s: &State, column: usize) -> Vec<String> {
    s.search_pane.as_ref().unwrap().rows.iter().map(|hit| hit.cells[column].clone()).collect()
}

#[test]
fn the_action_opens_the_pane_on_the_footprints_tab_and_closes_it_again() {
    let Some(mut s) = opened() else { return };
    let pane = s.search_pane.as_ref().expect("Ctrl+G opens the pane");
    assert_eq!(pane.columns, ["Reference", "Value", "Layer", "X", "Y", "Library Link", "Library Description"]);
    assert!(pane.rows.len() > 20, "an empty search lists every footprint");
    s.run(Action::ToggleSearch);
    assert!(s.search_pane.is_none());
}

#[test]
fn the_text_filters_the_rows_and_a_tab_lists_the_zones_nets_or_texts() {
    let Some(mut s) = opened() else { return };
    let all = s.search_pane.as_ref().unwrap().rows.len();
    search(&mut s, "r1*");
    let found = cells(&s, 0);
    assert!(!found.is_empty() && found.len() < all);
    assert!(found.iter().all(|reference| reference.to_lowercase().starts_with("r1")), "{found:?}");
    search_pane::set_tab(&mut s, 2);
    assert_eq!(s.search_pane.as_ref().unwrap().columns, ["Name", "Class"]);
    search(&mut s, "");
    assert_eq!(cells(&s, 0)[0], "No Net");
    search_pane::set_tab(&mut s, 3);
    assert_eq!(s.search_pane.as_ref().unwrap().columns, ["Type", "Text", "Layer", "X", "Y"]);
    search_pane::set_tab(&mut s, 1);
    assert_eq!(s.search_pane.as_ref().unwrap().columns[0], "Name");
}

#[test]
fn a_click_on_the_header_sorts_by_the_column_in_natural_order_and_a_second_click_reverses_it() {
    let Some(mut s) = opened() else { return };
    search_pane::sort_by(&mut s, 0);
    let up = cells(&s, 0);
    let position = |name: &str| up.iter().position(|reference| reference == name);
    assert!(position("R2") < position("R10"), "R2 comes before R10: {up:?}");
    search_pane::sort_by(&mut s, 0);
    let down = cells(&s, 0);
    assert_eq!(down, up.iter().rev().cloned().collect::<Vec<_>>());
}

#[test]
fn a_click_on_a_footprint_row_selects_it_and_pans_or_zooms_to_it_as_the_setting_says() {
    let Some(mut s) = opened() else { return };
    search(&mut s, "u1");
    assert_eq!(cells(&s, 0), ["U1"]);
    let canvas = super::BOARD;
    s.canvases[canvas].jump_to(([0.0, 0.0], 2e-5));
    s.ui.pcbnew.base.params.search_pane_selection_zoom = 0;
    search_pane::pick(&mut s, 0);
    assert!(!s.selected.is_empty(), "the footprint is selected");
    assert_eq!(s.canvases[canvas].destination(), ([0.0, 0.0], 2e-5), "no zoom setting leaves the view");
    s.ui.pcbnew.base.params.search_pane_selection_zoom = 1;
    search_pane::pick(&mut s, 0);
    let (center, zoom) = s.canvases[canvas].destination();
    assert_ne!(center, [0.0, 0.0], "the view pans to the footprint");
    assert_eq!(zoom, 2e-5, "a pan keeps the zoom");
    s.ui.pcbnew.base.params.search_pane_selection_zoom = 2;
    search_pane::pick(&mut s, 0);
    assert!(s.canvases[canvas].destination().1 > 2e-5, "a zoom frames the footprint");
}

#[test]
fn a_click_on_a_net_row_highlights_the_net() {
    let Some(mut s) = opened() else { return };
    search_pane::set_tab(&mut s, 2);
    search(&mut s, "gnd");
    let code: i32 = s.search_pane.as_ref().unwrap().rows[0].id.parse().unwrap();
    search_pane::pick(&mut s, 0);
    assert_eq!(s.net, Some(code));
}
