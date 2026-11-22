use std::path::Path;

use super::keymap::Action;
use super::{State, View};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board_state() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

#[test]
fn select_all_takes_every_footprint_and_every_loose_item_of_the_board_and_unselect_all_clears_the_selection() {
    let Some(mut s) = board_state() else { return };
    let (footprints, tracks, zones) = {
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        (board.footprints.iter().map(|f| f.uuid).collect::<Vec<_>>(), board.tracks.iter().map(|t| t.uuid()).collect::<Vec<_>>(), board.zones.iter().map(|z| z.uuid).collect::<Vec<_>>())
    };
    assert!(!footprints.is_empty() && !tracks.is_empty(), "the board has footprints and tracks");
    s.run(Action::SelectAll);
    assert!(footprints.iter().all(|id| s.selected.contains(id)), "every footprint is selected");
    assert!(tracks.iter().all(|id| s.selected.contains(id)), "every track is selected");
    assert!(zones.iter().all(|id| s.selected.contains(id)), "every zone is selected");
    assert!(s.selected.len() >= footprints.len() + tracks.len() + zones.len());
    s.run(Action::UnselectAll);
    assert!(s.selected.is_empty(), "unselect all clears the selection");
    assert!(s.doc.selection.is_none(), "the inspector has nothing to describe");
}

#[test]
fn grid_reset_origin_puts_the_grid_origin_of_the_board_back_to_zero() {
    let Some(mut s) = board_state() else { return };
    let origin = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.design.grid_origin;
    s.engine_call(kelvin_engine::core::Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [1_000_000, 2_000_000] }) });
    assert_eq!((origin(&s).x, origin(&s).y), (1_000_000, 2_000_000));
    s.run(Action::GridResetOrigin);
    assert_eq!((origin(&s).x, origin(&s).y), (0, 0));
}

#[test]
fn undo_takes_back_an_engine_edit_and_redo_puts_it_again() {
    let Some(mut s) = board_state() else { return };
    let origin = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.design.grid_origin.x;
    s.engine_call(kelvin_engine::core::Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [3_000_000, 0] }) });
    assert_eq!(origin(&s), 3_000_000);
    s.run(Action::Undo);
    assert_eq!(origin(&s), 0, "undo takes the origin back");
    s.run(Action::Redo);
    assert_eq!(origin(&s), 3_000_000, "redo sets it again");
}

#[test]
fn the_view_switch_actions_show_the_schematic_and_the_board() {
    let Some(mut s) = board_state() else { return };
    s.run(Action::ViewSchematic);
    assert_eq!(s.ui.view, View::Schematic);
    s.run(Action::ViewBoard);
    assert_eq!(s.ui.view, View::Board);
}

#[test]
fn select_all_in_the_schematic_selects_the_items_of_the_sheet() {
    let Some(mut s) = board_state() else { return };
    s.set_view(View::Schematic);
    s.run(Action::SelectAll);
    let shown = s.sheets.as_ref().unwrap().items.len();
    assert!(shown > 0 && !s.selected.is_empty(), "the sheet has items and they are selected");
    s.run(Action::UnselectAll);
    assert!(s.selected.is_empty());
}

#[test]
fn find_in_the_symbol_editor_opens_the_palette_in_the_search_mode() {
    let Some(mut s) = board_state() else { return };
    s.set_view(View::Symbol);
    s.run(Action::Find);
    assert!(s.ui.palette_open && s.ui.query.text == "@", "the palette opens with the search scope");
}
