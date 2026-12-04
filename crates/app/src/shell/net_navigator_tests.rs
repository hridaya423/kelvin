use std::path::Path;

use super::keymap::Action;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.run(Action::ToggleNetNavigator);
    Some(s)
}

fn flipped_open(s: &mut State) {
    let navigator = s.net_navigator.as_mut().unwrap();
    for net in &navigator.nets {
        for sheet in &net.sheets {
            navigator.flipped.insert(format!("sheet:{}:{}", net.name, sheet.path));
        }
    }
}

#[test]
fn the_panel_lists_the_nets_of_the_schematic_and_the_action_shows_and_hides_it() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let navigator = s.net_navigator.as_ref().expect("the action shows the panel");
    assert_eq!(navigator.root, "Nets");
    assert!(navigator.nets.len() > 10, "{} nets", navigator.nets.len());
    assert!(navigator.nets.iter().all(|net| !net.sheets.is_empty()));
    s.run(Action::ToggleNetNavigator);
    assert!(s.net_navigator.is_none());
}

#[test]
fn a_click_on_an_item_shows_its_sheet_selects_it_and_the_next_and_previous_actions_walk_the_items() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    flipped_open(&mut s);
    let leaves: Vec<_> = s.net_navigator.as_ref().unwrap().nets.iter().flat_map(|net| net.sheets.iter().flat_map(|sheet| sheet.leaves.iter())).map(|leaf| (leaf.id, leaf.parent.unwrap_or(leaf.id), leaf.sheet)).collect();
    assert!(leaves.len() > 3);
    let visible = s.net_navigator.as_ref().unwrap().visible_leaf_node(0).expect("the first item is shown");
    super::net_navigator::pick(&mut s, visible);
    assert_eq!(s.net_navigator.as_ref().unwrap().selected, Some(leaves[0].0));
    assert!(s.selected.contains(&leaves[0].1));
    s.run(Action::NextNetItem);
    assert_eq!(s.net_navigator.as_ref().unwrap().selected, Some(leaves[1].0));
    assert!(s.selected.contains(&leaves[1].1));
    s.run(Action::PreviousNetItem);
    s.run(Action::PreviousNetItem);
    assert_eq!(s.net_navigator.as_ref().unwrap().selected, Some(leaves[leaves.len() - 1].0), "the walk wraps from the first item to the last");
    let (id, _, sheet) = leaves[leaves.len() - 1];
    assert_eq!(s.sheets.as_ref().unwrap().current, sheet, "the sheet of the item {id} is shown");
}

#[test]
fn find_net_puts_the_net_of_the_selection_in_the_filter_and_lists_that_net_alone() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    s.run(Action::FindNetInNavigator);
    assert!(s.ui.toasts.iter().any(|toast| toast.detail == "No connected net selected."), "nothing is selected");
    let (name, id, sheet) = {
        let navigator = s.net_navigator.as_ref().unwrap();
        let net = navigator.nets.iter().find(|net| net.sheets.iter().any(|sheet| !sheet.leaves.is_empty())).unwrap();
        let leaf = net.sheets.iter().flat_map(|sheet| sheet.leaves.iter()).next().unwrap();
        (net.name.clone(), leaf.parent.unwrap_or(leaf.id), leaf.sheet)
    };
    s.go_to_sheet(sheet);
    s.set_selection(std::collections::HashSet::from([id]));
    s.run(Action::FindNetInNavigator);
    let navigator = s.net_navigator.as_ref().unwrap();
    assert!(navigator.nets.iter().any(|net| net.name == name), "{name} is listed");
    assert!(navigator.nets.len() < 40, "the filter {:?} narrows the list: {}", navigator.filter.text, navigator.nets.len());
}

#[test]
fn a_single_item_selected_on_the_canvas_selects_its_row_in_the_tree_and_opens_its_net_and_sheet() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let (id, parent) = {
        let navigator = s.net_navigator.as_ref().unwrap();
        let leaf = navigator.nets.iter().flat_map(|net| net.sheets.iter().flat_map(|sheet| sheet.leaves.iter())).find(|leaf| leaf.parent.is_some()).expect("a pin of a symbol is in the tree");
        (leaf.id, leaf.parent.unwrap())
    };
    assert!(s.net_navigator.as_ref().unwrap().selected.is_none());
    s.set_selection(std::collections::HashSet::from([parent]));
    let navigator = s.net_navigator.as_ref().unwrap();
    let chosen = navigator.selected.expect("the selection of the canvas selects a row");
    let leaf = navigator.nets.iter().flat_map(|net| net.sheets.iter().flat_map(|sheet| sheet.leaves.iter())).find(|leaf| leaf.id == chosen).unwrap();
    assert_eq!(leaf.parent.unwrap_or(leaf.id), parent, "the row belongs to the selected item");
    let shown = navigator.visible_leaf_node(0).is_some();
    assert!(shown, "the net and the sheet of the row are open");
    let _ = id;
    s.set_selection(std::collections::HashSet::new());
    assert_eq!(s.net_navigator.as_ref().unwrap().selected, Some(chosen), "an empty selection leaves the row");
}

#[test]
fn listing_the_nets_for_a_typed_filter_narrows_the_list() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    s.net_navigator.as_mut().unwrap().filter = rune::TextEdit::new("VCC");
    super::net_navigator::refresh(&mut s);
    assert!(s.net_navigator.as_ref().unwrap().nets.iter().all(|net| net.name.contains("VCC")), "the filter narrows the list");
}

#[test]
#[ignore = "time measure for the polish phase"]
fn listing_the_nets_for_a_typed_filter_takes_well_under_a_key_interval() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    s.net_navigator.as_mut().unwrap().filter = rune::TextEdit::new("VCC");
    let started = std::time::Instant::now();
    for _ in 0..5 {
        super::net_navigator::refresh(&mut s);
    }
    let each = started.elapsed() / 5;
    assert!(each < std::time::Duration::from_millis(250), "a refresh for one key takes {each:?}");
}
