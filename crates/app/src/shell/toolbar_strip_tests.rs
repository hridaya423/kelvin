use std::path::Path;

use kelvin_engine::settings::toolbar_settings::ToolbarConfiguration;

use super::keymap::Action;
use super::layout_tests::{rect_of, runtime};
use super::toolbar_config::ToolbarEditor;
use super::{State, View, open};

const VIA: &str = "pcbnew.InteractiveDrawing.via";
const SINGLE_TRACK: &str = "pcbnew.InteractiveRouter.SingleTrack";
const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_board_strip_draws_the_buttons_of_the_stored_toolbar_in_its_order() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut rt = runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Board);
        let mut custom = ToolbarConfiguration::default();
        custom.append_action(VIA).append_spacer(30).append_action(SINGLE_TRACK).append_action("common.Control.save");
        s.ui.toolbars.set_stored(ToolbarEditor::Board, Some(custom));
        s.ui.toolbars.set_custom(ToolbarEditor::Board, true);
    });
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    let names = State::blank();
    let key = |action: Action| format!("board-tool-{}", names.keymap.binding(action).name);
    let via = rect_of(&rt, &key(Action::DrawVia));
    let track = rect_of(&rt, &key(Action::RouteSingleTrack));
    assert_eq!(track[0] - (via[0] + via[2]), 34.0, "the spacer of 30 px and the two gaps of 2 px of the strip separate the two buttons");
    assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some(key(Action::DrawLine).as_str())), "a button that the toolbar lacks is not drawn");
}
