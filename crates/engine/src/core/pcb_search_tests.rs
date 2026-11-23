use serde_json::{Value, json};

use super::pcb_tests::{board, call, footprint};

fn engine() -> super::Engine {
    let pads = "(pad \"1\" smd rect (at -5 0) (size 1 1) (layers \"F.Cu\") (net \"DATA\") (uuid \"cccccccc-0000-4000-8000-0000000000a1\"))";
    let mut engine = board("search", &footprint(pads));
    let texts = [
        "(gr_text \"Hello there\" (at 30 30) (layer \"F.SilkS\") (uuid \"cccccccc-0000-4000-8000-000000000301\") (effects (font (size 1 1) (thickness 0.15))))",
        "(gr_text \"Rev B\" (at 40 30) (layer \"B.SilkS\") (uuid \"cccccccc-0000-4000-8000-000000000302\") (effects (font (size 1 1) (thickness 0.15))))",
    ];
    for text in texts {
        engine.apply_batch(&[call("item.add", json!({ "document": "b.kicad_pcb", "text": text }))]).unwrap();
    }
    engine
}

fn found(engine: &super::Engine, tab: &str, query: &str) -> Vec<Vec<String>> {
    let reply = engine.query("board.search", &json!({ "tab": tab, "query": query })).unwrap();
    reply["rows"].as_array().unwrap().iter().map(|row| row["cells"].as_array().unwrap().iter().map(|cell: &Value| cell.as_str().unwrap().to_string()).collect()).collect()
}

#[test]
fn the_footprint_tab_lists_the_reference_value_layer_and_position_and_filters_by_any_field() {
    let engine = engine();
    let all = found(&engine, "footprints", "");
    assert_eq!(all.len(), 1);
    assert_eq!(&all[0][..5], ["R1", "10k", "F.Cu", "10.0000 mm", "10.0000 mm"]);
    assert_eq!(found(&engine, "footprints", "r1").len(), 1);
    assert_eq!(found(&engine, "footprints", "10K").len(), 1);
    assert_eq!(found(&engine, "footprints", "R*").len(), 1);
    assert!(found(&engine, "footprints", "zzz").is_empty());
}

#[test]
fn the_text_tab_lists_the_board_texts_and_the_nets_tab_names_the_class_and_the_unconnected_net() {
    let engine = engine();
    let texts = found(&engine, "text", "hello");
    assert_eq!(texts, [["Text", "Hello there", "F.Silkscreen", "30.0000 mm", "30.0000 mm"]]);
    assert_eq!(found(&engine, "text", "").len(), 2);
    let nets = found(&engine, "nets", "");
    assert_eq!(nets[0], ["No Net", ""]);
    assert!(nets.iter().any(|net| net[0] == "DATA" && net[1] == "Default"), "{nets:?}");
    assert_eq!(found(&engine, "nets", "dat").len(), 1);
}
