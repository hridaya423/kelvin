use super::{BoardScene, Inputs, ViewOptions};

#[test]
fn a_nearly_straight_arc_track_builds_a_scene() {
    let board = kelvin_engine::pcb::parse_board(include_str!("nearly_straight_arc.kicad_pcb")).expect("the board parses");
    BoardScene::build(&board, &Inputs::default(), ViewOptions::default(), 2e-5);
}
