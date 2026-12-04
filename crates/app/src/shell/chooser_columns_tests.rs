use std::path::Path;

use super::keymap::Action;
use super::{State, View, chooser, chooser_columns, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    Some(s)
}

fn shown(s: &State) -> Vec<String> {
    chooser_columns::shown(s, s.chooser.as_ref().unwrap())
}

#[test]
fn select_columns_lists_the_available_columns_and_the_choice_changes_the_shown_columns_of_the_symbol_chooser() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    chooser::scene(&mut s, "resistor", false);
    assert_eq!(shown(&s), ["Item", "Description"], "the default columns");
    s.run(Action::SelectLibTreeColumns);
    let form = s.chooser.as_ref().unwrap().columns.as_ref().expect("the dialog opens");
    assert_eq!(form.rows, [("Item".to_owned(), true), ("Description".to_owned(), true)]);
    chooser_columns::toggle(&mut s, 1);
    chooser_columns::cancel(&mut s);
    assert_eq!(shown(&s), ["Item", "Description"], "Cancel keeps the columns");
    s.run(Action::SelectLibTreeColumns);
    chooser_columns::toggle(&mut s, 1);
    chooser_columns::ok(&mut s);
    assert!(s.chooser.as_ref().unwrap().columns.is_none());
    assert_eq!(shown(&s), ["Item"], "OK hides the unchecked column");
    assert_eq!(s.ui.eeschema.base.params.lib_tree_columns, ["Item"], "the choice is a setting of the schematic editor");
    assert!(s.ui.pcbnew.base.params.lib_tree_columns.is_empty(), "the footprint chooser keeps its own");
    s.run(Action::SelectLibTreeColumns);
    chooser_columns::select(&mut s, 1);
    chooser_columns::toggle(&mut s, 1);
    chooser_columns::move_by(&mut s, false);
    chooser_columns::ok(&mut s);
    assert_eq!(shown(&s), ["Item", "Description"], "the Item column stays first when it is moved down");
}

#[test]
fn the_header_menu_of_the_chooser_offers_select_columns_but_the_block_chooser_has_no_header_menu() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    chooser::scene(&mut s, "resistor", false);
    chooser_columns::menu(&mut s, [100.0, 100.0]);
    assert!(s.palette.menu.is_some(), "a right click on the header opens the menu");
    s.palette.menu = None;
    s.chooser.as_mut().unwrap().blocks = Some(chooser::Blocks { sheet: false, pool: Vec::new() });
    chooser_columns::menu(&mut s, [100.0, 100.0]);
    assert!(s.palette.menu.is_none());
    s.run(Action::SelectLibTreeColumns);
    assert!(s.chooser.as_ref().unwrap().columns.is_none());
}
