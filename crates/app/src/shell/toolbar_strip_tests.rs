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
        return crate::test_skip::skipped();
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

#[test]
fn the_toolbar_of_the_app_is_written_in_the_file_of_its_editor_and_read_back_and_a_reset_removes_it() {
    let directory = std::env::temp_dir().join(format!("kelvin-app-toolbars-{}", std::process::id()));
    let mut custom = ToolbarConfiguration::default();
    custom.append_action(VIA).append_spacer(30).append_action(SINGLE_TRACK);
    let mut written = super::toolbar_config::Toolbars::default();
    written.set_stored(ToolbarEditor::Board, Some(custom.clone()));
    written.set_stored(ToolbarEditor::Gerber, Some(custom.clone()));
    written.save_to(&directory, ToolbarEditor::Board);
    written.save_to(&directory, ToolbarEditor::Gerber);
    let text = std::fs::read_to_string(directory.join("pcbnew-toolbars.json")).expect("the board toolbar has its file");
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!((json["toolbars"][0]["name"].as_str(), json["toolbars"][0]["contents"][1]["type"].as_str()), (Some("RIGHT"), Some("SPACER")));
    assert!(directory.join("gerbview-toolbars.json").is_file());
    let mut read = super::toolbar_config::Toolbars::default();
    read.load_stored(&directory);
    assert_eq!(read.stored(ToolbarEditor::Board), Some(&custom));
    assert_eq!(read.stored(ToolbarEditor::Gerber), Some(&custom));
    assert_eq!(read.stored(ToolbarEditor::Schematic), None, "an editor without a file keeps the default");
    written.set_stored(ToolbarEditor::Board, None);
    written.save_to(&directory, ToolbarEditor::Board);
    let mut again = super::toolbar_config::Toolbars::default();
    again.load_stored(&directory);
    assert_eq!((again.stored(ToolbarEditor::Board), again.stored(ToolbarEditor::Gerber)), (None, Some(&custom)), "a reset drops the toolbar of one editor only");
    let _ = std::fs::remove_dir_all(&directory);
}
