use std::path::PathBuf;

use serde_json::json;

use crate::geom::V2;
use crate::pcb::layer::F_CU;
use crate::pcb::trigo::ANGLE_0;

use super::super::{Call, Engine};

const R: &str = "(footprint \"R\" (version 20241229) (generator \"pcbnew\") (layer \"F.Cu\") \
     (property \"Reference\" \"REF**\" (at 0 -2 0) (layer \"F.SilkS\") (uuid \"dddddddd-0000-4000-8000-000000000001\") \
     (effects (font (size 1 1) (thickness 0.15)))) \
     (property \"Value\" \"R\" (at 0 2 0) (layer \"F.Fab\") (uuid \"dddddddd-0000-4000-8000-000000000002\") \
     (effects (font (size 1 1) (thickness 0.15)))) \
     (attr smd) \
     (pad \"1\" smd rect (at -1 0) (size 1 1) (layers \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-000000000003\")) \
     (pad \"2\" smd rect (at 1 0) (size 1 1) (layers \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-000000000004\")))";

fn call(command: &str, args: serde_json::Value) -> Call {
    Call { command: command.to_string(), args }
}

fn project(name: &str) -> (Engine, PathBuf) {
    let dir = std::env::temp_dir().join(format!("kelvin-fp-export-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("test.pretty")).unwrap();
    std::fs::create_dir_all(dir.join("other.pretty")).unwrap();
    std::fs::write(dir.join("p.kicad_pro"), "{}").unwrap();
    std::fs::write(
        dir.join("fp-lib-table"),
        "(fp_lib_table (version 7) \
         (lib (name \"Test\") (type \"KiCad\") (uri \"${KIPRJMOD}/test.pretty\") (options \"\") (descr \"\")) \
         (lib (name \"Other\") (type \"KiCad\") (uri \"${KIPRJMOD}/other.pretty\") (options \"\") (descr \"\")))",
    )
    .unwrap();
    std::fs::write(dir.join("test.pretty").join("R.kicad_mod"), R).unwrap();
    let file = dir.join("p.kicad_pcb");
    std::fs::write(&file, crate::pcb::write_board(&crate::pcb::board::Board::default())).unwrap();
    (Engine::open(&file).unwrap(), dir)
}

#[test]
fn export_saves_a_rotated_back_side_footprint_as_the_library_holds_it_and_relinks_the_board() {
    let (mut engine, dir) = project("back");
    let run = |engine: &mut Engine, command: &str, args: serde_json::Value| engine.apply_batch(&[call(command, args)]);
    run(&mut engine, "board.place_footprint", json!({ "footprint": "Test:R", "at": [5_000_000, 6_000_000] })).unwrap();
    let id = engine.design().pcb().footprints[0].uuid.to_string();
    run(&mut engine, "board.set_footprint_properties", json!({ "selection": [id], "orientation": 90.0 })).unwrap();
    run(&mut engine, "item.set", json!({ "id": id, "property": "Reference", "value": "R7" })).unwrap();
    run(&mut engine, "board_item.flip", json!({ "ids": [id] })).unwrap();
    assert_ne!(engine.design().pcb().footprints[0].layer, F_CU);
    let before = engine.design().render(super::super::DocId::Board);

    let first = run(&mut engine, "board.export_footprints", json!({ "library": "Other" })).unwrap();
    assert_eq!(first.output[0]["footprints"], json!(["R"]));
    assert_eq!(engine.design().pcb().footprints[0].fpid.format(), "Test:R", "without relink the board keeps its library id");
    assert_eq!(engine.design().pcb().footprints[0].reference(), "R7");
    let written = engine.save().unwrap();
    assert!(written.contains(&dir.join("other.pretty").join("R.kicad_mod")), "{written:?}");
    let saved = crate::pcb::parse_footprint(&std::fs::read_to_string(dir.join("other.pretty").join("R.kicad_mod")).unwrap()).unwrap();
    assert_eq!((saved.layer, saved.orient, saved.reference()), (F_CU, ANGLE_0, "REF**"));
    let positions: Vec<V2> = saved.pads.iter().map(|pad| pad.pos).collect();
    assert_eq!(positions, [V2::new(-1_000_000, 0), V2::new(1_000_000, 0)]);
    let text = std::fs::read_to_string(dir.join("other.pretty").join("R.kicad_mod")).unwrap();
    assert!(!text.contains("(net ") && text.contains("(layers \"F.Cu\")"), "{text}");

    run(&mut engine, "board.export_footprints", json!({ "library": "Other", "relink": true })).unwrap();
    assert_eq!(engine.design().pcb().footprints[0].fpid.format(), "Other:R");
    engine.undo().unwrap();
    assert_eq!(engine.design().render(super::super::DocId::Board), before, "one undo step puts the board back");
    assert!(run(&mut engine, "board.export_footprints", json!({ "library": "Missing" })).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
