use std::path::PathBuf;

use crate::kiid::Kiid;
use crate::sch::lib_symbol::{LibItem, LibSymbol, Pin, PinOrientation, PinType};
use crate::sch::parse_symbol_lib;

use super::pins::synchronize_other_units;

fn corpus(path: &str) -> PathBuf {
    PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory")).join("kicad/qa/data/eeschema").join(path)
}

/// `loadQuadBuffer` of `test_issue25280_pin_sync_units.cpp`, with identifiers on the pins as the edit buffer gives them.
fn quad_buffer() -> LibSymbol {
    let text = std::fs::read_to_string(corpus("variants/pic_programmer.kicad_sym")).unwrap();
    let mut symbol = parse_symbol_lib(&text).unwrap().symbol("74LS125").unwrap().clone();
    for item in &mut symbol.items {
        item.set_uuid(Kiid::random());
    }
    symbol
}

fn pins(symbol: &LibSymbol) -> Vec<&Pin> {
    symbol.items.iter().filter_map(|item| if let LibItem::Pin(pin) = item { Some(pin) } else { None }).collect()
}

fn first_gate_input(symbol: &LibSymbol) -> Pin {
    pins(symbol)
        .into_iter()
        .find(|pin| pin.unit == 1 && pin.kind == PinType::Input && pin.orientation == PinOrientation::Right)
        .unwrap()
        .clone()
}

fn count_matching_pins(symbol: &LibSymbol, edited: &Pin) -> usize {
    pins(symbol)
        .into_iter()
        .filter(|pin| {
            pin.uuid != edited.uuid
                && pin.unit != edited.unit
                && pin.position == edited.position
                && pin.orientation == edited.orientation
                && pin.kind == edited.kind
                && pin.visible == edited.visible
                && pin.name == edited.name
        })
        .count()
}

fn edit(symbol: &mut LibSymbol, id: Kiid, change: impl FnOnce(&mut Pin)) {
    for item in &mut symbol.items {
        if let LibItem::Pin(pin) = item
            && pin.uuid == id
        {
            change(pin);
        }
    }
}

#[test]
fn common_to_all_units_removes_subsumed_pins() {
    let mut symbol = quad_buffer();
    let original = first_gate_input(&symbol);
    let before = pins(&symbol).len();
    let expected = count_matching_pins(&symbol, &original);
    assert!(expected > 0);
    edit(&mut symbol, original.uuid, |pin| pin.unit = 0);
    let removed = synchronize_other_units(&mut symbol, original.uuid, &original);
    assert_eq!(removed, expected);
    assert_eq!(pins(&symbol).len(), before - expected);
    assert_eq!(pins(&symbol).iter().filter(|pin| pin.position == original.position).count(), 1);
}

#[test]
fn per_unit_edit_propagates_without_removing() {
    let mut symbol = quad_buffer();
    let original = first_gate_input(&symbol);
    let before = pins(&symbol).len();
    let expected = count_matching_pins(&symbol, &original);
    assert!(expected > 0);
    let size = original.name_text_size + crate::sch::format::mils_to_iu(10.0);
    edit(&mut symbol, original.uuid, |pin| {
        pin.set_name("SYNCED");
        pin.name_text_size = size;
    });
    assert_eq!(synchronize_other_units(&mut symbol, original.uuid, &original), 0);
    assert_eq!(pins(&symbol).len(), before);
    let propagated: Vec<&Pin> = pins(&symbol).into_iter().filter(|pin| pin.uuid != original.uuid && pin.position == original.position).collect();
    assert_eq!(propagated.len(), expected);
    assert!(propagated.iter().all(|pin| pin.name == "SYNCED" && pin.name_text_size == size));
}
