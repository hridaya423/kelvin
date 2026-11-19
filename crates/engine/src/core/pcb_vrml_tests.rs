use serde_json::json;

use super::pcb_connectivity_tests::corpus_board;
use super::*;

fn vrml(engine: &Engine) -> String {
    engine.query("board.export_vrml", &json!({ "units": "mm" })).unwrap()["text"].as_str().unwrap().to_owned()
}

#[test]
fn the_vrml_export_follows_an_edit_that_is_not_saved() {
    let mut engine = corpus_board("demos/pic_programmer/pic_programmer.kicad_pcb");
    let before = vrml(&engine);
    let id = engine.design().pcb().footprints[0].uuid.to_string();
    let moved = Call { command: "item.move".to_string(), args: json!({ "ids": [id], "dx": 5_000_000, "dy": 0 }) };
    engine.apply_batch(&[moved]).unwrap();
    let after = vrml(&engine);
    assert_ne!(before, after);
    let saved = engine.save().unwrap();
    let path = saved.iter().find(|path| path.extension().is_some_and(|extension| extension == "kicad_pcb")).expect("the board was saved");
    assert_eq!(vrml(&Engine::open(path).unwrap()), after);
}
