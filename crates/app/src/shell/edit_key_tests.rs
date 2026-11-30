use std::collections::HashSet;
use std::path::Path;

use rune::{Key, KeyEvent, KeyPlatform, Mods, Tx};

use super::keymap::{Action, Keymap, Preset};
use super::keymap::Scope;
use super::tools::edit_keys::Edit;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    Path::new(PIC).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.keymap = Keymap::new(Preset::KiCad);
    s.set_view(View::Board);
    Some(s)
}

fn event_of(chord: &str) -> KeyEvent {
    let mut mods = Mods::default();
    let mut key = None;
    for part in chord.split('+') {
        match part {
            "shift" => mods.shift = true,
            "alt" => mods.alt = true,
            "ctrl" | "mod" => (mods.cmd, mods.ctrl) = (true, true),
            "backspace" => key = Some(Key::Backspace),
            "delete" => key = Some(Key::Delete),
            "insert" => key = Some(Key::Insert),
            "f8" => key = Some(Key::Function(8)),
            letter if mods.cmd => key = Some(Key::Command(letter.chars().next().unwrap())),
            letter => key = Some(Key::Text(letter.to_owned())),
        }
    }
    KeyEvent { key: key.unwrap(), mods }
}

fn chord_of(s: &State, id: &str) -> String {
    let bind = s.keymap.binds.iter().find(|bind| bind.id == id && bind.scope == Scope::Board).unwrap_or_else(|| panic!("{id} has a row"));
    bind.keys.chords_on(KeyPlatform::Windows).first().unwrap_or_else(|| panic!("{id} has a key")).to_string()
}

fn press(s: &mut State, id: &str) -> String {
    let chord = chord_of(s, id);
    assert!(super::on_key(s, &event_of(&chord), &mut Tx::default()), "{chord} is taken");
    chord
}

fn footprint(s: &State, reference: &str) -> kelvin_engine::pcb::footprint::Footprint {
    s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|footprint| footprint.reference() == reference).map(|footprint| kelvin_engine::pcb::footprint::Footprint::clone(footprint)).unwrap()
}

fn select_footprints(s: &mut State, references: &[&str]) {
    let ids: HashSet<_> = references.iter().map(|reference| footprint(s, reference).uuid).collect();
    s.set_selection(ids);
}

#[test]
fn the_default_keys_of_the_board_editor_run_the_edit_actions_on_the_selection() {
    let Some(mut s) = board() else { return };
    let chords: Vec<String> = ["pcbnew.InteractiveEdit.rotateCcw", "pcbnew.InteractiveEdit.rotateCw", "pcbnew.InteractiveEdit.flip", "pcbnew.InteractiveEdit.deleteFull", "pcbnew.InteractiveEdit.packAndMoveFootprints", "pcbnew.InteractiveEdit.swap", "pcbnew.EditorControl.toggleLock", "pcbnew.ZoneFiller.zoneFillAll", "pcbnew.ZoneFiller.zoneUnfillAll", "pcbnew.InteractiveSelection.unrouteSegment", "pcbnew.PointEditor.addCorner", "pcbnew.EditorControl.EditFpInFpEditor"].into_iter().map(|id| chord_of(&s, id)).collect();
    assert_eq!(chords, ["r", "shift+r", "f", "shift+delete", "p", "alt+s", "l", "b", "mod+b", "backspace", "insert", "mod+e"]);

    select_footprints(&mut s, &["C1"]);
    let before = footprint(&s, "C1");
    press(&mut s, "pcbnew.InteractiveEdit.rotateCcw");
    let turned = footprint(&s, "C1");
    assert_eq!((turned.orient.degrees() - before.orient.degrees()).rem_euclid(360.0), 90.0, "R turns the footprint counterclockwise by the step");
    press(&mut s, "pcbnew.InteractiveEdit.rotateCw");
    assert_eq!((footprint(&s, "C1").orient.degrees() - before.orient.degrees()).rem_euclid(360.0), 0.0, "Shift+R turns it back");

    press(&mut s, "pcbnew.InteractiveEdit.flip");
    assert_ne!(footprint(&s, "C1").layer, before.layer, "F puts the footprint on the other side");

    press(&mut s, "pcbnew.EditorControl.toggleLock");
    assert!(footprint(&s, "C1").locked != before.locked, "L toggles the lock");
    press(&mut s, "pcbnew.EditorControl.toggleLock");
    assert_eq!(footprint(&s, "C1").locked, before.locked);

    select_footprints(&mut s, &["C1", "C2"]);
    let (c1, c2) = (footprint(&s, "C1").pos, footprint(&s, "C2").pos);
    press(&mut s, "pcbnew.InteractiveEdit.swap");
    assert_eq!((footprint(&s, "C1").pos, footprint(&s, "C2").pos), (c2, c1), "Alt+S swaps the positions of two footprints");

    select_footprints(&mut s, &["C1", "C2", "C3"]);
    let positions = |s: &State| ["C1", "C2", "C3"].map(|reference| footprint(s, reference).pos);
    let packed_from = positions(&s);
    press(&mut s, "pcbnew.InteractiveEdit.packAndMoveFootprints");
    assert_ne!(positions(&s), packed_from, "P packs the selected footprints");

    s.run(Action::UnselectAll);
    select_footprints(&mut s, &["U1"]);
    let chord = press(&mut s, "pcbnew.EditorControl.EditFpInFpEditor");
    assert_eq!(chord, "mod+e");
    assert_eq!(s.ui.view, View::Footprint, "Ctrl+E opens the selected footprint in the footprint editor");
    assert!(s.footprint_editor.open.is_some());
}

#[test]
fn the_default_keys_of_the_board_editor_delete_unroute_fill_and_add_a_corner() {
    let Some(mut s) = board() else { return };
    let track_count = |s: &State| s.engine.as_ref().unwrap().design().pcb().tracks.len();
    let first_track = |s: &State| s.engine.as_ref().unwrap().design().pcb().tracks[0].uuid();

    let all = track_count(&s);
    s.set_selection(HashSet::from([first_track(&s)]));
    press(&mut s, "pcbnew.InteractiveSelection.unrouteSegment");
    assert_eq!(track_count(&s), all - 1, "Backspace deletes the selected segment");
    assert!(!s.selected.is_empty(), "the segments that touched it stay selected, as in KiCad");

    let all = track_count(&s);
    s.set_selection(HashSet::from([first_track(&s)]));
    press(&mut s, "pcbnew.InteractiveEdit.deleteFull");
    assert!(track_count(&s) < all - 1, "Shift+Delete deletes the whole connection of the track: {all} -> {}", track_count(&s));

    let filled = |s: &State| s.engine.as_ref().unwrap().design().pcb().zones.iter().filter(|zone| zone.fills.values().any(|fill| !fill.outlines.is_empty())).count();
    assert!(filled(&s) > 0, "the board has filled zones");
    press(&mut s, "pcbnew.ZoneFiller.zoneUnfillAll");
    assert_eq!(filled(&s), 0, "Ctrl+B removes every fill");
    press(&mut s, "pcbnew.ZoneFiller.zoneFillAll");
    assert!(filled(&s) > 0, "B fills the zones again");

    let zone = s.engine.as_ref().unwrap().design().pcb().zones.iter().find(|zone| !zone.is_rule_area && !zone.locked && !zone.outline.is_empty()).unwrap().clone();
    let (a, b) = (zone.outline[0].points[0], zone.outline[0].points[1]);
    let near = kelvin_engine::geom::V2::new(a.x + (b.x - a.x) / 4, a.y + (b.y - a.y) / 4);
    s.set_selection(HashSet::from([zone.uuid]));
    s.ui.pointer = Some(super::tools::screen(&s, near));
    let corners = |s: &State| s.engine.as_ref().unwrap().design().pcb().zones.iter().find(|candidate| candidate.uuid == zone.uuid).unwrap().outline[0].points.len();
    let before = corners(&s);
    press(&mut s, "pcbnew.PointEditor.addCorner");
    assert_eq!(corners(&s), before + 1, "Insert adds a corner to the side nearest to the cursor");
}

#[test]
fn the_key_of_select_connection_takes_the_tracks_that_the_selected_track_reaches() {
    let Some(mut s) = board() else { return };
    let track = s.engine.as_ref().unwrap().design().pcb().tracks[0].uuid();
    s.set_selection(HashSet::from([track]));
    let chord = s.keymap.binds.iter().find(|bind| bind.id == "pcbnew.InteractiveSelection.SelectConnection" && bind.scope == Scope::Board).unwrap().keys.chords_on(KeyPlatform::Windows)[0].to_string();
    assert_eq!(chord, "u");
    assert!(super::on_key(&mut s, &event_of(&chord), &mut Tx::default()));
    assert!(s.selected.contains(&track) && s.selected.len() > 1, "U selects the connection: {} items", s.selected.len());
}

#[test]
fn the_default_keys_of_the_schematic_editor_edit_fields_autoplace_swap_and_update_the_board() {
    use kelvin_engine::sch::screen::SchItem;

    let Some(mut s) = board() else { return };
    s.set_view(View::Schematic);
    let symbols: Vec<_> = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().filter_map(|item| if let SchItem::Symbol(symbol) = item { Some((symbol.uuid, symbol.position)) } else { None }).collect()
    };
    let key_of = |s: &State, edit: Edit| s.keymap.binding(Action::BoardEdit(edit)).keys.chords_on(KeyPlatform::Windows).first().map(ToString::to_string).unwrap_or_default();
    let chords: Vec<String> = [Edit::AutoplaceFields, Edit::EditReference, Edit::EditValue, Edit::EditFootprint].into_iter().map(|edit| key_of(&s, edit)).collect();
    assert_eq!(chords, ["o", "u", "v", "f"]);
    let tap = |s: &mut State, chord: &str| assert!(super::on_key(s, &event_of(chord), &mut Tx::default()), "{chord} is taken");

    s.set_selection(HashSet::from([symbols[0].0]));
    for (chord, field) in [("u", "Reference"), ("v", "Value"), ("f", "Footprint")] {
        tap(&mut s, chord);
        assert_eq!(s.palette.form.as_ref().and_then(|form| form.values().get("field").cloned()), Some(serde_json::json!(field)), "{chord} opens the field dialog on {field}");
        s.palette.form = None;
        s.ui.palette_open = false;
    }

    tap(&mut s, "o");
    assert!(s.ui.toasts.iter().any(|toast| toast.title.contains("utoplace")), "O autoplaces the fields: {:?}", s.ui.toasts.iter().map(|toast| &toast.title).collect::<Vec<_>>());

    let position_of = |s: &State, id| {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some(symbol.position),
            _ => None,
        })
    };
    let ((a, a_at), (b, b_at)) = (symbols[0], symbols[1]);
    assert_ne!(a_at, b_at);
    s.set_selection(HashSet::from([a, b]));
    tap(&mut s, "alt+s");
    assert_eq!((position_of(&s, a), position_of(&s, b)), (Some(b_at), Some(a_at)), "Alt+S swaps the positions of two symbols");

    s.set_selection(HashSet::new());
    tap(&mut s, "f8");
    assert!(s.palette.form.is_some(), "F8 opens Update PCB from Schematic in the schematic editor");
}

#[test]
fn each_edit_key_is_the_key_of_the_hotkeys_page_and_the_kelvin_preset_has_it_too() {
    let (kicad, kelvin) = (Keymap::new(Preset::KiCad), Keymap::new(Preset::Kelvin));
    for edit in [Edit::AutoplaceFields, Edit::EditReference, Edit::EditValue, Edit::EditFootprint] {
        let action = Action::BoardEdit(edit);
        let id = kicad.binding(action).id;
        let default = kelvin_engine::action::find_action(id).unwrap().get_default_hot_key();
        let chord = |keymap: &Keymap| keymap.binding(action).keys.chords_on(KeyPlatform::Windows).first().map(ToString::to_string);
        assert!(chord(&kicad).is_some(), "{id} has a key in the KiCad preset (default {default})");
        assert_eq!(chord(&kicad), chord(&kelvin), "{id} has the same key in the Kelvin preset");
    }
}

#[test]
fn ctrl_e_on_a_selected_table_opens_the_table_properties() {
    let Some(mut s) = board() else { return };
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).unwrap();
    s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: serde_json::json!({ "layer": layer, "start": [0, 0], "end": [90_000_000, 20_000_000] }) });
    let added = std::mem::take(&mut s.last_added).into_iter().collect();
    s.set_selection(added);
    press(&mut s, "pcbnew.EditorControl.EditFpInFpEditor");
    assert_eq!(s.palette.form.as_ref().and_then(|form| form.dialog.map(|dialog| dialog.title)), Some("Table Properties"));
}

#[test]
fn rotate_and_field_edit_place_the_fields_again_only_while_the_option_automatically_place_symbol_fields_is_on() {
    use kelvin_engine::core::Call;
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = board() else { return };
    s.set_view(View::Schematic);
    let document = super::palette::form::sheet_of(&s).0.expect("the sheet has a document");
    s.engine_call(Call { command: "symbol.place".into(), args: serde_json::json!({ "document": document, "lib_id": "Device:R", "at": [127_000_000, 127_000_000], "annotate": true }) });
    let id = *s.last_added.iter().next().expect("the symbol is placed");
    let fields = |s: &State| {
        let design = s.engine.as_ref().unwrap().design();
        let screen = s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap());
        screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some(symbol.fields.iter().map(|field| field.text.pos).collect::<Vec<_>>()),
            _ => None,
        })
    };
    let rotate = |s: &mut State| s.engine_call(Call { command: "item.rotate".into(), args: serde_json::json!({ "ids": [id.to_string()] }) });
    let initial = fields(&s).unwrap();
    rotate(&mut s);
    let placed_again = fields(&s).unwrap();
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(fields(&s).unwrap(), initial);
    s.ui.eeschema.autoplace_fields_enable = false;
    rotate(&mut s);
    assert_ne!(fields(&s).unwrap(), placed_again, "with the option off the fields turn with the symbol and are not placed again");
}

#[test]
fn a_unit_change_places_the_fields_again_only_while_the_option_automatically_place_symbol_fields_is_on() {
    use kelvin_engine::core::Call;
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = board() else { return };
    s.set_view(View::Schematic);
    let document = super::palette::form::sheet_of(&s).0.expect("the sheet has a document");
    s.engine_call(Call { command: "symbol.place".into(), args: serde_json::json!({ "document": document, "lib_id": "Amplifier_Operational:LM358", "at": [127_000_000, 127_000_000], "annotate": true }) });
    let added = s.last_added.clone();
    let id = {
        let design = s.engine.as_ref().unwrap().design();
        let screen = s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap());
        screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if added.contains(&symbol.uuid) => Some(symbol.uuid),
            _ => None,
        })
    }
    .expect("the symbol is placed");
    let fields = |s: &State| {
        let design = s.engine.as_ref().unwrap().design();
        let screen = s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap());
        screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some(symbol.fields.iter().map(|field| field.text.pos).collect::<Vec<_>>()),
            _ => None,
        })
    };
    let change = |s: &mut State| s.engine_call(Call { command: "symbol.set_unit".into(), args: serde_json::json!({ "id": id.to_string(), "unit": 3 }) });
    change(&mut s);
    let placed_again = fields(&s).unwrap();
    s.engine.as_mut().unwrap().undo().unwrap();
    s.ui.eeschema.autoplace_fields_enable = false;
    change(&mut s);
    assert_ne!(fields(&s).unwrap(), placed_again, "with the option off the fields stay where they were");
}
