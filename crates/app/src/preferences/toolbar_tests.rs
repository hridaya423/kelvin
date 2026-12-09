use kelvin_engine::settings::toolbar_settings::{ToolbarConfiguration, ToolbarItem};

use crate::shell::keymap::Action;
use crate::shell::toolbar_config::{Slot, ToolbarEditor, current_config, default_config, slots};
use crate::shell::State;

const VIA: &str = "pcbnew.InteractiveDrawing.via";
const SINGLE_TRACK: &str = "pcbnew.InteractiveRouter.SingleTrack";

fn actions(s: &State, editor: ToolbarEditor) -> Vec<Action> {
    slots(s, editor).into_iter().filter_map(|slot| if let Slot::Action(action) = slot { Some(action) } else { None }).collect()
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

