use std::path::Path;

use serde_json::{Value, json};

use super::palette::form::{self, Input, Outcome};
use super::{State, open, select_footprints};
use crate::dialogs::pcb::{CREATE_ARRAY, MOVE_EXACT, OUTSET};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    Some(s)
}

fn args(s: &State) -> Value {
    s.palette.form.as_ref().expect("a form is open").call().args
}

fn fill(s: &mut State, name: &str, text: &str) {
    assert!(s.palette.form.as_mut().unwrap().fill(name, text), "{name} is a text field");
    form::check(s);
}

fn toggle(s: &mut State, name: &str, on: bool) {
    let form = s.palette.form.as_mut().unwrap();
    let field = form.fields.iter_mut().find(|f| f.def.name == name).unwrap();
    field.input = Input::Toggle(Some(on));
    let dialog = form.dialog.unwrap();
    (dialog.changed)(form, name);
    form::check(s);
}

fn error(s: &State, name: &str) -> Option<String> {
    s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == name).and_then(|f| f.error.clone())
}

#[test]
fn move_item_turns_polar_coordinates_into_the_offset_and_remembers_its_values() {
    let Some(mut s) = board() else { return };
    crate::dialogs::open(&mut s, &MOVE_EXACT);
    assert!(s.palette.form.is_none(), "without a selection the dialog does not open");
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("Select the items first."));

    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &MOVE_EXACT);
    let id = s.palette.form.as_ref().unwrap().ids[0].clone();
    assert_eq!(args(&s), json!({ "ids": [id], "dx": 0, "dy": 0, "angle": 0.0, "anchor": "item" }));
    fill(&mut s, "x", "1");
    fill(&mut s, "y", "2");
    toggle(&mut s, "polar", true);
    let form = s.palette.form.as_ref().unwrap();
    let text = |name: &str| match &form.fields.iter().find(|f| f.def.name == name).unwrap().input {
        Input::Text(edit) => edit.text.clone(),
        _ => unreachable!(),
    };
    assert_eq!((text("distance"), text("theta")), ("2.236068".to_owned(), "63.434949".to_owned()));
    assert_eq!(args(&s)["dx"], json!(1_000_000));
    assert_eq!(args(&s)["dy"], json!(2_000_000));

    toggle(&mut s, "polar", false);
    fill(&mut s, "x", "abc");
    assert_eq!(error(&s, "x").as_deref(), Some("The text is not a length."));
    assert!(matches!(s.palette.form.as_ref().unwrap().outcome, Outcome::Invalid));
    fill(&mut s, "x", "1");
    assert!(matches!(s.palette.form.as_ref().unwrap().outcome, Outcome::Preview(_)));
    form::apply(&mut s);
    assert!(s.palette.form.is_none() && !s.ui.palette_open);
    assert!(s.engine.as_ref().unwrap().can_undo());
    let saved = &s.palette.dialogs.as_ref().unwrap()["Move Item|pcb_editor"];
    assert_eq!((saved["x"].clone(), saved["y"].clone(), saved["polar"].clone()), (json!(1_000_000), json!(2_000_000), json!(false)));

    crate::dialogs::open(&mut s, &MOVE_EXACT);
    assert_eq!(args(&s)["dx"], json!(1_000_000));
    form::close(&mut s);
    assert!(s.palette.form.is_none() && !s.ui.palette_open);
}

#[test]
fn create_array_sends_the_open_tab_and_a_full_circle_sends_the_angle_zero() {
    let Some(mut s) = board() else { return };
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &CREATE_ARRAY);
    let grid = args(&s);
    assert_eq!(
        (grid["kind"].clone(), grid["nx"].clone(), grid["dx"].clone(), grid["centred"].clone(), grid["arrange"].clone(), grid["reannotate"].clone()),
        (json!("grid"), json!(5), json!(2_540_000), json!(true), json!(false), json!(true))
    );
    assert!(grid.get("centre").is_none() && grid.get("count").is_none());
    assert!(matches!(s.palette.form.as_ref().unwrap().outcome, Outcome::Preview(_)));

    s.palette.form.as_mut().unwrap().choose("kind", "circular");
    toggle(&mut s, "full_circle", true);
    let circle = args(&s);
    assert_eq!((circle["angle"].clone(), circle["centre"].clone(), circle["clockwise"].clone()), (json!(0), json!([0, 0]), json!(true)));
    assert!(circle.get("nx").is_none());
    fill(&mut s, "count", "x");
    assert_eq!(error(&s, "count").as_deref(), Some("The text is not a number."));
}

#[test]
fn outset_refuses_a_line_width_that_is_not_positive_and_rounds_only_when_asked() {
    let Some(mut s) = board() else { return };
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &OUTSET);
    assert!(args(&s).get("grid_rounding").is_none() && args(&s).get("width").is_none());
    toggle(&mut s, "round_to_grid", true);
    assert_eq!(args(&s)["grid_rounding"], json!(10_000));
    fill(&mut s, "width", "0");
    assert_eq!(error(&s, "width").as_deref(), Some("Line width must be a positive value."));
}

#[test]
fn a_save_keeps_the_other_dialogs_and_replaces_the_controls_it_names() {
    let mut controls = json!({ "Create Array": { "nx": 3 }, "Move Item|pcb_editor": { "x": 1, "__geometry": { "w": 300 } } });
    let saved = json!({ "x": 2, "polar": true });
    crate::dialogs::merge(&mut controls, "Move Item|pcb_editor", saved.as_object().unwrap());
    assert_eq!(controls, json!({ "Create Array": { "nx": 3 }, "Move Item|pcb_editor": { "x": 2, "polar": true, "__geometry": { "w": 300 } } }));
    let mut empty = Value::Null;
    crate::dialogs::merge(&mut empty, "Outset Items", saved.as_object().unwrap());
    assert_eq!(empty, json!({ "Outset Items": { "x": 2, "polar": true } }));
}
