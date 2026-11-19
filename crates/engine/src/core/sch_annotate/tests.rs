use serde_json::{Value, json};

use crate::core::Engine;
use crate::core::sch_import_tests::{call, project, root_items, source_file};
use crate::sch::screen::SchItem;

/// The messages, the `changed` count and the number of recorded symbols of one applied command.
fn run(engine: &mut Engine, command: &str, args: Value) -> (Vec<String>, u64, usize) {
    let applied = engine.apply_batch(&[call(command, args)]).unwrap();
    let output = &applied.output[0];
    let lines = output["messages"].as_array().map_or_else(Vec::new, |lines| lines.iter().map(|line| line["message"].as_str().unwrap().to_string()).collect());
    (lines, output["changed"].as_u64().expect("the command returns changed"), applied.diff.modified.len())
}

fn messages(engine: &mut Engine, command: &str, args: Value) -> Vec<String> {
    run(engine, command, args).0
}

#[test]
fn annotation_records_every_symbol_as_kicad_and_counts_the_changed_ones() {
    let (_dir, mut engine) = project("annotate");
    engine
        .apply_batch(&[
            call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [50_800_000, 25_400_000] })),
            call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [25_400_000, 25_400_000] })),
            call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "74xx:74LS00", "at": [76_200_000, 25_400_000] })),
        ])
        .unwrap();
    engine.save().unwrap();
    assert!(engine.modified().is_empty());
    let unchanged = run(&mut engine, "schematic.annotate", json!({}));
    assert_eq!(unchanged, (vec!["Annotation complete.".to_string()], 0, 3), "KiCad's commit records every symbol of the scope");
    assert!(!engine.modified().is_empty(), "an annotation that changes nothing marks the schematic modified");
    assert_eq!(engine.undo().map(|undone| undone.diff.modified.len()), Some(3), "and makes an undo entry");

    let (lines, changed, recorded) = run(&mut engine, "annotation.clear", json!({}));
    assert_eq!(lines, ["Cleared annotation for R.", "Cleared annotation for R.", "Cleared annotation for 74LS00 (unit A)."]);
    assert_eq!((changed, recorded), (3, 3));
    let (lines, changed, recorded) = run(&mut engine, "annotation.clear", json!({}));
    assert_eq!((lines.len(), changed, recorded), (0, 0, 3), "a cleared schematic: no message, no change, every symbol recorded");

    let (lines, changed, _) = run(&mut engine, "schematic.annotate", json!({}));
    assert_eq!(lines, ["Annotated R as R1.", "Annotated R as R2.", "Annotated 74LS00 (unit A) as U1A.", "Annotation complete."]);
    assert_eq!(changed, 3);

    let (lines, changed, _) = run(&mut engine, "schematic.annotate", json!({ "reset": true, "method": "sheet_x100" }));
    assert_eq!(lines, ["Updated R from R1 to R101.", "Updated R from R2 to R102.", "Updated 74LS00 (unit A) from U1A to U101A.", "Annotation complete."]);
    assert_eq!(changed, 3);
    let renumbered = run(&mut engine, "annotation.increment", json!({ "first": "R102", "all_sheets": true }));
    assert_eq!(renumbered, (Vec::new(), 1, 1), "an increment modifies only the references that it renumbers, as KiCad's does");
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
