use serde_json::{json, Value};

use crate::pcb::board::Board;
use crate::sch::annotate::symbol_ref;
use crate::sch::field::FieldId;
use crate::sch::screen::SchItem;
use crate::sch::symbol::Symbol;

use super::design::DocId;
use super::pcb_tests::call;
use super::Engine;

const FONT: &str = "(effects (font (size 1.27 1.27)))";
const SHEET: &str = "aaaaaaaa-0000-4000-8000-0000000000ff";

fn symbol(reference: &str, value: &str, uuid: u32) -> String {
    format!(
        "(symbol (lib_id \"Device:R\") (at 50.8 {y} 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) \
         (uuid \"aaaaaaaa-0000-4000-8000-0000000000{uuid}\") (property \"Reference\" \"{reference}\" (at 53.34 {y} 90) {FONT}) \
         (property \"Value\" \"{value}\" (at 50.8 {y} 90) {FONT}) (property \"MPN\" \"x{reference}\" (at 50.8 {y} 0) {FONT}) \
         (instances (project \"t\" (path \"/{SHEET}\" (reference \"{reference}\") (unit 1)))))",
        y = 20 + uuid
    )
}

fn footprint(fpid: &str, reference: &str, value: &str, path: &str, attributes: &str, extra: &str, uuid: u32) -> String {
    let text = |name: &str, text: &str, n: u32| {
        format!("(property \"{name}\" \"{text}\" (at 0 0 0) (layer \"F.SilkS\") (uuid \"cccccccc-0000-4000-8000-0000000{uuid:02}{n:02}\") (effects (font (size 1 1) (thickness 0.15))))")
    };
    format!(
        "(footprint \"{fpid}\" (layer \"F.Cu\") (uuid \"bbbbbbbb-0000-4000-8000-0000000000{uuid:02}\") (at 10 10) {} {} {extra} {path} {attributes})",
        text("Reference", reference, 1),
        text("Value", value, 2)
    )
}

fn open(name: &str) -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-back-annotate-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.kicad_pro"), "{}").unwrap();
    std::fs::write(
        dir.join("t.kicad_sch"),
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{SHEET}\") (paper \"A4\") \
             (lib_symbols (symbol \"Device:R\" (exclude_from_sim no) (in_bom yes) (on_board yes) (property \"Reference\" \"R\" (at 0 0 0) {FONT}) \
             (property \"Value\" \"R\" (at 0 0 0) {FONT}))) {} {} (embedded_fonts no))\n",
            symbol("R1", "10k", 20),
            symbol("R2", "10k", 21),
        ),
    )
    .unwrap();
    let base = crate::pcb::write_board(&Board::default());
    let footprints = [
        footprint("Resistor_SMD:R_0603", "R1", "22k", &format!("(path \"/aaaaaaaa-0000-4000-8000-000000000020\")"), "(attr smd dnp)", "", 1),
        footprint(
            "Resistor_SMD:R_0805",
            "R9",
            "10k",
            "(path \"/aaaaaaaa-0000-4000-8000-000000000021\")",
            "",
            "(property \"MPN\" \"q\" (at 0 0 0) (layer \"F.Fab\") (uuid \"cccccccc-0000-4000-8000-000000000377\") (effects (font (size 1 1) (thickness 0.15))))",
            2,
        ),
        footprint("Resistor_SMD:R_0603", "R7", "1k", "(path \"/aaaaaaaa-0000-4000-8000-000000000099\")", "", "", 3),
        footprint("Resistor_SMD:R_0603", "R8", "1k", "", "", "", 4),
    ]
    .join(" ");
    let board = format!("{} {footprints})\n", base.trim_end().strip_suffix(')').expect("a board file ends with a parenthesis"));
    std::fs::write(dir.join("t.kicad_pcb"), board).unwrap();
    Engine::open(&dir.join("t.kicad_pro")).unwrap()
}

fn symbols(engine: &Engine) -> Vec<Symbol> {
    engine
        .design()
        .schematic()
        .screens[0]
        .screen
        .items
        .iter()
        .filter_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol.clone()),
            _ => None,
        })
        .collect()
}

fn text(symbol: &Symbol, id: FieldId) -> String {
    symbol.fields.iter().find(|field| field.id == id).map(|field| field.text.text.clone()).unwrap_or_default()
}

fn messages(outputs: &[Value]) -> Vec<String> {
    outputs[0]["messages"].as_array().unwrap().iter().map(|row| format!("{}: {}", row["severity"].as_str().unwrap(), row["message"].as_str().unwrap())).collect()
}

#[test]
fn back_annotation_gives_symbols_the_reference_footprint_value_attributes_and_fields_of_their_footprints() {
    let mut engine = open("apply");
    let before = engine.design().render(DocId::Screen(0));
    let outputs = engine.apply_batch(&[call("schematic.update_from_board", json!({}))]).unwrap();
    let rows = messages(&outputs.output);
    for expected in [
        "warning: Footprint 'R8' has no assigned symbol.",
        "action: Change R1 footprint assignment from '' to 'Resistor_SMD:R_0603'.",
        "action: Change R1 value from '10k' to '22k'.",
        "action: Change R1 'Do not populate' from 'false' to 'true'.",
        "action: Delete R1 field 'MPN.'",
        "action: Change R2 reference designator to 'R9'.",
        "action: Change R2 footprint assignment from '' to 'Resistor_SMD:R_0805'.",
        "action: Change R2 field 'MPN' value to 'q'.",
        "error: Cannot find symbol for footprint 'R7'.",
    ] {
        assert!(rows.contains(&expected.to_string()), "{expected}\n{rows:#?}");
    }
    assert_eq!(rows.first().unwrap(), "warning: Footprint 'R8' has no assigned symbol.", "heads come first in the order of reporting");
    assert_eq!(rows.last().unwrap(), "error: Cannot find symbol for footprint 'R7'.", "tails come last");
    assert_eq!(outputs.output[0]["changes"], 7);

    let all = symbols(&engine);
    let (first, second) = (&all[0], &all[1]);
    assert_eq!((text(first, FieldId::Footprint), text(first, FieldId::Value), first.dnp), ("Resistor_SMD:R_0603".to_string(), "22k".to_string(), true));
    assert!(first.field_by_name("MPN").is_none(), "a field that the footprint lacks is deleted");
    assert_eq!(symbol_ref(second, &engine.design().schematic().hierarchy[0].path), "R9");
    assert_eq!(text(second, FieldId::Reference), "R9", "the field of the sheet shown follows the instance");
    assert_eq!(second.fields[second.field_by_name("MPN").unwrap()].text.text, "q");

    engine.undo().unwrap();
    assert_eq!(engine.design().render(DocId::Screen(0)), before, "one undo step takes the whole update back");
}

#[test]
fn a_dry_run_reports_and_changes_nothing_and_each_option_limits_the_update() {
    let mut engine = open("options");
    let before = engine.design().render(DocId::Screen(0));
    let dry = engine.apply_batch(&[call("schematic.update_from_board", json!({ "dry_run": true }))]).unwrap();
    assert_eq!(dry.output[0]["changes"], 7);
    assert_eq!(engine.design().render(DocId::Screen(0)), before);
    assert!(!engine.can_undo(), "a dry run stages nothing");

    let values_only = engine
        .apply_batch(&[call("schematic.update_from_board", json!({ "footprints": false, "references": false, "attributes": false, "other_fields": false, "dry_run": true }))])
        .unwrap();
    assert_eq!(messages(&values_only.output).iter().filter(|row| row.starts_with("action:")).count(), 1, "only the value of R1 changes");

    let relinked = engine.apply_batch(&[call("schematic.update_from_board", json!({ "relink_footprints": true, "dry_run": true }))]).unwrap();
    let rows = messages(&relinked.output);
    assert!(rows.iter().all(|row| !row.contains("reference designator")), "relinking by reference never changes references: {rows:#?}");
    assert!(rows.contains(&"error: Cannot find symbol for footprint 'R9'.".to_string()), "R9 matches no symbol by reference: {rows:#?}");

    let none = engine.apply_batch(&[call(
        "schematic.update_from_board",
        json!({ "footprints": false, "values": false, "references": false, "attributes": false, "other_fields": false }),
    )]);
    assert!(format!("{none:?}").contains("Select at least one property to back annotate."));
}
