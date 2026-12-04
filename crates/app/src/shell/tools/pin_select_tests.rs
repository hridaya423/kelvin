use std::path::Path;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::screen::SchItem;

use super::select::Modifiers;
use super::sheet::point;
use super::{Editor, SheetEditor};
use crate::shell::sheets::box_of;
use crate::shell::{SHEET, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.canvases[SHEET].points_per_nm = 0.01;
    Some(s)
}

fn free_pin(s: &State) -> Option<(Kiid, Kiid, V2)> {
    let sheets = s.sheets.as_ref()?;
    let screen = sheets.screen(s.engine.as_ref()?.design().schematic());
    let scene = &s.canvases[SHEET].scene;
    screen.items.iter().find_map(|item| {
        let SchItem::Symbol(symbol) = item else { return None };
        symbol.pins.iter().find_map(|pin| {
            let sub = sheets.subs.iter().find(|sub| sub.id == pin.uuid)?;
            let (lo, hi) = box_of(scene, &sub.handles)?;
            let at = V2::new(lo.x + (hi.x - lo.x) / 2, lo.y + (hi.y - lo.y) / 2);
            let alone = point(s, at, 6.0, Modifiers::default()).kept.iter().all(|candidate| candidate.id == pin.uuid);
            alone.then_some((symbol.uuid, pin.uuid, at))
        })
    })
}

#[test]
fn a_click_on_a_symbol_pin_selects_the_pin_and_a_click_on_the_body_selects_the_symbol() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let (symbol, pin, at) = free_pin(&s).expect("a symbol pin that nothing else covers");
    let picked = point(&s, at, 6.0, Modifiers::default());
    assert_eq!(picked.kept.iter().map(|candidate| candidate.id).collect::<Vec<_>>(), vec![pin], "the click takes the pin and not its symbol");
    assert!(picked.kept[0].label.starts_with("Symbol ") && picked.kept[0].label.contains(" Pin "), "{}", picked.kept[0].label);

    let sheets = s.sheets.as_ref().unwrap();
    let body = sheets.items.iter().find(|item| item.uuid == symbol).and_then(|item| box_of(&s.canvases[SHEET].scene, &item.handles)).unwrap();
    let centre = V2::new(body.0.x + (body.1.x - body.0.x) / 2, body.0.y + (body.1.y - body.0.y) / 2);
    let on_body = point(&s, centre, 6.0, Modifiers::default());
    assert!(on_body.kept.iter().all(|candidate| candidate.id != pin), "the middle of the symbol is not the pin");

    s.set_selection(std::iter::once(pin).collect());
    let moving = SheetEditor.moving(&s);
    assert_eq!(moving.ids, vec![symbol], "a move of one selected pin moves its symbol");
}

#[test]
fn the_pins_filter_off_leaves_the_symbol_under_a_click_on_its_pin() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let (symbol, pin, at) = free_pin(&s).expect("a symbol pin that nothing else covers");
    super::filter::turn_off(&mut s, &[super::filter::Row::Pins]);
    let picked = point(&s, at, 6.0, Modifiers::default());
    let ids: Vec<Kiid> = picked.kept.iter().map(|candidate| candidate.id).collect();
    assert!(!ids.contains(&pin) && ids.contains(&symbol), "{ids:?}");
}

fn lines(s: &State) -> Vec<(V2, V2)> {
    let screen = s.sheets.as_ref().unwrap().screen(s.engine.as_ref().unwrap().design().schematic());
    screen.items.iter().filter_map(|item| match item { SchItem::Line(line) => Some((line.start, line.end)), _ => None }).collect()
}

fn unconnected_pin(s: &mut State) -> Option<(Kiid, V2)> {
    let count = s.engine.as_ref()?.design().schematic().hierarchy.len();
    (0..count).find_map(|index| {
        s.go_to_sheet(index);
        let screen = s.sheets.as_ref()?.screen(s.engine.as_ref()?.design().schematic());
        screen.items.iter().find_map(|item| {
            let SchItem::Symbol(symbol) = item else { return None };
            let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
            kelvin_engine::sch::wires::symbol_pins(symbol, Some(lib)).into_iter().find_map(|pin| {
                let touched = screen.items.iter().any(|item| match item {
                    SchItem::Line(line) => line.start == pin.position || line.end == pin.position,
                    SchItem::NoConnect(flag) => flag.position == pin.position,
                    SchItem::Label(label) => label.text.pos == pin.position,
                    SchItem::Junction(junction) => junction.position == pin.position,
                    _ => false,
                });
                (!touched).then_some((pin.uuid, pin.position))
            })
        })
    })
}

fn pin_wire(s: &mut State, pin: Kiid) {
    s.set_selection(std::iter::once(pin).collect());
    crate::shell::palette::menu::pick(s, &crate::shell::palette::menu::Pick::PinHelper("wire"), &mut rune::Tx::default());
}

#[test]
fn pin_wire_starts_the_drag_of_the_new_wire_end_and_a_click_ends_it_in_one_undo_step() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let (pin, at) = unconnected_pin(&mut s).expect("a symbol pin with nothing on it");
    s.canvases[SHEET].set_viewport([1200.0, 800.0]);
    let before = lines(&s);
    pin_wire(&mut s, pin);
    let stub = lines(&s).into_iter().find(|line| !before.contains(line)).expect("the wire stub is added");
    assert_eq!(stub.0, at, "the stub starts on the pin");
    assert!(matches!(&s.tools.active, Some(super::Active::Move(m)) if m.pin_wiring() && m.keeps_connections()), "the drag tool runs on the new wire");
    assert_eq!(s.shown_selection().len(), 1, "the new wire is the selection");

    let target = stub.1 + V2::new(0, 25_400) + V2::new(25_400, 0);
    let point = super::screen(&s, target);
    super::edit::moved(&mut s, point, rune::Mods::default());
    super::edit::commit(&mut s);
    assert!(s.tools.active.is_none());
    let after = lines(&s);
    assert!(after.iter().any(|line| line.0 == at || line.1 == at), "the start stays on the pin");
    assert!(after.iter().any(|line| line.0 == target || line.1 == target), "the end of the wire is where the click was: {after:?}");
    assert!(s.history_apply(false).is_ok());
    assert_eq!(lines(&s), before, "one undo takes the wires away");
}

#[test]
fn escape_during_pin_wire_removes_the_new_wires() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let (pin, _) = unconnected_pin(&mut s).expect("a symbol pin with nothing on it");
    s.canvases[SHEET].set_viewport([1200.0, 800.0]);
    let before = lines(&s);
    pin_wire(&mut s, pin);
    assert_eq!(lines(&s).len(), before.len() + 1);
    super::cancel(&mut s);
    assert!(s.tools.active.is_none());
    assert_eq!(lines(&s), before, "cancel removes the wire stub");
}

fn symbol_field(s: &State, symbol: Kiid, index: usize) -> kelvin_engine::sch::field::Field {
    let screen = s.sheets.as_ref().unwrap().screen(s.engine.as_ref().unwrap().design().schematic());
    screen.items.iter().find_map(|item| match item {
        SchItem::Symbol(found) if found.uuid == symbol => Some(found.fields[index].clone()),
        _ => None,
    }).unwrap()
}

#[test]
fn a_click_on_a_symbol_field_takes_the_field_alone_and_r_and_delete_act_on_it_and_the_symbol_stays() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let sheets = s.sheets.as_ref().unwrap();
    let scene = &s.canvases[SHEET].scene;
    let (symbol, field, at) = sheets
        .subs
        .iter()
        .filter(|sub| sub.kind == "symbol field")
        .find_map(|sub| {
            let (lo, hi) = box_of(scene, &sub.handles)?;
            let at = V2::new(lo.x + (hi.x - lo.x) / 2, lo.y + (hi.y - lo.y) / 2);
            let picked = point(&s, at, 6.0, Modifiers::default());
            (picked.kept.len() == 1 && picked.kept[0].id == sub.id).then(|| (sheets.items[sub.owner].uuid, sub.id, at))
        })
        .expect("a symbol field that a click takes alone");
    let index = (0..16).find(|&k| kelvin_engine::sch::field::symbol_field_item_id(symbol, k) == field).unwrap();
    let picked = point(&s, at, 6.0, Modifiers::default());
    assert!(picked.kept[0].label.starts_with("Field "), "{}", picked.kept[0].label);

    s.set_selection(std::iter::once(field).collect());
    let moving = SheetEditor.moving(&s);
    assert_eq!(moving.ids, vec![field], "a move of a selected field moves the field alone");

    let before = symbol_field(&s, symbol, index);
    s.run(crate::shell::keymap::Action::Rotate);
    let turned = symbol_field(&s, symbol, index);
    assert_ne!(turned.text.angle, before.text.angle, "R turns the field text");
    assert_eq!(turned.text.pos, before.text.pos, "and the field stays");

    s.run(crate::shell::keymap::Action::Delete);
    assert!(!symbol_field(&s, symbol, index).text.visible, "Delete hides the field");
    let screen = s.sheets.as_ref().unwrap().screen(s.engine.as_ref().unwrap().design().schematic());
    assert!(screen.items.iter().any(|item| matches!(item, SchItem::Symbol(found) if found.uuid == symbol)), "the symbol stays");
}

#[test]
fn the_field_dialog_opens_for_a_lone_selected_field_and_the_selection_stays_the_field() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let field = s.sheets.as_ref().unwrap().subs.iter().find(|sub| sub.kind == "symbol field").expect("a symbol field").id;
    s.set_selection(std::iter::once(field).collect());
    crate::dialogs::sch::field_properties::open_field(&mut s, "Value");
    assert!(s.palette.form.is_some(), "the field dialog opens for the symbol of the selected field");
    assert_eq!(s.shown_selection(), vec![field], "the selection stays the field");
}
