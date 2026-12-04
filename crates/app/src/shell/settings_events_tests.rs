use super::keymap::Action;
use super::kiway::{Frame, Mail};
use super::plot_board_tests::board_copy;
use super::View;
use crate::preferences::pages::{File, PAGES, Row};

#[test]
fn the_update_menu_event_shows_the_state_of_an_action_in_its_menu_row_at_once() {
    let Some((directory, mut s)) = board_copy("update-menu") else { return crate::test_skip::skipped() };
    s.set_view(View::Board);
    let before = super::palette::menubar::checked(&s, Action::ToggleGrid);
    assert!(before.is_some(), "the Show Grid row has a check mark");
    s.run(Action::ToggleGrid);
    assert_ne!(super::palette::menubar::checked(&s, Action::ToggleGrid), before, "the row follows the state without a refresh call");
    s.run(Action::ToggleGrid);
    assert_eq!(super::palette::menubar::checked(&s, Action::ToggleGrid), before);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_update_preferences_event_applies_an_accepted_preference_to_the_running_editors() {
    let Some((directory, mut s)) = board_copy("update-preferences") else { return crate::test_skip::skipped() };
    let (page, row) = PAGES
        .iter()
        .enumerate()
        .find_map(|(page, entry)| {
            (entry.file == File::Pcbnew).then(|| entry.rows.iter().position(|row| matches!(row, Row::Check("Highlight cross-probed nets", _))).map(|row| (page, row))).flatten()
        })
        .expect("the PCB page has the cross-probing rows");
    assert!(s.ui.pcbnew.base.params.cross_probing_auto_highlight);
    let named = s.doc.nets.iter().find(|net| net.code > 0 && net.pads > 1).map(|net| net.name.clone()).unwrap();
    s.open_preferences();
    s.preferences_page(page);
    s.preferences_toggle(page, row);
    s.preferences_ok();
    assert!(!s.ui.pcbnew.base.params.cross_probing_auto_highlight, "OK writes the value into the editor");
    let mut mail = format!("$NET: \"{named}\"");
    s.express_mail(Frame::Board, Mail::CrossProbe, &mut mail);
    assert_eq!(s.net, None, "the board ignores the net mail after the change");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_update_find_event_makes_the_next_search_count_the_items_that_are_left() {
    let Some((directory, mut s)) = board_copy("update-find") else { return crate::test_skip::skipped() };
    s.run(Action::Find);
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("R1");
    s.run(Action::FindNext);
    let total = s.last_output["hits"].as_array().map(Vec::len).expect("the search ran");
    assert!(total > 2);
    assert!(!s.selected.is_empty(), "the hit is selected");
    s.run(Action::Delete);
    s.run(Action::FindNext);
    let left = s.last_output["hits"].as_array().map(Vec::len).expect("the search ran again");
    assert_eq!(left, total - 1, "the hit that was deleted is no longer found");
    let _ = std::fs::remove_dir_all(&directory);
}
