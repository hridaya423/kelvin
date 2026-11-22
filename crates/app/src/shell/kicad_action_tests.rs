use std::path::Path;

use kelvin_engine::action::find_action;
use rune::{Key, KeyEvent, Mods, Tx};

use super::keymap::{Action, Area, Keymap, Preset, kicad_chord};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

const SHARED_WITH_THE_BOARD_EDITOR: [&str; 21] = [
    "pcbnew.EditorControl.EditFpInFpEditor",
    "pcbnew.EditorControl.toggleLock",
    "pcbnew.InteractiveEdit.deleteFull",
    "pcbnew.InteractiveEdit.duplicateIncrementPads",
    "pcbnew.InteractiveEdit.flip",
    "pcbnew.InteractiveEdit.packAndMoveFootprints",
    "pcbnew.InteractiveEdit.rotateCcw",
    "pcbnew.InteractiveEdit.rotateCw",
    "pcbnew.InteractiveEdit.swap",
    "pcbnew.InteractiveSelection.SelectConnection",
    "pcbnew.InteractiveSelection.unrouteSegment",
    "pcbnew.ModuleEditor.newFootprint",
    "pcbnew.PointEditor.addCorner",
    "pcbnew.TableEditor.editTable",
    "pcbnew.ZoneFiller.zoneFillAll",
    "pcbnew.ZoneFiller.zoneUnfillAll",
    "pcbnew.InteractiveDrawing.zone",
    "pcbnew.PadTool.explodePad",
    "pcbnew.PadTool.recombinePad",
    "pcbnew.PositionRelative.positionRelative",
    "common.Control.updatePcbFromSchematic",
];

fn event(chord: &str) -> KeyEvent {
    let mut mods = Mods::default();
    let mut key = None;
    for part in chord.split('+') {
        match part {
            "mod" => (mods.cmd, mods.ctrl) = (true, true),
            "alt" => mods.alt = true,
            "shift" => mods.shift = true,
            "delete" => key = Some(Key::Delete),
            "backspace" => key = Some(Key::Backspace),
            "insert" => key = Some(Key::Insert),
            "enter" => key = Some(Key::Enter),
            function if function.starts_with('f') && function.len() > 1 => key = Some(Key::Function(function[1..].parse().expect("a function key"))),
            text => key = Some(Key::Text(text.to_owned())),
        }
    }
    KeyEvent { key: key.expect("the chord names a key"), mods }
}

fn press(s: &mut State, chord: &str) -> bool {
    super::on_key(s, &event(chord), &mut Tx::default())
}

fn loaded() -> Option<State> {
    Path::new(PIC).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.keymap = Keymap::new(Preset::KiCad);
    s.set_view(View::Board);
    Some(s)
}

fn footprint(s: &State, reference: &str) -> kelvin_engine::pcb::footprint::Footprint {
    s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.reference() == reference).unwrap().clone()
}

fn select(s: &mut State, references: &[&str]) {
    let ids = s.engine.as_ref().unwrap().design().pcb().footprints.iter().filter(|f| references.contains(&f.reference())).map(|f| f.uuid).collect();
    s.set_selection(ids);
}

#[test]
fn the_key_that_kicad_gives_an_action_of_the_board_and_footprint_editors_reaches_that_action_in_both() {
    let keymap = Keymap::new(Preset::KiCad);
    for id in SHARED_WITH_THE_BOARD_EDITOR {
        let chord = kicad_chord(find_action(id).expect("KiCad has the action").get_default_hot_key()).expect("KiCad gives the action a key");
        let reached: Vec<&str> = keymap.actions(&event(&chord), &Tx::default(), Area::Board).into_iter().map(|action| keymap.binding(action).id).collect();
        assert!(reached.contains(&id), "{id} on {chord} reaches {reached:?}");
    }
}

#[test]
fn rotate_flip_lock_and_swap_keys_change_the_selected_footprints_and_say_why_when_nothing_is_selected() {
    let Some(mut s) = loaded() else { return };
    s.set_selection(Default::default());
    let toasts = s.ui.toasts.len();
    assert!(press(&mut s, "r"), "the key is taken");
    assert!(s.ui.toasts.len() > toasts, "R without a selection says why");
    select(&mut s, &["U1"]);
    let start = footprint(&s, "U1");
    press(&mut s, "r");
    assert_eq!(footprint(&s, "U1").orient.degrees().rem_euclid(360.0), (start.orient.degrees() + 90.0).rem_euclid(360.0), "R turns counterclockwise by 90");
    press(&mut s, "shift+r");
    assert_eq!(footprint(&s, "U1").orient.degrees().rem_euclid(360.0), start.orient.degrees().rem_euclid(360.0), "Shift+R turns back");
    press(&mut s, "f");
    assert_ne!(footprint(&s, "U1").layer, start.layer, "F changes the side while no tool takes the key");
    press(&mut s, "l");
    assert!(footprint(&s, "U1").locked != start.locked, "L toggles the lock");
    press(&mut s, "l");
    assert_eq!(footprint(&s, "U1").locked, start.locked, "L again unlocks");
    select(&mut s, &["U1", "U2"]);
    let (u1, u2) = (footprint(&s, "U1").pos, footprint(&s, "U2").pos);
    press(&mut s, "alt+s");
    assert_eq!((footprint(&s, "U1").pos, footprint(&s, "U2").pos), (u2, u1), "Alt+S swaps the two footprints");
}

#[test]
fn the_key_of_an_action_that_needs_a_selection_toasts_the_reason_and_the_key_of_a_second_action_on_one_chord_takes_the_enabled_one() {
    let Some(mut s) = loaded() else { return };
    s.set_selection(Default::default());
    let toasts = s.ui.toasts.len();
    press(&mut s, "shift+delete");
    assert!(s.ui.toasts.len() > toasts, "Delete Full Track without a selection says why");
    select(&mut s, &["U1"]);
    press(&mut s, "mod+e");
    assert!(s.palette.form.as_ref().is_some_and(|form| form.name == "footprint.load_from_board"), "Ctrl+E with a footprint selected edits it in the footprint editor");
}
