use std::path::Path;

use super::keymap::Action;
use super::palette::form::Input;
use super::{State, View, open};

use crate::test_ref::pic_project as pic_path;

fn opened() -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.run(Action::SchEditTextAndGraphics);
    s
}

fn typed(s: &State, name: &str) -> String {
    let field = s.palette.form.as_ref().unwrap().fields.iter().find(|field| field.def.name == name).unwrap();
    match &field.input {
        Input::Text(edit) => edit.text.clone(),
        _ => panic!("{name} is not a text field"),
    }
}

