use serde_json::{json, Value};

use crate::core::{Call, Engine};

fn board_engine() -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-model3d-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("b.kicad_pcb");
    std::fs::write(&file, crate::pcb::write_board(&crate::pcb::board::Board::default())).unwrap();
    let mut engine = Engine::open(&file).unwrap();
    let outline = "(gr_rect (start 0 0) (end 20 10) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\") \
                   (uuid \"cccccccc-0000-4000-8000-000000000001\"))";
    let footprint = "(footprint \"R\" (layer \"F.Cu\") (uuid \"cccccccc-0000-4000-8000-000000000002\") (at 10 5) \
                     (pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\" \"F.Mask\" \"F.Paste\") \
                     (uuid \"cccccccc-0000-4000-8000-000000000003\")))";
    let add = |text: &str| Call { command: "item.add".into(), args: json!({ "document": "b.kicad_pcb", "text": text }) };
    engine.apply_batch(&[add(outline), add(footprint)]).unwrap();
    engine
}

fn assert_extent(shape: &Value, axis: usize, expected: (f64, f64)) {
    let values: Vec<f64> = shape["coords"].as_array().unwrap().iter().map(|p| p[axis].as_f64().unwrap()).collect();
    let actual = (values.iter().copied().fold(f64::MAX, f64::min), values.iter().copied().fold(f64::MIN, f64::max));
    assert!((actual.0 - expected.0).abs() < 1e-9 && (actual.1 - expected.1).abs() < 1e-9, "axis {axis}: {actual:?}");
}

#[test]
fn the_board_scene_is_in_mm_centred_with_one_shape_set_per_layer() {
    let scene = board_engine().query("board.model3d", &json!({})).unwrap();
    assert_eq!(scene["units"], "mm");
    let layers: Vec<&str> = scene["layers"].as_array().unwrap().iter().map(|l| l["layer"].as_str().unwrap()).collect();
    assert_eq!(layers, ["Board", "TopCopper", "TopPaste", "TopSolderMask", "BottomSolderMask"]);
    let layer = |name: &str| scene["layers"].as_array().unwrap().iter().find(|l| l["layer"] == name).unwrap()["shapes"].clone();
    let body = &layer("Board")[0];
    assert_extent(body, 0, (-10.0, 10.0));
    assert_extent(body, 1, (-5.0, 5.0));
    let copper = &layer("TopCopper")[0];
    assert_extent(copper, 0, (-0.5, 0.5));
    assert_extent(copper, 1, (-0.5, 0.5));
    assert_extent(copper, 2, (0.8, 0.8));
    assert_eq!(copper["triangles"].as_array().unwrap().len(), 6);
    assert_eq!(copper["normals"][0], json!([0.0, 0.0, 1.0]));
}
