use serde_json::json;

use super::pcb_tests::{board, footprint};

#[test]
fn export_specctra_dsn_names_the_output_path_and_places_the_footprint() {
    let pad = "(pad \"1\" smd rect (at 1 0) (size 1 1) (layers \"F.Cu\") (uuid \"cccccccc-0000-4000-8000-000000000002\"))";
    let engine = board("specctra-dsn", &footprint(pad));

    let default = engine.query("board.export_specctra_dsn", &json!({})).unwrap();
    let text = default["text"].as_str().unwrap();
    assert!(text.lines().next().unwrap().ends_with("b.dsn\""), "{text}");
    assert!(text.contains("(place R1 10000 -10000 front 0 (PN 10k))"), "{text}");
    assert!(text.contains("(pin Rect[T]Pad_1000.000000x1000.000000_um 1 1000 0)"), "{text}");

    let named = engine.query("board.export_specctra_dsn", &json!({ "path": "D:/out/routed.dsn" })).unwrap();
    assert!(named["text"].as_str().unwrap().starts_with("(pcb D:/out/routed.dsn\n"));
    assert!(named["errors"].is_array());
}
