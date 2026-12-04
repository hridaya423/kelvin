use rune::PointerButton;

use super::palette::menu::{Pick, Row};
use super::palette::menubar;
use super::right_drag_tests::board;
use super::{State, View};

fn press(rt: &mut rune::Runtime<State>, key: &str) {
    let rect = super::layout_tests::rect_of(rt, key);
    let at = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
    rt.button_down(at.0, at.1, PointerButton::Primary);
    rt.button_up(at.0, at.1, PointerButton::Primary);
    rt.frame(1.0 / 60.0);
}

#[test]
fn no_view_tab_is_lit_while_the_manager_covers_the_board_and_a_press_on_any_tab_returns_to_it() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    let lit = |rt: &rune::Runtime<State>| super::layout_tests::rect_of(rt, "view-indicator")[2];
    assert!(lit(&rt) > 0.0, "the board tab is lit over the board");
    rt.update(|s: &mut State, _| s.run(super::keymap::Action::ProjectManager));
    rt.frame(1.0 / 60.0);
    assert_eq!(lit(&rt), 0.0, "the manager covers the board: no tab is lit");
    press(&mut rt, "view-Board");
    assert!(!rt.state.manager.shown, "the tab of the view that was open still leaves the manager");
    assert!(lit(&rt) > 0.0);
}

fn picks(rows: &[Row], out: &mut Vec<Pick>) {
    for row in rows {
        match row {
            Row::Item { pick, .. } => out.push(pick.clone()),
            Row::Submenu { rows, .. } => picks(rows, out),
            Row::Separator => {}
        }
    }
}

fn longest(rows: &[Row]) -> usize {
    rows.iter().map(|row| if let Row::Submenu { rows, .. } = row { rows.len().max(longest(rows)) } else { 0 }).max().unwrap_or(0)
}

#[test]
fn the_selection_menu_is_a_row_of_small_groups_that_repeat_nothing_of_the_other_menus() {
    let mut s = State::blank();
    let mut problems = Vec::new();
    for view in [View::Board, View::Schematic, View::Symbol, View::Footprint] {
        s.set_view(view);
        let rows = menubar::bar_rows(&s);
        let Some(Row::Submenu { rows: selection, .. }) = rows.iter().find(|row| matches!(row, Row::Submenu { title: "Selection", .. })) else { continue };
        let mut others = Vec::new();
        for row in rows.iter().filter(|row| !matches!(row, Row::Submenu { title: "Selection", .. })) {
            picks(std::slice::from_ref(row), &mut others);
        }
        let mut own = Vec::new();
        picks(selection, &mut own);
        let repeated: Vec<&Pick> = own.iter().filter(|pick| others.contains(pick)).collect();
        if !repeated.is_empty() {
            problems.push(format!("{view:?}: the Selection menu repeats {repeated:?}"));
        }
        if selection.len() > 20 {
            problems.push(format!("{view:?}: {} entries at the top of the Selection menu", selection.len()));
        }
        if longest(selection) > 26 {
            problems.push(format!("{view:?}: a group of the Selection menu has {} entries", longest(selection)));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_empty_gerber_view_shows_no_tool_strip() {
    let mut s = State::blank();
    s.set_view(View::Gerber);
    assert!(super::gerbview::strip::row_of(&s).is_none());
}
