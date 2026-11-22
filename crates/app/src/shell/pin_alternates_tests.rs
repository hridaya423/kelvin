use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::screen::SchItem;
use serde_json::json;

use super::model::ItemAction;
use super::palette::form;
use super::{State, View, open};
use crate::dialogs::sch::pin_alternates::{SYMBOL, sample_project as project};

fn opened(path: &std::path::Path) -> State {
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.set_selection([Kiid::parse(SYMBOL).unwrap()].into_iter().collect());
    s
}

fn alt_of(s: &State, number: &str) -> String {
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let screen = s.sheets.as_ref().unwrap().screen(schematic);
    screen
        .items
        .iter()
        .find_map(|item| match item {
            SchItem::Symbol(symbol) => symbol.pins.iter().find(|pin| pin.number == number).map(|pin| pin.alt.clone()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn pin_alternates_chooses_an_alternate_function_of_a_pin_that_has_some_and_is_offered_only_for_such_a_symbol() {
    let path = project("with", true);
    let mut s = opened(&path);
    assert!(s.doc.selection.as_ref().unwrap().actions.contains(&ItemAction::PinAlternates));
    s.item_action(ItemAction::PinAlternates);
    let form = s.palette.form.as_mut().expect("the dialog opens for a symbol with alternates");
    assert_eq!(form.pool.len(), 1, "only the pin with alternates is listed");
    let alternatives: Vec<String> = form.fields.iter().find(|f| f.def.name == "alt").unwrap().choices().iter().map(|c| c.as_str().unwrap().to_owned()).collect();
    assert_eq!(alternatives, ["PA0", "MOSI", "SDA"], "the base name first, then the alternates in name order");
    form.choose("alt", "SDA");
    form::check(&mut s);
    form::apply(&mut s);
    assert_eq!(alt_of(&s, "1"), "SDA", "{:?}", s.ui.toasts.last().map(|t| t.detail.clone()));
    assert_eq!(alt_of(&s, "2"), "");
    s.item_action(ItemAction::PinAlternates);
    let form = s.palette.form.as_mut().unwrap();
    assert_eq!(form.values().get("alt"), Some(&json!("SDA")), "the dialog starts at the pin's alternate");
    form.choose("alt", "PA0");
    form::apply(&mut s);
    assert_eq!(alt_of(&s, "1"), "", "the base name clears the alternate");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
    let path = project("without", false);
    let s = opened(&path);
    assert!(!s.doc.selection.as_ref().unwrap().actions.contains(&ItemAction::PinAlternates));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
