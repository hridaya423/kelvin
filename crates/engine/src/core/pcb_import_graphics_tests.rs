use serde_json::json;

use crate::pcb::item::Drawing;

use super::pcb_item::{BoardItem, position};
use super::pcb_tests::{board, call, footprint};

const TWO_SQUARES: &str = r##"<svg width="20mm" height="10mm" viewBox="0 0 20 10"><rect x="2" y="2" width="4" height="4" fill="#ff0000"/><rect x="12" y="3" width="4" height="4" fill="#00ff00"/></svg>"##;

#[test]
fn imported_graphics_land_at_the_point_and_two_items_make_a_group() {
    let mut engine = board("import-graphics", &footprint(""));
    let dir = engine.design().dir.clone();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("two.svg"), TWO_SQUARES).unwrap();
    let before = engine.design().render(super::DocId::Board);

    engine.apply_batch(&[call("board.import_graphics", json!({ "layer": "Dwgs.User", "file": "two.svg", "at": [5_000_000, 6_000_000] }))]).unwrap();
    let board = engine.design().pcb();
    assert_eq!(board.groups.len(), 1);
    assert_eq!(board.groups[0].members.len(), 2);
    let positions: Vec<_> = board.drawings.iter().filter_map(|drawing| position(BoardItem::Drawing(drawing.clone()).as_ref())).collect();
    assert_eq!(positions.len(), 2);
    let top_left = positions.iter().min_by_key(|p| p.x).unwrap();
    assert_eq!((top_left.x, top_left.y), (5_000_000, positions.iter().find(|p| p.x == top_left.x).unwrap().y));
    assert!(board.drawings.iter().all(|drawing| matches!(drawing, Drawing::Shape(shape) if shape.layer.name() == "Dwgs.User")));

    engine.undo().unwrap();
    assert_eq!(engine.design().render(super::DocId::Board), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_import_refuses_a_bad_scale_a_wrong_type_and_an_empty_file() {
    let mut engine = board("import-graphics-refused", &footprint(""));
    let dir = engine.design().dir.clone();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("empty.svg"), r#"<svg width="10mm" height="10mm"></svg>"#).unwrap();
    std::fs::write(dir.join("a.dxf"), "0\nEOF\n").unwrap();
    for (file, scale, message) in [("empty.svg", 0.0, "positive"), ("a.png", 1.0, "no plugin"), ("a.dxf", 1.0, "No graphic items"), ("empty.svg", 1.0, "No graphic items")] {
        let refused = engine.apply_batch(&[call("board.import_graphics", json!({ "layer": "Dwgs.User", "file": file, "scale": scale }))]);
        assert!(format!("{refused:?}").contains(message), "{file} {scale}: {refused:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
