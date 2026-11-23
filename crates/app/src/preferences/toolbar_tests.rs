use kelvin_engine::settings::toolbar_settings::{ToolbarConfiguration, ToolbarItem};

use super::pages::{PAGES, Row};
use crate::shell::keymap::Action;
use crate::shell::toolbar_config::{Slot, ToolbarEditor, current_config, default_config, slots};
use crate::shell::State;

const VIA: &str = "pcbnew.InteractiveDrawing.via";
const SINGLE_TRACK: &str = "pcbnew.InteractiveRouter.SingleTrack";

fn page_of(editor: ToolbarEditor) -> usize {
    PAGES.iter().position(|page| page.rows.iter().any(|row| matches!(row, Row::Toolbars(found) if *found == editor))).unwrap_or_else(|| panic!("no Toolbars page for {editor:?}"))
}

fn opened(editor: ToolbarEditor) -> (State, usize) {
    let mut s = State::blank();
    s.open_preferences();
    let page = page_of(editor);
    s.preferences_page(page);
    (s, page)
}

fn actions(s: &State, editor: ToolbarEditor) -> Vec<Action> {
    slots(s, editor).into_iter().filter_map(|slot| if let Slot::Action(action) = slot { Some(action) } else { None }).collect()
}

fn customize(s: &mut State, page: usize) {
    let index = PAGES[page].rows.iter().position(|row| matches!(row, Row::Check("Customize toolbars", _))).expect("the page has the check box");
    s.preferences_toggle(page, index);
}

#[test]
fn the_present_strip_of_each_editor_is_the_default_configuration() {
    let s = State::blank();
    let board = default_config(&s, ToolbarEditor::Board);
    assert_eq!(board.items[0], ToolbarItem::Separator, "a gap separates the Select button from the first group");
    assert_eq!(board.items[1], ToolbarItem::Tool(SINGLE_TRACK.to_owned()));
    let tools = actions(&s, ToolbarEditor::Board);
    assert_eq!((tools.first(), tools.last(), tools.len()), (Some(&Action::RouteSingleTrack), Some(&Action::Measure), 12));
    let footprint = actions(&s, ToolbarEditor::Footprint);
    assert_eq!(footprint.first(), Some(&Action::PlacePad));
    assert_eq!(footprint.last(), Some(&Action::Measure));
    assert!(!actions(&s, ToolbarEditor::Schematic).is_empty());
    let gerber = default_config(&s, ToolbarEditor::Gerber);
    assert_ne!(gerber.items[0], ToolbarItem::Separator, "a view strip has no gap before its first group");
}

#[test]
fn a_stored_toolbar_changes_the_strip_only_while_customize_toolbars_is_on() {
    let mut s = State::blank();
    let mut custom = ToolbarConfiguration::default();
    custom.append_action(VIA).append_separator().append_spacer(10).append_action(SINGLE_TRACK);
    s.ui.toolbars.set_stored(ToolbarEditor::Board, Some(custom.clone()));
    assert_eq!(current_config(&s, ToolbarEditor::Board), default_config(&s, ToolbarEditor::Board), "the box is off");
    s.ui.toolbars.set_custom(ToolbarEditor::Board, true);
    assert_eq!(current_config(&s, ToolbarEditor::Board), custom);
    let board = slots(&s, ToolbarEditor::Board);
    assert!(matches!(board.as_slice(), [Slot::Action(Action::DrawVia), Slot::Gap, Slot::Spacer(10), Slot::Action(Action::RouteSingleTrack)]));
    assert_eq!(actions(&s, ToolbarEditor::Footprint), actions(&State::blank(), ToolbarEditor::Footprint), "the other editors keep their strip");
    s.ui.toolbars.set_stored(ToolbarEditor::Board, Some(ToolbarConfiguration { items: vec![ToolbarItem::Tool("no.such.action".to_owned()), ToolbarItem::Control("control.layer".to_owned()), ToolbarItem::Group { name: "g".to_owned(), items: vec![ToolbarItem::Tool(VIA.to_owned())] }] }));
    assert_eq!(actions(&s, ToolbarEditor::Board), vec![Action::DrawVia], "an unknown action and a control have no button and the items of a group show in line");
}

#[test]
fn the_page_edits_the_list_and_ok_stores_it_in_the_session_and_the_strip_follows() {
    let (mut s, page) = opened(ToolbarEditor::Board);
    let before = s.preferences.as_ref().unwrap().toolbar_items(ToolbarEditor::Board);
    assert_eq!(before.len(), default_config(&s, ToolbarEditor::Board).items.len());
    s.preferences_toolbar_select(1);
    s.preferences_toolbar_delete(ToolbarEditor::Board);
    assert_eq!(s.preferences.as_ref().unwrap().toolbar_items(ToolbarEditor::Board).len(), before.len() - 1, "Delete removes the selected item");
    s.preferences_toolbar_add(ToolbarEditor::Board, VIA);
    s.preferences_toolbar_separator(ToolbarEditor::Board);
    s.preferences_toolbar_spacer(ToolbarEditor::Board);
    let items = s.preferences.as_ref().unwrap().toolbar.working(ToolbarEditor::Board).items;
    assert_eq!(items[2], ToolbarItem::Tool(VIA.to_owned()), "an added action goes after the selected item");
    assert_eq!(items[3], ToolbarItem::Separator);
    assert_eq!(items[4], ToolbarItem::Spacer(12));
    s.preferences_toolbar_move(ToolbarEditor::Board, true);
    let items = s.preferences.as_ref().unwrap().toolbar.working(ToolbarEditor::Board).items;
    assert_eq!((&items[3], &items[4]), (&ToolbarItem::Spacer(12), &ToolbarItem::Separator), "Move up swaps the selected item with the one above");
    assert_eq!(s.ui.toolbars.stored(ToolbarEditor::Board), None, "nothing reaches the session before OK");
    customize(&mut s, page);
    s.preferences_ok();
    assert!(s.ui.toolbars.custom(ToolbarEditor::Board));
    assert_eq!(s.ui.toolbars.stored(ToolbarEditor::Board).map(|config| config.items.clone()), Some(items));
    assert!(actions(&s, ToolbarEditor::Board).contains(&Action::DrawVia));
}

#[test]
fn reset_to_defaults_drops_the_stored_toolbar_and_the_filter_lists_the_actions_of_the_editor() {
    let (mut s, page) = opened(ToolbarEditor::Schematic);
    s.preferences_toolbar_add(ToolbarEditor::Schematic, "common.Control.save");
    assert!(s.preferences.as_ref().unwrap().toolbar.draft.stored(ToolbarEditor::Schematic).is_some());
    s.preferences_toolbar_reset(ToolbarEditor::Schematic);
    assert!(s.preferences.as_ref().unwrap().toolbar.draft.stored(ToolbarEditor::Schematic).is_none());
    assert_eq!(s.preferences.as_ref().unwrap().toolbar_items(ToolbarEditor::Schematic).len(), default_config(&s, ToolbarEditor::Schematic).items.len());
    let toolbar = &mut s.preferences.as_mut().unwrap().toolbar;
    toolbar.filter = rune::TextEdit::new("wire");
    let hits = toolbar.hits(ToolbarEditor::Schematic);
    assert!(!hits.is_empty() && hits.len() <= super::toolbars::HITS);
    assert!(hits.iter().all(|(_, name)| name.to_lowercase().contains("wire")));
    assert!(!hits.iter().any(|(id, _)| id.starts_with("pcbnew.")), "an action of the PCB editor is not offered for the schematic");
    let _ = page;
}

#[test]
fn the_symbol_editor_toolbar_page_stores_its_strip_in_the_toolbars_file_and_the_strip_follows() {
    let (mut s, page) = opened(ToolbarEditor::Symbol);
    let before = actions(&s, ToolbarEditor::Symbol);
    assert_eq!((before.len(), before.last()), (11, Some(&Action::DeleteTool)), "the ten drawing tools and Delete lead the default strip");
    s.preferences_toolbar_select(1);
    s.preferences_toolbar_delete(ToolbarEditor::Symbol);
    s.preferences_toolbar_add(ToolbarEditor::Symbol, "common.Control.save");
    customize(&mut s, page);
    s.preferences_ok();
    let save = s.keymap.binds.iter().find(|bind| bind.id == "common.Control.save").map(|bind| bind.action).unwrap();
    let after = actions(&s, ToolbarEditor::Symbol);
    assert_eq!(after.len(), 11);
    assert!(after.contains(&save) && !after.contains(&before[0]), "the removed tool is gone and the added action shows");
    let directory = std::env::temp_dir().join(format!("kelvin-symbol-toolbars-{}", std::process::id()));
    s.ui.toolbars.save_to(&directory, ToolbarEditor::Symbol);
    let file = std::fs::read_to_string(directory.join("symbol_editor-toolbars.json")).unwrap();
    assert!(file.contains("common.Control.save"), "{file}");
    let _ = std::fs::remove_dir_all(&directory);
}
