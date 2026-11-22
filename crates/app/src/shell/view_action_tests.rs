use super::keymap::Action;
use super::model::Units;
use super::{BOARD, State, View};

#[test]
fn toggle_units_switches_between_millimetres_and_mils() {
    let mut s = State::blank();
    s.doc.cursor.units = Units::Mm;
    s.run(Action::ToggleUnits);
    assert_eq!(s.doc.cursor.units, Units::Mil);
    s.run(Action::ToggleUnits);
    assert_eq!(s.doc.cursor.units, Units::Mm);
}

#[test]
fn grid_next_and_grid_previous_step_through_the_grids_of_the_view_and_wrap() {
    let mut s = State::blank();
    s.set_view(View::Board);
    let count = s.ui.grids[BOARD].len();
    assert!(count > 2, "the board has a list of grids");
    s.ui.grid[BOARD] = 0;
    s.run(Action::GridNext);
    assert_eq!(s.ui.grid[BOARD], 1);
    s.run(Action::GridPrev);
    assert_eq!(s.ui.grid[BOARD], 0);
    s.run(Action::GridPrev);
    assert_eq!(s.ui.grid[BOARD], count - 1, "the previous grid of the first one is the last one");
    s.run(Action::GridNext);
    assert_eq!(s.ui.grid[BOARD], 0, "the next grid of the last one is the first one");
}
