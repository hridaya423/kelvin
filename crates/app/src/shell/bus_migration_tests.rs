use kelvin_engine::sch::screen::SchItem;

use super::palette::form;
use super::{State, View, open};
use crate::dialogs::sch::bus_migration::{self, sample_project as project};

fn opened(path: &std::path::Path) -> State {
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s
}

fn label_texts(s: &State) -> Vec<String> {
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let screen = s.sheets.as_ref().unwrap().screen(schematic);
    screen.items.iter().filter_map(|item| if let SchItem::Label(label) = item { Some(label.text.text.clone()) } else { None }).collect()
}

#[test]
fn migrate_buses_lists_the_buses_with_conflicting_labels_and_accept_name_gives_all_their_labels_the_chosen_name() {
    let path = project("conflict", &[("DATA[0..7]", "dddddddd-0000-4000-8000-000000000001"), ("ADR[0..7]", "dddddddd-0000-4000-8000-000000000002")]);
    let mut s = opened(&path);
    bus_migration::open(&mut s);
    let form = s.palette.form.as_ref().expect("the dialog opens when a bus needs migration");
    assert_eq!(form.pool.len(), 1);
    let values = form.values();
    assert!(values["entry"].as_str().unwrap().contains("DATA[0..7]") && values["entry"].as_str().unwrap().contains("ADR[0..7]"), "the entry names the conflicting labels");
    let proposals: Vec<String> = form.fields.iter().find(|f| f.def.name == "text").unwrap().choices().iter().map(|c| c.as_str().unwrap().to_owned()).collect();
    assert_eq!(proposals.len(), 2);
    assert_eq!(proposals.iter().map(String::as_str).collect::<std::collections::BTreeSet<_>>(), ["ADR[7..0]", "DATA[7..0]"].into_iter().collect(), "the proposals keep the width of the buses");
    s.palette.form.as_mut().unwrap().choose("text", &proposals[1]);
    form::apply(&mut s);
    assert!(s.palette.form.is_some(), "the dialog stays open as KiCad's does");
    assert!(label_texts(&s).iter().all(|text| *text == proposals[1]), "every label of the bus has the accepted name: {:?}", label_texts(&s));
    let form = s.palette.form.as_ref().unwrap();
    assert!(form.messages.iter().any(|(_, message)| message.contains("Updated")), "the status says Updated: {:?}", form.messages);
    assert_eq!(form.details.as_ref().unwrap().members().0, "Updated");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn migrate_buses_has_nothing_to_list_for_labels_of_one_text() {
    let path = project("same", &[("DATA[0..7]", "dddddddd-0000-4000-8000-000000000001"), ("DATA[0..7]", "dddddddd-0000-4000-8000-000000000002")]);
    let mut s = opened(&path);
    bus_migration::open(&mut s);
    assert!(s.palette.form.is_none());
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("No bus needs migration."));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
