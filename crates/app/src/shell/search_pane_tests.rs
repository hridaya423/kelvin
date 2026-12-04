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
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let pane = s.search_pane.as_ref().expect("Ctrl+G opens the pane");
    assert_eq!(pane.columns, ["Reference", "Value", "Layer", "X", "Y", "Library Link", "Library Description"]);
    assert!(pane.rows.len() > 20, "an empty search lists every footprint");
    s.run(Action::ToggleSearch);
    assert!(s.search_pane.is_none());
}

#[test]
fn the_text_filters_the_rows_and_a_tab_lists_the_zones_nets_or_texts() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    search_pane::set_tab(&mut s, 2);
    search(&mut s, "gnd");
    let code: i32 = s.search_pane.as_ref().unwrap().rows[0].id.parse().unwrap();
    search_pane::pick(&mut s, 0);
    assert_eq!(s.net, Some(code));
}

fn sheet_opened() -> Option<State> {
    Path::new(PIC).parent().filter(|directory| directory.is_dir())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.run(Action::ToggleSearch);
    Some(s)
}

#[test]
fn the_key_opens_the_schematic_pane_on_the_symbols_tab_lists_the_symbols_of_every_sheet_and_follows_the_view() {
    let Some(mut s) = sheet_opened() else { return crate::test_skip::skipped() };
    let pane = s.search_pane.as_ref().expect("Ctrl+G opens the pane in the schematic view");
    assert_eq!(pane.view, View::Schematic);
    assert_eq!(pane.columns[..6], ["Reference", "Value", "Footprint", "Page", "X", "Y"]);
    assert!(pane.rows.len() > 20, "an empty search lists every symbol");
    let all = pane.rows.len();
    let pages: std::collections::BTreeSet<&str> = pane.rows.iter().map(|hit| hit.cells[3].as_str()).collect();
    assert!(pages.len() > 1, "the symbols of both sheets are listed: {pages:?}");
    search(&mut s, "r1*");
    let found = cells(&s, 0);
    assert!(!found.is_empty() && found.iter().all(|reference| reference.to_lowercase().contains("r1")), "{found:?}");
    assert!(found.len() < all);
    s.run(Action::ToggleSearch);
    assert!(s.search_pane.is_none());
    s.run(Action::ToggleSearch);
    s.set_view(View::Board);
    s.run(Action::ToggleSearch);
    assert_eq!(s.search_pane.as_ref().map(|pane| pane.view), Some(View::Board), "the key in the board view opens the board pane");
    assert_eq!(s.search_pane.as_ref().unwrap().columns[2], "Layer");
}

#[test]
fn the_other_tabs_of_the_schematic_pane_list_the_power_symbols_texts_labels_and_groups() {
    let Some(mut s) = sheet_opened() else { return crate::test_skip::skipped() };
    let tab = |s: &mut State, at: usize, columns: &[&str]| {
        search_pane::set_tab(s, at);
        assert_eq!(s.search_pane.as_ref().unwrap().columns, columns);
    };
    tab(&mut s, 1, &["Reference", "Value", "Page", "X", "Y"]);
    assert!(!cells(&s, 0).is_empty());
    assert!(cells(&s, 1).iter().any(|value| value.contains("GND") || value.contains("+5V")), "{:?}", cells(&s, 1));
    tab(&mut s, 2, &["Type", "Text", "Page", "X", "Y"]);
    tab(&mut s, 3, &["Type", "Name", "Page", "X", "Y"]);
    assert!(cells(&s, 0).iter().any(|kind| kind == "Global" || kind == "Local" || kind == "Hierarchical"));
    search(&mut s, "zzzzzz");
    assert!(cells(&s, 0).is_empty(), "nothing matches");
    tab(&mut s, 4, &["Name", "Page", "X", "Y"]);
}

#[test]
fn a_click_on_a_symbol_row_goes_to_its_sheet_selects_the_symbol_and_pans_to_it() {
    let Some(mut s) = sheet_opened() else { return crate::test_skip::skipped() };
    let (here, rows) = {
        let sheets = s.sheets.as_ref().unwrap();
        (sheets.entries[sheets.current].path.clone(), s.search_pane.as_ref().unwrap().rows.clone())
    };
    let at = rows.iter().position(|hit| hit.sheet != here).expect("a symbol on another sheet");
    s.canvases[super::SHEET].jump_to(([0.0, 0.0], 2e-5));
    search_pane::pick(&mut s, at);
    let sheets = s.sheets.as_ref().unwrap();
    assert_eq!(sheets.entries[sheets.current].path, rows[at].sheet, "the editor shows the sheet of the row");
    assert!(s.selected.iter().any(|id| id.to_string() == rows[at].id), "the symbol is selected");
}

#[test]
fn control_and_shift_extend_the_selection_of_rows_and_the_rows_copy_as_tab_separated_lines() {
    use super::search_pane::Click;
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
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
fn several_net_rows_highlight_all_their_nets() {
    use super::search_pane::Click;
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    search_pane::set_tab(&mut s, 2);
    search_pane::click(&mut s, 1, Click::Replace);
    search_pane::click(&mut s, 3, Click::Toggle);
    assert_eq!(s.also_nets.len(), 1, "the second net is highlighted with the first");
}

#[test]
fn the_drills_tab_lists_each_kind_of_hole_and_a_click_selects_every_pad_and_via_of_that_kind() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    search_pane::set_tab(&mut s, 6);
    let pane = s.search_pane.as_ref().unwrap();
    assert_eq!(pane.columns, ["Count", "Shape", "X Size", "Y Size", "Plated", "Via/Pad", "Start Layer", "Stop Layer"]);
    assert!(!pane.rows.is_empty(), "the board has holes");
    let count: usize = pane.rows[0].cells[0].parse().unwrap();
    assert_eq!(pane.rows[0].members.len(), count);
    search_pane::pick(&mut s, 0);
    assert_eq!(s.selected.len(), count, "every hole of the kind is selected");
}

#[test]
fn the_ratsnest_and_groups_tabs_list_nets_with_connections_to_route_and_the_groups_of_the_board() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    search_pane::set_tab(&mut s, 3);
    assert_eq!(s.search_pane.as_ref().unwrap().columns, ["Name", "Class"]);
    search_pane::set_tab(&mut s, 5);
    assert_eq!(s.search_pane.as_ref().unwrap().columns, ["Type", "Name", "X", "Y"]);
}

#[test]
fn a_double_click_opens_the_properties_of_the_row_and_on_a_net_row_the_net_classes_of_the_board_setup() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    search_pane::activate(&mut s, 0);
    let first = kelvin_engine::kiid::Kiid::parse(&s.search_pane.as_ref().unwrap().rows[0].id).unwrap();
    assert!(s.selected.contains(&first), "the row is selected before the properties open");
    search_pane::set_tab(&mut s, 2);
    search_pane::activate(&mut s, 1);
    let setup = s.setup.as_ref().expect("the board setup opens");
    assert!(matches!(setup.pages[setup.current].body, crate::setup::Body::NetClasses(_)));
}

#[test]
fn the_x_and_y_columns_follow_the_display_origin_and_the_inverted_axes_of_the_preferences() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    search(&mut s, "u1");
    let plain = (s.search_pane.as_ref().unwrap().rows[0].cells[3].clone(), s.search_pane.as_ref().unwrap().rows[0].cells[4].clone());
    s.ui.pcbnew.pcb_display_origin_invert_y_axis = true;
    search_pane::refresh(&mut s);
    let flipped = &s.search_pane.as_ref().unwrap().rows[0].cells;
    assert_eq!(flipped[3], plain.0);
    assert_eq!(flipped[4], format!("-{}", plain.1), "{plain:?} -> {:?}", flipped[4]);
}

#[test]
fn a_new_search_lists_the_rows_sorted_on_the_first_column_and_the_drills_by_their_numeric_keys() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let pane = s.search_pane.as_ref().unwrap();
    let references: Vec<&str> = pane.rows.iter().map(|hit| hit.cells[0].as_str()).collect();
    let mut sorted = references.clone();
    sorted.sort_by(|a, b| kelvin_engine::sch::lib_symbol::str_num_cmp_ignore_case(a, b));
    assert_eq!(references, sorted, "the footprints are in natural order of the reference with no column chosen");
    search_pane::set_tab(&mut s, 6);
    let counts: Vec<i64> = s.search_pane.as_ref().unwrap().rows.iter().map(|hit| hit.cells[0].parse().unwrap()).collect();
    assert!(counts.len() > 1 && counts.windows(2).all(|pair| pair[0] <= pair[1]), "the Drills tab starts with the least frequent kind: {counts:?}");
    search_pane::sort_by(&mut s, 1);
    let shapes: Vec<i64> = s.search_pane.as_ref().unwrap().rows.iter().map(|hit| hit.keys[1]).collect();
    assert!(shapes.windows(2).all(|pair| pair[0] <= pair[1]), "a column of the Drills tab sorts on its numeric key (the shape enum), not on its text: {shapes:?}");
}
