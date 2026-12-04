use std::path::Path;

use crate::shell::keymap::Action;
use crate::shell::{State, View, open, tools};

const BOARD: &str = "D:/kelvin/ref/kicad/qa/data/pcbnew/issue22536.kicad_pcb";
const PIC: &str = "D:/kelvin/ref/kicad/demos/pic_programmer/pic_programmer.kicad_pcb";

fn opened(path: &str) -> Option<State> {
    let path = Path::new(path);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

#[test]
fn a_board_without_generators_opens_no_dialog() {
    let Some(mut s) = opened(PIC) else { return crate::test_skip::skipped() };
    s.run(Action::GeneratorsManager);
    assert!(s.generators_dialog.is_none());
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("The board has no generators."));
}

#[test]
fn the_dialog_has_one_page_with_the_count_in_its_title_and_selecting_rows_selects_the_generators_on_the_canvas() {
    let Some(mut s) = opened(BOARD) else { return crate::test_skip::skipped() };
    tools::place_tuning_patterns(&mut s, 2);
    s.run(Action::GeneratorsManager);
    assert!(s.generators_dialog.is_some(), "the dialog is open and the canvas stays usable");
    let tables = s.generators_tables();
    assert_eq!(tables.len(), 1, "one table for each generator name");
    assert_eq!(tables[0].name, "Tuning Pattern");
    let rows: Vec<_> = tables[0].rows.iter().map(|row| row.id).collect();
    assert!(rows.len() >= 2, "{} rows", rows.len());
    assert_eq!(s.generators_current_page().as_deref(), Some("Tuning Pattern"));

    s.generators_row(rows[0], false);
    assert_eq!(s.selected.iter().copied().collect::<Vec<_>>(), vec![rows[0]], "a plain click selects one generator");
    s.generators_row(rows[1], true);
    assert_eq!(s.selected.len(), 2, "an extending click adds the second row");
    assert!(s.selected.contains(&rows[0]) && s.selected.contains(&rows[1]));
    assert_eq!(s.generators_dialog.as_ref().unwrap().selected.len(), 2);
    s.generators_row(rows[0], true);
    assert_eq!(s.selected.iter().copied().collect::<Vec<_>>(), vec![rows[1]], "an extending click on a selected row takes it out");
    s.generators_row(rows[0], false);
    assert_eq!(s.selected.len(), 1, "a plain click replaces the selection");
}

#[test]
fn rebuild_this_type_regenerates_every_row_of_the_page_and_rebuild_all_regenerates_the_board() {
    let Some(mut s) = opened(BOARD) else { return crate::test_skip::skipped() };
    tools::place_tuning_patterns(&mut s, 2);
    s.open_generators_dialog();
    let before = s.generators_tables()[0].rows.len();
    s.ui.toasts.clear();
    s.generators_rebuild_type();
    assert!(s.ui.toasts.iter().all(|toast| toast.title != "Not done"), "the type rebuilds without an error: {:?}", s.ui.toasts.last().map(|t| t.detail.clone()));
    assert_eq!(s.selected.len(), before, "Rebuild this type selects every generator of the page, as `selectItems` does");
    s.ui.toasts.clear();
    s.generators_rebuild_all();
    assert!(s.ui.toasts.iter().all(|toast| toast.title != "Not done"), "all rebuild without an error: {:?}", s.ui.toasts.last().map(|t| t.detail.clone()));
    assert_eq!(s.generators_tables()[0].rows.len(), before);
    s.close_generators_dialog();
    assert!(s.generators_dialog.is_none());
}
