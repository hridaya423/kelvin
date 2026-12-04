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
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    scene(&mut s, 1, 1);
    s.palette.form = None;
    s.ui.palette_open = false;
    s.run(Action::Properties);
    assert_eq!(s.palette.form.as_ref().and_then(|form| form.dialog.map(|dialog| dialog.title)), Some("Track & Via Properties"));
}

#[test]
fn the_padstack_mode_and_edit_layer_move_the_diameter_between_layers_and_ok_writes_the_stack() {
    use kelvin_engine::pcb::layer::{B_CU, F_CU};
    use kelvin_engine::pcb::padstack::PadstackMode;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    scene(&mut s, 0, 1);
    let changed = |s: &mut State, name: &str| {
        let form = s.palette.form.as_mut().unwrap();
        (form.dialog.unwrap().changed)(form, name);
        form::check(s);
    };
    assert_eq!(s.palette.form.as_ref().unwrap().values().get("padstack_mode"), Some(&json!("normal")), "the mode of the via");
    s.palette.form.as_mut().unwrap().choose("padstack_mode", "front_inner_back");
    changed(&mut s, "padstack_mode");
    s.palette.form.as_mut().unwrap().choose("edit_layer", "bottom_layer");
    changed(&mut s, "edit_layer");
    s.palette.form.as_mut().unwrap().fill_length("diameter", 900_000);
    let call = args(&s);
    assert_eq!((call["padstack_mode"].as_str(), call["edit_layer"].as_str(), call["diameter"].as_i64()), (Some("front_inner_back"), Some("B.Cu"), Some(900_000)));
    form::apply(&mut s);
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let id = s.shown_selection()[0];
    let via = board.tracks.iter().find_map(|track| match track {
        kelvin_engine::pcb::track::BoardTrack::Via(via) if via.uuid == id => Some(via),
        _ => None,
    });
    let via = via.expect("the via");
    assert_eq!(via.padstack.mode, PadstackMode::FrontInnerBack);
    assert_eq!(via.padstack.copper_layer(B_CU).shape.size.x, 900_000);
    assert_ne!(via.padstack.copper_layer(F_CU).shape.size.x, 900_000, "the front diameter stays");
}

#[test]
fn a_net_change_names_what_it_shorts_and_the_two_choices_let_it_through() {
    use crate::shell::palette::form::Outcome;
    use kelvin_engine::pcb::track::BoardTrack;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    scene(&mut s, 1, 0);
    let id = s.shown_selection()[0];
    let net_of = |s: &State| {
        let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
        let track = board.tracks.iter().find(|track| track.uuid() == id).unwrap();
        let code = match track {
            BoardTrack::Track(track) => track.net,
            BoardTrack::Via(via) => via.net,
        };
        board.nets[code as usize].clone()
    };
    let old = net_of(&s);
    let other = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.nets.iter().find(|net| !net.is_empty() && **net != old).cloned().unwrap()).unwrap();
    fill(&mut s, "net", &other);
    let Outcome::Failed(refusal) = &s.palette.form.as_ref().unwrap().outcome else { panic!("the net change asks first") };
    assert!(!refusal.contains("Pass ") && refusal.contains(" Choose "), "the refusal names the choices of the dialog: {refusal}");
    assert!(refusal.ends_with("Choose Change nets or Leave nets at Pads on the old net.") || refusal.ends_with("Choose Apply anyway at If the net shorts other nets."), "{refusal}");
    s.palette.form.as_mut().unwrap().choose("shorting_nets", "apply");
    s.palette.form.as_mut().unwrap().choose("connected_pads", "change");
    let call = args(&s);
    assert_eq!((call["shorting_nets"].as_str(), call["connected_pads"].as_str(), call["net"].as_str()), (Some("apply"), Some("change"), Some(other.as_str())));
    form::apply(&mut s);
    assert_eq!(net_of(&s), other, "the track takes the net");
}

#[test]
fn the_edit_layer_choice_shows_the_names_of_the_boards_own_layers() {
    use kelvin_engine::core::Call;
    use kelvin_engine::pcb::layer::B_CU;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let rename = Call { command: "board_layers.set".into(), args: json!({ "layers": [{ "id": "B.Cu", "name": "Underside" }] }) };
    s.engine.as_mut().unwrap().apply_batch(&[rename]).unwrap();
    scene(&mut s, 0, 1);
    let changed = |s: &mut State, name: &str| {
        let form = s.palette.form.as_mut().unwrap();
        (form.dialog.unwrap().changed)(form, name);
        form::check(s);
    };
    let labels = |s: &State| s.palette.form.as_ref().unwrap().fields.iter().find(|field| field.def.name == "edit_layer").unwrap().choices().iter().map(|label| label.as_str().unwrap().to_owned()).collect::<Vec<_>>();
    s.palette.form.as_mut().unwrap().choose("padstack_mode", "front_inner_back");
    changed(&mut s, "padstack_mode");
    let values = s.palette.form.as_ref().unwrap().values();
    assert_eq!((values["start_layer"].as_str(), values["end_layer"].as_str()), (Some("top_layer"), Some("Underside")), "the Start and End layer rows show the board's names");
    assert_eq!(labels(&s), ["top_layer", "Inner Layers", "Underside"], "the layers carry the board's names, not F.Cu and B.Cu");
    s.palette.form.as_mut().unwrap().choose("edit_layer", "Underside");
    changed(&mut s, "edit_layer");
    s.palette.form.as_mut().unwrap().fill_length("diameter", 900_000);
    s.palette.form.as_mut().unwrap().choose("padstack_mode", "custom");
    changed(&mut s, "padstack_mode");
    assert_eq!(labels(&s).last().map(String::as_str), Some("Underside"), "the custom list names every copper layer by the board");
    s.palette.form.as_mut().unwrap().choose("edit_layer", "Underside");
    changed(&mut s, "edit_layer");
    assert_eq!(args(&s)["edit_layer"].as_str(), Some("B.Cu"), "the command still gets the layer id");
    let call = args(&s);
    assert_eq!((call["start_layer"].as_str(), call["end_layer"].as_str()), (Some("F.Cu"), Some("B.Cu")), "the command gets the layer ids, not the board's names");
    form::apply(&mut s);
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let id = s.shown_selection()[0];
    let via = board.tracks.iter().find_map(|track| match track {
        kelvin_engine::pcb::track::BoardTrack::Via(via) if via.uuid == id => Some(via),
        _ => None,
    });
    assert_eq!(via.expect("the via").padstack.copper_layer(B_CU).shape.size.x, 900_000, "the diameter went to the renamed layer");
}

fn modified(s: &State) -> Vec<String> {
    use crate::shell::palette::form::Outcome;
    let Outcome::Preview(diff) = &s.palette.form.as_ref().unwrap().outcome else { panic!("the dialog previews") };
    assert_eq!((diff.added.len(), diff.removed.len()), (0, 0));
    let mut ids: Vec<String> = diff.modified.iter().map(|change| change.id.clone()).collect();
    ids.sort_unstable();
    ids
}

#[test]
fn the_footer_says_no_changes_until_a_field_differs_and_then_counts_only_the_items_ok_changes() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    for (tracks, vias) in [(1, 0), (0, 1), (2, 1)] {
        scene(&mut s, tracks, vias);
        assert!(modified(&s).is_empty(), "{tracks} tracks and {vias} vias: nothing edited, nothing changes");
    }
    scene(&mut s, 2, 1);
    let mut tracks: Vec<String> = s.shown_selection().iter().map(ToString::to_string).collect();
    fill(&mut s, "width", "0.77");
    let changed = modified(&s);
    assert!(!changed.is_empty(), "the width reaches the tracks only: {changed:?}");
    tracks.sort_unstable();
    assert!(changed.iter().all(|id| tracks.contains(id)), "only selected items change: {changed:?}");
}
