use serde_json::json;

use super::pcb_tests::{board, call, footprint};
use super::*;

fn model(path: &str) -> String {
    format!("(model \"{path}\" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0)))")
}

#[test]
fn migrate_lists_missing_vrml_models_with_ranked_step_files_and_replaces_them_in_one_step() {
    let dir = std::env::temp_dir().join(format!("kelvin-migrate-3d-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let shapes = dir.join("Resistor_SMD.3dshapes");
    std::fs::create_dir_all(&shapes).unwrap();
    std::fs::write(shapes.join("R_0603.step"), b"ISO-10303-21;\n").unwrap();
    std::fs::write(dir.join("present.wrl"), b"#VRML V2.0 utf8\n").unwrap();
    let root = dir.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
    let wanted = format!("{root}/Resistor_SMD.3dshapes/R_0603.wrl");
    let text = format!("{} {} {}", model(&wanted), model(&format!("{root}/present.wrl")), model(&format!("{root}/other.step")));
    let mut engine = board("migrate-3d", &footprint(&text));

    let listed = engine.query("board.migrate_3d_models", &json!({ "search_directories": [root.clone()] })).unwrap();
    let missing = listed["missing"].as_array().unwrap();
    assert_eq!(missing.len(), 1, "a present WRL and a STEP model are not listed: {listed}");
    assert_eq!(missing[0]["filename"], wanted);
    let candidates = missing[0]["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0]["score"], 1000);
    let target = candidates[0]["path"].as_str().unwrap().to_owned();
    assert!(target.ends_with("R_0603.step"), "{target}");

    let none = engine.query("board.migrate_3d_models", &json!({})).unwrap();
    assert!(none["missing"][0]["candidates"].as_array().unwrap().is_empty(), "without the folder no file is found");

    let before = engine.design().render(DocId::Board);
    let outputs = engine.apply_batch(&[call("board.migrate_3d_models_apply", json!({ "replacements": [{ "from": wanted, "to": target }] }))]).unwrap();
    assert!(format!("{outputs:?}").contains("\"replaced\":1") || format!("{outputs:?}").contains("replaced"), "{outputs:?}");
    let filenames: Vec<&str> = engine.design().pcb().footprints[0].models.iter().map(|model| model.filename.as_str()).collect();
    assert!(filenames[0].ends_with("Resistor_SMD.3dshapes/R_0603.step"), "{filenames:?}");
    assert!(filenames[1].ends_with("present.wrl") && filenames[2].ends_with("other.step"), "the other models stay: {filenames:?}");
    let after = engine.query("board.migrate_3d_models", &json!({})).unwrap();
    assert!(after["missing"].as_array().unwrap().is_empty(), "{after}");
    engine.undo().unwrap();
    assert_eq!(engine.design().render(DocId::Board), before);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn automatic_migration_replaces_each_missing_model_by_its_best_candidate_and_leaves_the_others() {
    let dir = std::env::temp_dir().join(format!("kelvin-migrate-3d-auto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Capacitor_SMD.3dshapes")).unwrap();
    std::fs::write(dir.join("Capacitor_SMD.3dshapes").join("C_0603.step"), b"ISO-10303-21;\n").unwrap();
    let root = dir.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
    let text = format!("{} {}", model(&format!("{root}/Capacitor_SMD.3dshapes/C_0603.wrl")), model(&format!("{root}/Unrelated/Thing.wrl")));
    let mut engine = board("migrate-3d-auto", &footprint(&text));

    let without_folder = engine.apply_batch(&[call("board.migrate_3d_models_apply", json!({ "automatic": true }))]).unwrap();
    assert!(format!("{without_folder:?}").contains("replaced"), "{without_folder:?}");
    assert!(engine.design().pcb().footprints[0].models.iter().all(|model| model.filename.ends_with(".wrl")), "no folder, no candidate");

    engine.apply_batch(&[call("board.migrate_3d_models_apply", json!({ "automatic": true, "search_directories": [root] }))]).unwrap();
    let filenames: Vec<&str> = engine.design().pcb().footprints[0].models.iter().map(|model| model.filename.as_str()).collect();
    assert!(filenames[0].ends_with("Capacitor_SMD.3dshapes/C_0603.step"), "{filenames:?}");
    assert!(filenames[1].ends_with("Unrelated/Thing.wrl"), "a model without a candidate stays: {filenames:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
