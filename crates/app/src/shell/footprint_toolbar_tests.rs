use std::path::Path;

use kelvin_engine::action::find_action;
use rune::Tx;

use super::board_strip::{FLYOUT, FOOTPRINT_GROUPS};
use super::palette::menu::{Pick, Row, flyout_rows, pick};
use super::tools;
use super::{State, open};

use crate::test_ref::pic_project as pic_path;
const DOCUMENT: &str = "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm";

const NOT_DRAWN_YET: [&str; 1] = [
    "pcbnew.InteractiveDrawing.ruleArea",
];

fn loaded() -> State {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint(DOCUMENT.into(), true);
    s
}

fn items(rows: &[Row]) -> Vec<(&str, &Pick, Option<&'static str>)> {
    rows.iter()
        .flat_map(|row| match row {
            Row::Item { label, pick, disabled, .. } => vec![(label.as_str(), pick, *disabled)],
            Row::Submenu { rows, .. } => items(rows),
            Row::Separator => Vec::new(),
        })
        .collect()
}

fn choose(s: &mut State, id: &str) {
    let label = find_action(id).expect("KiCad has the action").get_menu_label();
    let rows = flyout_rows(s, &FLYOUT);
    let (_, chosen, disabled) = items(&rows).into_iter().find(|(shown, _, _)| *shown == label).unwrap_or_else(|| panic!("{label} is in the flyout"));
    assert!(disabled.is_none(), "{label} is off: {disabled:?}");
    let chosen = chosen.clone();
    pick(s, &chosen, &mut Tx::default());
}

#[test]
fn a_tool_of_the_footprint_editor_starts_or_its_entry_says_why_not() {
    let mut s = loaded();
    for group in FOOTPRINT_GROUPS {
        for action in group {
            s.run(*action);
            assert!(s.tools.active.is_some(), "{} starts its tool", s.keymap.binding(*action).id);
            tools::cancel(&mut s);
        }
    }
    for id in ["common.Interactive.deleteTool", "pcbnew.InteractiveDrawing.setAnchor"] {
        choose(&mut s, id);
        assert!(s.tools.active.is_some(), "{id} starts its tool");
        tools::cancel(&mut s);
    }
    let rows = flyout_rows(&s, &FLYOUT);
    let recorded: Vec<&str> = NOT_DRAWN_YET.iter().map(|id| find_action(id).unwrap().get_menu_label()).collect();
    let found: Vec<&str> = items(&rows).into_iter().filter(|(_, _, disabled)| disabled.is_some_and(|reason| reason.contains("footprint editor does not"))).map(|(label, _, _)| label).collect();
    super::gap_list::check("NOT_DRAWN_YET (shell/footprint_toolbar_tests.rs)", &recorded, &found);
}

