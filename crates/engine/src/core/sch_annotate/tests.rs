use serde_json::{Value, json};

use crate::core::Engine;
use crate::core::sch_import_tests::{call, project, root_items, source_file};
use crate::sch::screen::SchItem;

fn messages(engine: &mut Engine, command: &str, args: Value) -> Vec<String> {
    let applied = engine.apply_batch(&[call(command, args)]).unwrap();
    let lines = applied.output[0]["messages"].as_array().expect("the command returns its messages");
    lines.iter().map(|line| line["message"].as_str().unwrap().to_string()).collect()
}

fn modified(engine: &mut Engine, command: &str, args: Value) -> usize {
    engine.preview_batch(&[call(command, args)]).unwrap().modified.len()
}

#[test]
fn annotation_records_and_reports_only_the_references_that_change() {
    let (_dir, mut engine) = project("annotate");
    engine
        .apply_batch(&[
            call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [50_800_000, 25_400_000] })),
            call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [25_400_000, 25_400_000] })),
            call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "74xx:74LS00", "at": [76_200_000, 25_400_000] })),
        ])
        .unwrap();
    assert_eq!(modified(&mut engine, "schematic.annotate", json!({})), 0, "an annotated schematic records no symbol");
    assert_eq!(messages(&mut engine, "schematic.annotate", json!({})), ["Annotation complete."]);

    assert_eq!(
        messages(&mut engine, "annotation.clear", json!({})),
        ["Cleared annotation for R.", "Cleared annotation for R.", "Cleared annotation for 74LS00 (unit A)."]
    );
    assert_eq!(modified(&mut engine, "annotation.clear", json!({})), 0, "a cleared schematic records no symbol");

    assert_eq!(modified(&mut engine, "schematic.annotate", json!({})), 3);
    assert_eq!(
        messages(&mut engine, "schematic.annotate", json!({})),
        ["Annotated R as R1.", "Annotated R as R2.", "Annotated 74LS00 (unit A) as U1A.", "Annotation complete."]
    );

    let renumber = json!({ "reset": true, "method": "sheet_x100" });
    assert_eq!(
        messages(&mut engine, "schematic.annotate", renumber),
        ["Updated R from R1 to R101.", "Updated R from R2 to R102.", "Updated 74LS00 (unit A) from U1A to U101A.", "Annotation complete."]
    );
    assert_eq!(modified(&mut engine, "annotation.increment", json!({ "first": "R102", "all_sheets": true })), 1);
}

#[test]
fn clearing_a_selection_takes_the_selected_symbols_and_not_a_selected_group() {
    let (dir, mut engine) = project("clear-group");
    let source = source_file(&dir, &mut engine);
    std::fs::copy(&source, dir.join("beside.kicad_sch")).unwrap();
    engine
        .apply_batch(&[call("sheet.import", json!({ "document": "p.kicad_sch", "file": "beside.kicad_sch", "at": [76_200_000, 76_200_000] }))])
        .unwrap();
    let items = root_items(&engine);
    let group = items
        .iter()
        .find_map(|item| match item {
            SchItem::Group(group) => Some(group.clone()),
            _ => None,
        })
        .expect("the import makes a group");
    let loose = items
        .iter()
        .find(|item| matches!(item, SchItem::Symbol(_)) && !group.members.contains(&item.uuid()))
        .expect("the first resistor is outside the group")
        .uuid();
    let selection = json!({ "scope": "selection", "document": "p.kicad_sch", "ids": [group.uuid.to_string(), loose.to_string()] });
    assert_eq!(messages(&mut engine, "annotation.clear", selection), ["Cleared annotation for R."]);
    assert_eq!(
        messages(&mut engine, "schematic.annotate", json!({})),
        ["Annotated R as R1.", "Annotation complete."],
        "the grouped resistor kept R2"
    );
}
