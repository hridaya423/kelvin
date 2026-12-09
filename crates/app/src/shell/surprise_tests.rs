use serde_json::json;

use super::plot_board_tests::board_copy;
use super::{State, View};

#[test]
fn a_footprint_edited_in_the_library_counts_as_unsaved_work() {
    let mut s = State::blank();
    s.install(super::open::open(std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    assert!(!s.unsaved_work(), "nothing is edited yet");
    let pad = s.footprint_editor.board.as_ref().unwrap().footprints[0].pads[1].uuid;
    s.engine_call(kelvin_engine::core::Call { command: "footprint_item.move".into(), args: json!({ "ids": [pad.to_string()], "dx": -1_270_000 }) });
    assert!(s.unsaved_work(), "the edit of a library footprint is unsaved work");
    assert!(super::hud::unsaved(&s), "the status line says so");
}


#[test]
fn quitting_with_a_dialog_open_says_why_the_window_stays() {
    let (directory, mut s) = board_copy("pf-ux-quit");
    s.run(super::keymap::Action::BoardSetup);
    assert!(super::leaving::holds(&s), "the open dialog holds the window");
    super::leaving::asked(&mut s, &mut rune::Tx::default());
    assert!(s.ui.toasts.iter().any(|toast| toast.title.contains("Close the open dialog") && toast.detail.contains("still open")), "the toast names the dialog as the reason");
    let _ = std::fs::remove_dir_all(&directory);
}
