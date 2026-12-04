use std::fs;

use kelvin_engine::geom::V2;

use super::super::{BOARD, State, View, open};

#[test]
fn fitting_a_board_with_no_outline_frames_its_page_as_kicad_does() {
    let dir = std::env::temp_dir().join(format!("kelvin-empty-board-fit-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("empty.kicad_pro"), "{}\n").unwrap();
    fs::write(dir.join("empty.kicad_pcb"), "(kicad_pcb\n\t(version 20241229)\n\t(generator \"pcbnew\")\n\t(generator_version \"9.0\")\n\t(paper \"A4\")\n)\n").unwrap();
    let mut s = State::blank();
    s.install(open::open(&dir.join("empty.kicad_pro"), s.look(), None).unwrap());
    s.canvases[BOARD].set_viewport([1440.0, 900.0]);
    s.fit(View::Board, false);

    let page = V2::new(297_002_200, 210_007_200);
    let (center, zoom) = s.canvases[BOARD].framing(V2::ZERO, page, s.panel_insets(View::Board));
    assert_eq!(s.canvases[BOARD].destination(), (center, zoom));
    let _ = fs::remove_dir_all(dir);
}
