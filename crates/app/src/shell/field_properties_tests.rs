use std::path::Path;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::common::{HAlign, VAlign};
use kelvin_engine::sch::screen::SchItem;
use serde_json::json;

use super::model::ItemAction;
use super::palette::form::{self, Input};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn schematic() -> Option<(State, Kiid)> {
    if !Path::new(PIC).is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let symbol = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen.items.iter().find_map(|item| if let SchItem::Symbol(symbol) = item { Some(symbol.uuid) } else { None }).unwrap()
    };
    s.set_selection([symbol].into_iter().collect());
    Some((s, symbol))
}

fn value_field(s: &State, id: Kiid) -> kelvin_engine::sch::field::Field {
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let screen = s.sheets.as_ref().unwrap().screen(schematic);
    screen
        .items
        .iter()
        .find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => symbol.fields.iter().find(|field| field.name == "Value").cloned(),
            _ => None,
        })
        .unwrap()
}

fn text(s: &State, name: &str) -> String {
    match &s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == name).unwrap().input {
        Input::Text(edit) => edit.text.clone(),
        _ => unreachable!(),
    }
}

#[test]
fn text_item_properties_edits_the_text_attributes_of_one_field_of_the_selected_symbol() {
    let Some((mut s, symbol)) = schematic() else { return crate::test_skip::skipped() };
    assert!(s.doc.selection.as_ref().unwrap().actions.contains(&ItemAction::FieldProperties));
    s.item_action(ItemAction::FieldProperties);
    let form = s.palette.form.as_mut().expect("the dialog opens for one symbol");
    assert_eq!(form.values().get("field"), Some(&json!("Reference")), "the first field is chosen");
    form.choose("field", "Value");
    let dialog = form.dialog.unwrap();
    (dialog.changed)(form, "field");
    let before = value_field(&s, symbol);
    assert_eq!(text(&s, "text"), kelvin_engine::sch::common::unescape_string(&before.text.text));
    form::check(&mut s);
    let form = s.palette.form.as_mut().unwrap();
    assert!(form.fields.iter().any(|f| f.def.name == "x"), "the position is part of the form");
    form.fill("text", "4k7");
    form.toggle("bold", true);
    form.toggle("show_name", true);
    form.choose("orientation", "vertical");
    form.choose("h_align", "right");
    form.choose("v_align", "top");
    form.fill("size", "2");
    form.fill("color", "#ff8000");
    form::check(&mut s);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "{:?}", s.ui.toasts.last().map(|t| t.detail.clone()));
    let after = value_field(&s, symbol);
    assert_eq!((after.text.text.as_str(), after.text.bold, after.show_name, after.text.angle), ("4k7", true, true, 90.0));
    assert_eq!(after.text.size.y, 20_000);
    assert_eq!((after.text.color.r, after.text.color.g, after.text.color.b), (1.0, 128.0 / 255.0, 0.0));
    let owner_free = (after.text.h_align, after.text.v_align);
    assert!(matches!(owner_free.0, HAlign::Left | HAlign::Right) && matches!(owner_free.1, VAlign::Top | VAlign::Bottom), "justified as chosen, possibly flipped by the symbol's orientation");
    assert!(!s.engine.as_ref().unwrap().design().screen(s.engine.as_ref().unwrap().design().documents()[0]).items.is_empty());
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(value_field(&s, symbol), before, "one undo step restores the field");
}

#[test]
fn text_item_properties_needs_one_selected_item() {
    let Some((mut s, _)) = schematic() else { return crate::test_skip::skipped() };
    s.set_selection(std::collections::HashSet::new());
    s.item_action(ItemAction::FieldProperties);
    assert!(s.palette.form.is_none());
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("Select one symbol, sheet or label first."));
}

fn field_names(s: &State, id: Kiid) -> Vec<String> {
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let screen = s.sheets.as_ref().unwrap().screen(schematic);
    screen
        .items
        .iter()
        .find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some(symbol.fields.iter().map(|field| field.display_name()).collect()),
            _ => None,
        })
        .unwrap()
}

fn press(s: &mut State, label: &str) {
    let dialog = s.palette.form.as_ref().unwrap().dialog.unwrap();
    (dialog.buttons.iter().find(|button| button.label == label).unwrap().press)(s);
}

#[test]
fn the_field_dialog_adds_a_user_field_to_the_symbol_and_deletes_it_and_keeps_the_mandatory_fields() {
    let Some((mut s, symbol)) = schematic() else { return crate::test_skip::skipped() };
    s.item_action(ItemAction::FieldProperties);
    let before = field_names(&s, symbol);
    press(&mut s, "Add Field");
    let after = field_names(&s, symbol);
    assert_eq!(after.len(), before.len() + 1);
    let added = after.last().unwrap().clone();
    assert_eq!(s.palette.form.as_ref().unwrap().values().get("field"), Some(&json!(added)), "the new field is the chosen one");
    assert_eq!(text(&s, "text"), "");
    press(&mut s, "Delete Field");
    assert_eq!(field_names(&s, symbol), before, "the added field is gone");
    s.palette.form.as_mut().unwrap().choose("field", "Value");
    press(&mut s, "Delete Field");
    assert_eq!(field_names(&s, symbol), before, "a mandatory field stays");
    assert!(s.ui.toasts.last().is_some_and(|t| t.detail.contains("The first 5 fields are mandatory.")));
}

#[test]
fn the_field_dialog_lists_the_template_fields_that_the_symbol_lacks_and_ok_adds_the_one_that_is_set() {
    let Some((mut s, symbol)) = schematic() else { return crate::test_skip::skipped() };
    s.engine_call(kelvin_engine::core::Call { command: "field_name_templates.set".into(), args: json!({ "templates": [{ "name": "MPN", "visible": true, "url": false }] }) });
    s.item_action(ItemAction::FieldProperties);
    let form = s.palette.form.as_mut().unwrap();
    assert_eq!(form.pool.len(), field_names(&s, symbol).len() + 1, "the template field is a row of the form");
    let form = s.palette.form.as_mut().unwrap();
    form.choose("field", "MPN");
    let dialog = form.dialog.unwrap();
    (dialog.changed)(form, "field");
    assert_eq!(text(&s, "text"), "");
    assert!(!field_names(&s, symbol).contains(&"MPN".to_string()), "the symbol has no such field before OK");
    let form = s.palette.form.as_mut().unwrap();
    form.fill("text", "RC0603");
    form::check(&mut s);
    form::apply(&mut s);
    assert!(field_names(&s, symbol).contains(&"MPN".to_string()), "{:?}", s.ui.toasts.last().map(|t| t.detail.clone()));
}

#[test]
fn text_item_properties_offers_the_unit_with_the_reference_of_a_multi_unit_symbol_and_sets_it() {
    let Some((mut s, _)) = schematic() else { return crate::test_skip::skipped() };
    let multi = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if screen.lib_symbols.get(&symbol.sch_symbol_library_name()).is_some_and(|lib| lib.unit_count > 1) => Some((symbol.uuid, symbol.unit)),
            _ => None,
        })
    };
    let (id, unit) = multi.expect("the first sheet of pic_programmer has a multi-unit symbol");
    s.set_selection([id].into_iter().collect());
    s.item_action(ItemAction::FieldProperties);
    let form = s.palette.form.as_mut().expect("the dialog opens");
    let dialog = form.dialog.unwrap();
    assert!((dialog.shown)(&form.values(), "unit"), "the reference field of a multi-unit symbol shows the unit");
    let choices: Vec<String> = form.fields.iter().find(|f| f.def.name == "unit").unwrap().choices().iter().filter_map(|c| c.as_str().map(str::to_owned)).collect();
    assert!(choices.len() > 1 && choices[0] == "A", "the units are listed by their display names: {choices:?}");
    assert_eq!(form.values().get("unit"), Some(&json!(choices[(unit - 1) as usize])), "the present unit is chosen");
    let other = (1..=choices.len() as i32).find(|n| *n != unit).unwrap();
    form.choose("unit", &choices[(other - 1) as usize]);
    form.choose("field", "Value");
    (dialog.changed)(form, "field");
    assert!(!(dialog.shown)(&form.values(), "unit"), "the value field has no unit");
    form.choose("field", "Reference");
    (dialog.changed)(form, "field");
    form.choose("unit", &choices[(other - 1) as usize]);
    form::check(&mut s);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "{:?}", s.ui.toasts.last().map(|t| t.detail.clone()));
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let screen = s.sheets.as_ref().unwrap().screen(schematic);
    let now = screen.items.iter().find_map(|item| match item {
        SchItem::Symbol(symbol) if symbol.uuid == id => Some(symbol.unit),
        _ => None,
    });
    assert_eq!(now, Some(other), "OK sets the unit of the symbol");
}

#[test]
fn the_footprint_button_of_text_item_properties_opens_the_chooser_and_the_choice_fills_the_footprint_field() {
    let Some((mut s, id)) = schematic() else { return crate::test_skip::skipped() };
    s.item_action(ItemAction::FieldProperties);
    let dialog = s.palette.form.as_ref().and_then(|form| form.dialog).expect("the dialog opens");
    let button = dialog.buttons.iter().find(|button| button.label == "Choose Footprint").expect("the form has the button");
    (button.press)(&mut s);
    assert!(s.chooser.is_none(), "another field than Footprint does not open the chooser");
    {
        let form = s.palette.form.as_mut().unwrap();
        form.choose("field", "Footprint");
        (dialog.changed)(form, "field");
    }
    (button.press)(&mut s);
    let chooser = s.chooser.as_mut().expect("the chooser opens over the dialog");
    assert!(chooser.footprints && chooser.for_field == Some("text"));
    chooser.filter = rune::TextEdit::new("R_0603");
    super::chooser::search_again(&mut s);
    let Some(chosen) = s.chooser.as_ref().and_then(|chooser| chooser.hits.first()).map(|hit| hit.lib_id.clone()) else { return crate::test_skip::skipped() };
    super::chooser::pick(&mut s, Some(0));
    assert!(s.chooser.is_none(), "the choice closes the chooser");
    assert_eq!(s.palette.form.as_ref().unwrap().values().get("text"), Some(&json!(chosen)), "the text of the field is the chosen footprint");
    form::check(&mut s);
    form::apply(&mut s);
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let screen = s.sheets.as_ref().unwrap().screen(schematic);
    let footprint = screen.items.iter().find_map(|item| match item {
        SchItem::Symbol(symbol) if symbol.uuid == id => symbol.fields.iter().find(|field| field.name == "Footprint").map(|field| field.text.text.clone()),
        _ => None,
    });
    assert_eq!(footprint, Some(chosen), "OK stores it in the Footprint field of the symbol");
}

#[test]
fn text_item_properties_disables_the_text_of_a_generated_field_and_enables_it_for_the_others() {
    let Some((mut s, id)) = schematic() else { return crate::test_skip::skipped() };
    s.engine_call(kelvin_engine::core::Call { command: "symbol.field_add".into(), args: json!({ "id": id.to_string(), "name": "${QUANTITY}" }) });
    s.item_action(ItemAction::FieldProperties);
    let read_only = |s: &State| s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == "text").unwrap().read_only;
    assert!(!read_only(&s), "the first field is the reference, an ordinary field");
    let dialog = s.palette.form.as_ref().unwrap().dialog.unwrap();
    let form = s.palette.form.as_mut().unwrap();
    form.choose("field", "${QUANTITY}");
    (dialog.changed)(form, "field");
    assert!(read_only(&s), "the text of a generated field is disabled");
    let form = s.palette.form.as_mut().unwrap();
    form.choose("field", "Value");
    (dialog.changed)(form, "field");
    assert!(!read_only(&s), "the text of the value field is enabled again");
}
