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

#[test]
fn the_models_folder_is_made_only_when_the_models_are_copied() {
    let engine = super::pcb_tests::board("vrml-copy", &super::pcb_tests::footprint(""));
    let dir = std::env::temp_dir().join(format!("kelvin-vrml-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("b.wrl").to_string_lossy().into_owned();
    let run = |copy: bool| engine.query("board.export_vrml", &json!({ "path": path, "models_dir": "shapes3D", "copy_models": copy })).unwrap();
    run(false);
    assert!(!dir.join("shapes3D").exists(), "models that are embedded have no folder");
    run(true);
    assert!(dir.join("shapes3D").is_dir(), "copied models go to the folder of the path");
    std::fs::remove_dir_all(&dir).unwrap();
}
