use kelvin_engine::core::Engine;
use kelvin_engine::core::design::DocId;
use kelvin_engine::pcb::track::BoardTrack;

use super::super::State;
use super::super::pcb::{Connected, Pcb};
use super::{layer_rows, board_page_source, open};
use kelvin_app::canvas::FIT_MARGIN;
use kelvin_render::pcb::{ViewOptions, Visibility};

const BOARD: &str = r#"(kicad_pcb (version 20241229) (generator "pcbnew") (generator_version "9.0")
  (general (thickness 1.6) (legacy_teardrops no))
  (paper "A4")
  (layers (0 "F.Cu" signal) (2 "B.Cu" signal) (25 "Edge.Cuts" user))
  (setup (pad_to_mask_clearance 0))
  (net 0 "")
  (net 1 "N1")
  (footprint "R" (layer "F.Cu") (uuid "cccccccc-0000-4000-8000-000000000001") (at 10 10)
    (property "Reference" "R1" (at 0 -2 0) (layer "F.Fab") (uuid "cccccccc-0000-4000-8000-000000000004") (effects (font (size 1 1) (thickness 0.15))))
    (property "Value" "10k" (at 0 0 0) (layer "F.Fab") (uuid "cccccccc-0000-4000-8000-000000000005") (effects (font (size 1 1) (thickness 0.15))))
    (property "Datasheet" "" (at 0 0 0) (layer "F.Fab") (hide yes) (uuid "cccccccc-0000-4000-8000-000000000006") (effects (font (size 1 1) (thickness 0.15))))
    (property "Description" "" (at 0 0 0) (layer "F.Fab") (hide yes) (uuid "cccccccc-0000-4000-8000-000000000007") (effects (font (size 1 1) (thickness 0.15))))
    (pad "1" thru_hole circle (at 0 0) (size 1.6 1.6) (drill 0.8) (layers "*.Cu") (remove_unused_layers yes) (net 1 "N1") (uuid "cccccccc-0000-4000-8000-000000000002")))
  (segment (start 10 10) (end 20 10) (width 0.25) (layer "F.Cu") (net 0) (uuid "dddddddd-0000-4000-8000-000000000001"))
  (via (at 20 10) (size 0.8) (drill 0.4) (layers "F.Cu" "B.Cu") (remove_unused_layers yes) (net 0) (uuid "dddddddd-0000-4000-8000-000000000002"))
  (gr_rect (start 0 0) (end 30 20) (stroke (width 0.1) (type solid)) (fill no) (layer "Edge.Cuts") (uuid "dddddddd-0000-4000-8000-000000000003"))
)
"#;

fn nets(board: &kelvin_engine::pcb::board::Board) -> Vec<i32> {
    board
        .tracks
        .iter()
        .map(|track| match track {
            BoardTrack::Track(t) => t.net,
            BoardTrack::Via(v) => v.net,
        })
        .collect()
}

#[test]
fn a_board_whose_connectivity_writes_a_net_opens_as_the_plain_engine_open_does() {
    let dir = std::env::temp_dir().join(format!("kelvin-open-net-write-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("b.kicad_pcb");
    std::fs::write(&file, BOARD).unwrap();
    std::fs::write(dir.join("b.kicad_pro"), "{}").unwrap();
    let parsed = kelvin_engine::pcb::parse_board(BOARD).unwrap();
    let s = State::blank();
    let opened = open(&dir.join("b.kicad_pro"), s.look(), None).unwrap();
    let plain = Engine::open(&dir.join("b.kicad_pro")).unwrap();
    assert_eq!(nets(&parsed), [0, 0], "the file gives the track and the via no net");
    assert_eq!(nets(plain.design().pcb()), [1, 1], "the connectivity build writes the pad's net to the track and the via");
    assert_eq!(nets(opened.engine.design().pcb()), nets(plain.design().pcb()), "the open writes the same nets");
    assert_eq!(opened.engine.design().render(DocId::Board), plain.design().render(DocId::Board), "the saved file is the same");
    let (_, board) = plain.design().board.as_ref().unwrap();
    let (drawing_sheet, file_name) = board_page_source(&plain);
    let (layers, active) = layer_rows(&plain);
    let look = s.look();
    let view = ViewOptions {
        palette: look.palette,
        theme: look.theme,
        display: look.display,
        hi_contrast_factor: look.hi_contrast_factor,
        visibility: Visibility { layers: super::super::pcb::visible_layers(&layers), ..Visibility::all() },
        active_layer: i32::from(active.0),
        drawing_sheet,
        file_name,
        ..ViewOptions::default()
    };
    let (mut pcb, mut scene) = Pcb::new(board, view, look.viewport, FIT_MARGIN);
    pcb.set_ratsnest_rules(&mut scene, super::super::ratsnest::Rules { global: look.ratsnest_global, mode: super::super::layers_panel::Appearance::from_engine(&plain).ratsnest_mode, curved: look.ratsnest_curved });
    pcb.connect(&mut scene, board, Connected::from_connectivity(board, plain.design().connectivity().unwrap()));
    let (_, opened_scene) = opened.pcb.as_ref().unwrap();
    assert_eq!(opened_scene.digest(), scene.digest(), "the scene is painted from the board with the written nets");
    let _ = std::fs::remove_dir_all(&dir);
}
