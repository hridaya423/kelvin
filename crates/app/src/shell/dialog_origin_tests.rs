use std::path::Path;

use serde_json::{Value, json};

use super::palette::form::{self, Input};
use super::{State, open, select_footprints};
use crate::dialogs::pcb::{BOARD_FOOTPRINT_PROPERTIES, MOVE_EXACT};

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
    assert!(s.palette.form.as_mut().unwrap().fill(name, text));
    form::check(s);
}

fn text(s: &State, name: &str) -> String {
    match &s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == name).unwrap().input {
        Input::Text(edit) => edit.text.clone(),
        _ => unreachable!(),
    }
}

#[test]
fn the_position_fields_show_and_take_the_display_origin_and_the_axis_directions() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &BOARD_FOOTPRINT_PROPERTIES);
    let internal = args(&s)["x"].as_i64().unwrap();
    form::close(&mut s);

    s.engine_call(kelvin_engine::core::Call { command: "board.set_origin".into(), args: json!({ "type": "grid", "point": [10_000_000, 20_000_000] }) });
    s.ui.pcbnew.pcb_display_origin_mode = 2;
    s.ui.pcbnew.pcb_display_origin_invert_x_axis = true;
    let origin = s.board_origin_transforms().origin;
    assert_eq!((origin.x, origin.y), (10_000_000, 20_000_000));
    crate::dialogs::open(&mut s, &BOARD_FOOTPRINT_PROPERTIES);
    let shown = text(&s, "x");
    let shown_nm = super::palette::form::length_nm(&shown, s.doc.cursor.units).unwrap();
    let expected = -(internal - i64::from(origin.x));
    assert!((shown_nm - expected).abs() <= 1000, "Position X shows {shown} for the internal {internal} with the origin {}", origin.x);
    assert_eq!(args(&s)["x"].as_i64().unwrap(), internal, "an untouched field sends the internal value back");
    fill(&mut s, "x", &shown);
    assert!((args(&s)["x"].as_i64().unwrap() - internal).abs() <= 1000);
    form::close(&mut s);

    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &MOVE_EXACT);
    fill(&mut s, "x", "2");
    assert_eq!(args(&s)["dx"], json!(-2_000_000), "a Move X of 2 mm on an inverted X axis moves by -2 mm");
}
