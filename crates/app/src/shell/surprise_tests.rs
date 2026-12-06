use rune::TextEdit;
use serde_json::json;

use super::palette::{self, Target};
use super::plot_board_tests::board_copy;
use super::{BOARD, State, View};

#[test]
fn a_footprint_edited_in_the_library_counts_as_unsaved_work() {
    let (directory, mut s) = board_copy("pf-ux-footprint-unsaved");
    s.set_view(View::Schematic);
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    assert!(!s.unsaved_work(), "nothing is edited yet");
    let pad = s.footprint_editor.board.as_ref().unwrap().footprints[0].pads[1].uuid;
    s.engine_call(kelvin_engine::core::Call { command: "footprint_item.move".into(), args: json!({ "ids": [pad.to_string()], "dx": -1_270_000 }) });
    assert!(s.unsaved_work(), "the edit of a library footprint is unsaved work");
    assert!(super::hud::unsaved(&s), "the status line says so");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_palette_lists_the_nets_from_the_schematic_before_the_board_is_drawn_and_a_net_stays_on_its_sheet() {
    let (directory, mut s) = board_copy("pf-ux-nets");
    s.set_view(View::Schematic);
    let background = s.canvases[BOARD].scene.background;
    s.canvases[BOARD].scene = kelvin_render::Scene::new(background);
    assert!(!s.board_drawn(), "the board has not been drawn");
    let net = s.doc.nets.iter().find(|net| net.code > 0 && !net.name.is_empty()).expect("the design has nets").clone();
    s.ui.palette_open = true;
    s.ui.query = TextEdit::new(format!("#{}", net.name));
    let hits = palette::hits(&s);
    let hit = hits.iter().find(|hit| matches!(hit.target, Target::Net(code) if code == net.code)).expect("the net is listed");
    assert_eq!(palette::verb(&s, hit), "Highlight on the sheet");
    palette::go_to_net(&mut s, net.code);
    assert_eq!(s.ui.view, View::Schematic, "the schematic stays in view");
    assert_eq!(s.sheets.as_ref().unwrap().highlighted, net.name, "the net is highlighted on the sheet");
    let _ = std::fs::remove_dir_all(&directory);
}
