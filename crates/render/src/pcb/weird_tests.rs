use super::{BoardScene, Inputs, ViewOptions};

#[test]
fn a_nearly_straight_arc_track_builds_a_scene() {
    let board = kelvin_engine::pcb::parse_board(include_str!("nearly_straight_arc.kicad_pcb")).expect("the board parses");
    let scene = BoardScene::build(&board, &Inputs::default(), ViewOptions::default(), 2e-5);
    assert!(scene.bounds().is_some(), "the arc scene has bounds");
    let handles = scene.handles(super::ItemId::Track(0));
    assert!(!handles.is_empty(), "the arc track from (30,30) to (40,40) mm is painted");
    assert_eq!(scene.item_of(handles[0]), Some(super::ItemId::Track(0)));
}
