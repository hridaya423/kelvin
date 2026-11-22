use super::board_outline::update_board_outline;
use crate::core::Engine;

fn board(edge: &str) -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-outline-area-{}-{}", edge.len(), std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("b.kicad_pcb"),
        format!(
            "(kicad_pcb (version 20260206) (generator \"pcbnew\") (generator_version \"10.0\") (general (thickness 1.6) (legacy_teardrops no)) (paper \"A4\") (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user)) (setup (pad_to_mask_clearance 0)){edge})\n"
        ),
    )
    .unwrap();
    Engine::open(&dir.join("b.kicad_pcb")).unwrap()
}

fn line(x1: i32, y1: i32, x2: i32, y2: i32) -> String {
    format!(" (gr_line (start {x1} {y1}) (end {x2} {y2}) (stroke (width 0.1) (type default)) (layer \"Edge.Cuts\"))")
}

#[test]
fn the_outline_area_is_the_filled_polygon_of_the_edge_cuts_and_empty_without_them() {
    let closed = board(&[line(0, 0, 20, 0), line(20, 0, 20, 10), line(20, 10, 0, 10), line(0, 10, 0, 0)].concat());
    let outline = update_board_outline(closed.design().pcb());
    assert_eq!(outline.outline_count(), 1);
    let bbox = outline.bbox(0);
    assert_eq!((bbox.width(), bbox.height()), (20_000_000, 10_000_000));

    let open = board(&[line(0, 0, 20, 0), line(20, 0, 20, 10)].concat());
    assert!(update_board_outline(open.design().pcb()).is_empty());
    assert!(update_board_outline(board("").design().pcb()).is_empty());
}
