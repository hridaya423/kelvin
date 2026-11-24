use super::increment_string;

#[test]
fn increment_string_steps_the_last_number_and_keeps_its_width() {
    assert_eq!(increment_string("D0", 1).as_deref(), Some("D1"));
    assert_eq!(increment_string("A09B", 1).as_deref(), Some("A10B"));
    assert_eq!(increment_string("BUS7_2", 3).as_deref(), Some("BUS7_5"));
    assert_eq!(increment_string("007", 1).as_deref(), Some("008"));
    assert_eq!(increment_string("99", 1).as_deref(), Some("100"));
    assert_eq!(increment_string("CLK", 1).as_deref(), Some("CLK"));
    assert_eq!(increment_string("", 1).as_deref(), Some(""));
    assert_eq!(increment_string("R0", -1), None);
}

const SYMBOL: &str = "dddddddd-1111-4000-8000-000000000001";
const PIN_1: &str = "dddddddd-1111-4000-8000-000000000002";

fn symbol_engine(name: &str) -> super::super::Engine {
    symbol_engine_with(name, "")
}

fn symbol_engine_with(name: &str, extra: &str) -> super::super::Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-sch-repeat-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("t.kicad_sch");
    let font = "(effects (font (size 1.27 1.27)))";
    let lib = format!(
        "(symbol \"Device:R\" (pin_names (offset 0)) (exclude_from_sim no) (in_bom yes) (on_board yes) \
         (property \"Reference\" \"R\" (at 2.032 0 90) {font}) (property \"Value\" \"R\" (at 0 0 90) {font}) \
         (symbol \"R_1_1\" (pin passive line (at 0 3.81 270) (length 1.27) (name \"~\" {font}) (number \"1\" {font})) \
         (pin passive line (at 0 -3.81 90) (length 1.27) (name \"~\" {font}) (number \"2\" {font}))))"
    );
    let symbol = format!(
        "(symbol (lib_id \"Device:R\") (at 50.8 50.8 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) \
         (uuid \"{SYMBOL}\") (property \"Reference\" \"R1\" (at 53.34 50.8 90) {font}) \
         (property \"Value\" \"10k\" (at 50.8 50.8 90) {font}) (pin \"1\" (uuid \"{PIN_1}\")) \
         (pin \"2\" (uuid \"dddddddd-1111-4000-8000-000000000003\")) \
         (instances (project \"t\" (path \"/dddddddd-1111-4000-8000-0000000000ff\" (reference \"R1\") (unit 1)))))"
    );
    std::fs::write(
        &file,
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") \
             (uuid \"dddddddd-1111-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols {lib}) {symbol} {extra} (embedded_fonts no))\n"
        ),
    )
    .unwrap();
    super::super::Engine::open(&file).unwrap()
}

fn repeated(annotate: bool) -> Vec<(String, (i32, i32), bool)> {
    let mut engine = symbol_engine(if annotate { "annotated" } else { "kept" });
    let call = super::super::Call { command: "item.repeat".to_string(), args: serde_json::json!({ "ids": [SYMBOL], "annotate": annotate }) };
    engine.apply_batch(&[call]).unwrap();
    let design = engine.design();
    let mut found: Vec<(String, (i32, i32), bool)> = design
        .screen(design.documents()[0])
        .items
        .iter()
        .filter_map(|item| match item {
            crate::sch::screen::SchItem::Symbol(symbol) => Some((
                symbol.instances[0].reference.clone(),
                (symbol.position.x / 12_700, symbol.position.y / 12_700),
                symbol.pins[0].uuid.to_string() == PIN_1,
            )),
            _ => None,
        })
        .collect();
    found.sort();
    found
}

#[test]
fn a_repeated_symbol_gets_new_pin_identifiers_and_the_next_reference() {
    assert_eq!(repeated(true), [("R1".to_string(), (40, 40), true), ("R2".to_string(), (40, 42), false)]);
    assert_eq!(repeated(false), [("R1".to_string(), (40, 40), true), ("R1".to_string(), (40, 42), false)]);
}

#[test]
fn a_repeated_group_copies_its_members_into_a_new_group() {
    let group = format!("(group \"G\" (uuid \"dddddddd-1111-4000-8000-0000000000aa\") (members \"{SYMBOL}\"))");
    let mut engine = symbol_engine_with("group", &group);
    let call = super::super::Call { command: "item.repeat".to_string(), args: serde_json::json!({ "ids": ["dddddddd-1111-4000-8000-0000000000aa", SYMBOL] }) };
    engine.apply_batch(&[call]).unwrap();
    let design = engine.design();
    let items = &design.screen(design.documents()[0]).items;
    let symbols = items.iter().filter(|item| matches!(item, crate::sch::screen::SchItem::Symbol(_))).count();
    let groups: Vec<&crate::sch::items::Group> = items.iter().filter_map(|item| match item { crate::sch::screen::SchItem::Group(group) => Some(group), _ => None }).collect();
    assert_eq!((symbols, groups.len()), (2, 2), "one symbol and one group more");
    let source = groups.iter().find(|group| group.uuid.to_string() == "dddddddd-1111-4000-8000-0000000000aa").unwrap();
    let copy = groups.iter().find(|group| group.uuid != source.uuid).unwrap();
    assert_eq!(copy.members.len(), 1);
    assert_ne!(copy.members, source.members, "the copy holds the copied symbol, not the source's");
}

fn symbol_count(engine: &super::super::Engine) -> usize {
    let design = engine.design();
    design.screen(design.documents()[0]).items.iter().filter(|item| matches!(item, crate::sch::screen::SchItem::Symbol(_))).count()
}

#[test]
fn a_saved_copy_repeats_after_its_source_is_deleted_and_undo_restores_the_saved_items_of_before() {
    let mut engine = symbol_engine("saved");
    let call = |command: &str, args: serde_json::Value| super::super::Call { command: command.to_string(), args };
    let name = engine.design().name(engine.design().documents()[0]).to_string();
    assert!(engine.apply_batch(&[call("item.repeat", serde_json::json!({ "document": name }))]).is_err(), "nothing is saved yet");
    engine.apply_batch(&[call("item.save_repeat", serde_json::json!({ "ids": [SYMBOL] }))]).unwrap();
    assert_eq!(engine.design().repeat_items.len(), 1);
    engine.apply_batch(&[call("item.delete", serde_json::json!({ "ids": [SYMBOL] }))]).unwrap();
    assert_eq!(symbol_count(&engine), 0);
    engine.apply_batch(&[call("item.repeat", serde_json::json!({ "document": name }))]).unwrap();
    assert_eq!(symbol_count(&engine), 1, "the saved copy was repeated");
    let repeated = engine.design().repeat_items[0].0.uuid();
    engine.apply_batch(&[call("item.repeat", serde_json::json!({ "document": name }))]).unwrap();
    assert_ne!(engine.design().repeat_items[0].0.uuid(), repeated, "the saved item is the newest copy");
    engine.undo().unwrap();
    assert_eq!(engine.design().repeat_items[0].0.uuid(), repeated, "undo restores the saved items of before");
    engine.undo().unwrap();
    engine.undo().unwrap();
    assert_eq!(engine.design().repeat_items[0].0.uuid().to_string(), SYMBOL, "the first save came back");
}
