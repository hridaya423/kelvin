use std::path::Path;

use super::keymap::Action;
use super::palette::form::{self, Form, Input};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const ACTION: &str = "pcbnew.ModuleEditor.createFootprint";

fn editor() -> Option<State> {
    Path::new(PIC).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.show_footprint_editor();
    Some(s)
}

fn slot(form: &Form, label: &str) -> &'static str {
    form.fields.iter().find(|field| field.label == label).unwrap_or_else(|| panic!("{label} is a parameter: {:?}", form.fields.iter().map(|field| field.label.clone()).collect::<Vec<_>>())).def.name
}

fn shown(form: &Form) -> Vec<String> {
    let values = form.values();
    form.fields.iter().filter(|field| field.def.name.starts_with('p') && !field.label.is_empty() && (form.dialog.unwrap().shown)(&values, field.def.name)).map(|field| field.label.clone()).collect()
}

fn page(s: &mut State, press: &str) {
    let button = s.palette.form.as_ref().unwrap().dialog.unwrap().buttons.iter().find(|button| button.label == press).unwrap();
    (button.press)(s);
}

#[test]
fn create_footprint_opens_the_wizard_with_pages_and_exports_the_built_footprint_to_the_editor() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    assert!(super::kicad_action::disabled(&s, ACTION).is_none());
    s.run(Action::Command(ACTION));
    let form = s.palette.form.as_mut().expect("the wizard opens");
    assert_eq!(form.name, "footprint.wizard");
    form.choose("wizard", "SOIC");
    (form.dialog.unwrap().changed)(form, "wizard");
    let first = shown(form);
    assert!(first.iter().all(|label| label.starts_with("Pads: ")) && first.iter().any(|label| *label == "Pads: pad count (integer)"), "{first:?}");
    let count = slot(form, "Pads: pad count (integer)");
    form.fill(count, "10");
    page(&mut s, "Next Page");
    let form = s.palette.form.as_ref().unwrap();
    let second = shown(form);
    assert!(second.iter().all(|label| label.starts_with("Body: ")) && !second.is_empty(), "{second:?}");
    page(&mut s, "Previous Page");
    page(&mut s, "Reset Parameters");
    let form = s.palette.form.as_mut().unwrap();
    let count = slot(form, "Pads: pad count (integer)");
    let Input::Text(edit) = &form.fields.iter().find(|field| field.def.name == count).unwrap().input else { panic!("a number is typed") };
    assert_eq!(edit.text, "24", "Reset Parameters brings back the default of the wizard");
    form.fill(count, "10");
    form::apply(&mut s);
    let open = s.footprint_editor.open.clone().expect("the exported footprint is open");
    assert!(open.ends_with(":SOIC-10"), "{open}");
    assert_eq!(s.ui.view, View::Footprint);
    let doc = s.footprint_document(&open).expect("the document exists");
    assert_eq!(s.engine.as_ref().unwrap().design().footprint(doc).pads.len(), 10);
}
