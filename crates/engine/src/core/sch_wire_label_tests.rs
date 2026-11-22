use serde_json::json;

use super::sch_import_tests::{call, project};

#[test]
fn a_wire_that_a_label_drives_gives_the_name_of_that_label_and_other_places_give_none() {
    let (_dir, mut engine) = project("wire-label-name");
    engine
        .apply_batch(&[
            call("wire.add", json!({ "document": "p.kicad_sch", "points": [[0, 0], [25_400_000, 0]] })),
            call("label.add", json!({ "document": "p.kicad_sch", "text": "SIG", "at": [0, 0] })),
            call("wire.add", json!({ "document": "p.kicad_sch", "points": [[0, 12_700_000], [25_400_000, 12_700_000]] })),
        ])
        .unwrap();
    let name = |at: [i64; 2]| engine.query("schematic.wire_label_name", &json!({ "document": "p.kicad_sch", "at": at })).unwrap()["name"].as_str().unwrap().to_owned();
    assert_eq!(name([12_700_000, 0]), "SIG");
    assert_eq!(name([25_400_000, 0]), "SIG");
    assert_eq!(name([12_700_000, 12_700_000]), "", "a wire that no label drives has no name");
    assert_eq!(name([12_700_000, 5_000_000]), "", "no wire under the point");
}
