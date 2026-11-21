use std::path::Path;

use super::keymap::Action;
use super::palette::form::Input;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).parent().filter(|directory| directory.is_dir())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.run(Action::SchEditTextAndGraphics);
    Some(s)
}

fn typed(s: &State, name: &str) -> String {
    let field = s.palette.form.as_ref().unwrap().fields.iter().find(|field| field.def.name == name).unwrap();
    match &field.input {
        Input::Text(edit) => edit.text.clone(),
        _ => panic!("{name} is not a text field"),
    }
}

#[test]
fn the_length_controls_show_their_unit_beside_the_value() {
    let Some(s) = opened() else { return };
    let form = s.palette.form.as_ref().unwrap();
    for name in ["text_size", "line_width", "junction_size"] {
        let field = form.fields.iter().find(|field| field.def.name == name).unwrap();
        assert!(field.unit(form.units).is_some(), "{name} shows a unit");
    }
}

#[test]
fn the_filters_come_back_when_the_dialog_opens_again() {
    let Some(mut s) = opened() else { return };
    let form = s.palette.form.as_mut().unwrap();
    for (name, text) in [("filter_field_name", "Val*"), ("filter_reference", "R*"), ("filter_symbol", "Device:*"), ("filter_net", "GND")] {
        assert!(form.fill(name, text));
    }
    crate::dialogs::remember(&mut s);
    s.palette.form = None;
    s.run(Action::SchEditTextAndGraphics);
    for (name, text) in [("filter_field_name", "Val*"), ("filter_reference", "R*"), ("filter_symbol", "Device:*"), ("filter_net", "GND")] {
        assert_eq!(typed(&s, name), text, "{name} is remembered");
    }
}
