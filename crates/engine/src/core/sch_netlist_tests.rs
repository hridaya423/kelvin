use serde_json::json;

use crate::jobs::SchNetlistFormat;
use crate::sch::netlist::export_file;

use super::sch_import_tests::{call, project};

#[test]
fn a_symbol_inside_a_rule_area_that_is_excluded_from_simulation_leaves_the_spice_netlist() {
    let (dir, mut engine) = project("rule-area-sim");
    let place = |x: i64| call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [x, 25_400_000] }));
    engine.apply_batch(&[place(25_400_000), place(101_600_000)]).unwrap();
    engine.save().unwrap();
    let file = dir.join("p.kicad_sch");
    let spice = |engine_file: &std::path::Path| export_file(engine_file, SchNetlistFormat::Spice, &[]).unwrap();
    let before = spice(&file);
    assert!(before.contains("R1 ") && before.contains("R2 "), "{before}");

    let area = "(rule_area (exclude_from_sim yes) (in_bom yes) (on_board yes) (dnp no) (polyline (pts (xy 88.9 12.7) (xy 114.3 12.7) (xy 114.3 38.1) (xy 88.9 38.1)) \
                (stroke (width 0) (type dash)) (fill (type none)) (uuid \"eeeeeeee-0000-4000-8000-0000000000b1\")))";
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replacen("(sheet_instances", &format!("{area} (sheet_instances"), 1)).unwrap();
    let after = spice(&file);
    assert!(after.contains("R1 ") && !after.contains("R2 "), "the resistor in the area is left out:\n{after}");
}

#[test]
fn the_operating_point_text_variable_of_a_pin_gives_dashes_for_a_model_pin_and_a_question_mark_for_another() {
    let (dir, mut engine) = project("op-pin");
    engine.apply_batch(&[call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [25_400_000, 25_400_000] }))]).unwrap();
    engine
        .apply_batch(&[call(
            "symbol.set_fields",
            json!({ "edits": [{ "reference": "R1", "field": "Note", "value": "${OP}|${OP:1}|${OP:2}|${OP:3}|${OP:power}|${OP.2V}" }] }),
        )])
        .unwrap();
    engine.save().unwrap();
    let xml = export_file(&dir.join("p.kicad_sch"), SchNetlistFormat::KicadXml, &[]).unwrap();
    assert!(xml.contains("<field name=\"Note\">--|--|--|?|--|--</field>"), "{xml}");
}
