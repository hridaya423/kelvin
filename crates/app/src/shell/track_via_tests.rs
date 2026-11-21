use std::path::Path;

use serde_json::{Value, json};

use super::palette::form;
use super::{State, open};
use crate::dialogs::pcb::track_via_properties::scene;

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

#[test]
fn a_blank_net_or_expansion_clears_what_the_items_share_and_a_preset_sets_the_protection_of_a_via() {
    let Some(mut s) = board() else { return };
    scene(&mut s, 1, 0);
    fill(&mut s, "net", "");
    assert_eq!(args(&s)["net"], json!(""), "a blank net on items that share it clears the net");
    assert!(args(&s).get("solder_mask_margin").is_some_and(Value::is_null), "a blank expansion on one track clears the override: {:?}", args(&s));
    scene(&mut s, 2, 0);
    let mixed = s.palette.form.as_ref().unwrap().values().get("mixed").and_then(Value::as_str).unwrap_or_default().to_owned();
    assert_eq!(mixed.contains("net"), args(&s).get("net").is_none(), "a net that the items do not share stays as it is: {mixed}");
    scene(&mut s, 0, 1);
    s.palette.form.as_mut().unwrap().choose("protection", "vii");
    assert_eq!(args(&s)["protection"], json!("vii"));
    form::apply(&mut s);
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let id = s.shown_selection()[0];
    let via = board.tracks.iter().find_map(|track| match track {
        kelvin_engine::pcb::track::BoardTrack::Via(via) if via.uuid == id => Some(via),
        _ => None,
    });
    assert_eq!(via.map(kelvin_engine::pcb::via_protection::preset_of), Some("vii"));
}

#[test]
fn the_properties_key_opens_the_dialog_of_a_track_or_via_selection() {
    use super::keymap::Action;
    let Some(mut s) = board() else { return };
    scene(&mut s, 1, 1);
    s.palette.form = None;
    s.ui.palette_open = false;
    s.run(Action::Properties);
    assert_eq!(s.palette.form.as_ref().and_then(|form| form.dialog.map(|dialog| dialog.title)), Some("Track & Via Properties"));
}
