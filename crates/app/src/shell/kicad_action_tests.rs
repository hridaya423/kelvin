use std::path::Path;

use kelvin_engine::action::find_action;
use rune::{Key, KeyEvent, Mods, Tx};

use super::keymap::{Area, Keymap, Preset, kicad_chord};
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
            "mod" => (mods.cmd, mods.ctrl, mods.logo) = (true, !cfg!(target_os = "macos"), cfg!(target_os = "macos")),
            "alt" => mods.alt = true,
            "shift" => mods.shift = true,
            "delete" => key = Some(Key::Delete),
            "backspace" => key = Some(Key::Backspace),
            "insert" => key = Some(Key::Insert),
            "enter" => key = Some(Key::Enter),
            "left" => key = Some(Key::Left),
            "right" => key = Some(Key::Right),
            "up" => key = Some(Key::Up),
            "down" => key = Some(Key::Down),
            "home" => key = Some(Key::Home),
            "end" => key = Some(Key::End),
            "pageup" => key = Some(Key::PageUp),
            "pagedown" => key = Some(Key::PageDown),
            "space" => key = Some(Key::Text(" ".to_owned())),
            "minus" => key = Some(Key::Text("-".to_owned())),
            "plus" => key = Some(Key::Text("+".to_owned())),
            "comma" => key = Some(Key::Text(",".to_owned())),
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
    s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.reference() == reference).map(|f| kelvin_engine::pcb::footprint::Footprint::clone(f)).unwrap()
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
fn the_default_key_of_each_done_action_that_kicad_offers_in_the_gerber_and_3d_viewers_reaches_the_action_there() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/parity");
    let kicad: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(directory.join("kicad-reach.json")).expect("the KiCad reach file exists")).expect("the KiCad reach file is JSON");
    let status = super::menu_reach_tests::ledger_status();
    let keymap = Keymap::new(Preset::KiCad);
    let mut missing = Vec::new();
    let mut pressed = 0;
    for (editor, area) in [("gerber", Area::Gerber), ("3d", Area::Viewer3d)] {
        for (id, per_editor) in kicad.as_object().expect("an object of action ids") {
            if per_editor.get(editor).and_then(|ways| ways.get("hotkey")).is_none() || status.get(id).is_none_or(|status| status != "done") {
                continue;
            }
            let Some(chord) = find_action(id).and_then(|action| kicad_chord(action.get_default_hot_key())) else { continue };
            pressed += 1;
            let reached: Vec<&str> = keymap.actions(&event(&chord), &Tx::default(), area).into_iter().map(|action| keymap.binding(action).id).collect();
            if !reached.contains(&id.as_str()) {
                missing.push(format!("{editor}: {id} on {chord} reaches {reached:?}"));
            }
        }
    }
    assert!(pressed >= 20, "{pressed} keys were pressed");
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn the_key_f5_refreshes_every_editor_and_leaves_the_view_and_the_selection() {
    let id = "common.Control.zoomRedraw";
    let chord = kicad_chord(find_action(id).expect("KiCad has the action").get_default_hot_key()).expect("KiCad gives the action a key");
    assert_eq!(chord, if cfg!(target_os = "macos") { "mod+r" } else { "f5" });
    let keymap = Keymap::new(Preset::KiCad);
    for area in [Area::Board, Area::Schematic, Area::Symbol, Area::Gerber, Area::Viewer3d, Area::DrawingSheet] {
        let reached: Vec<&str> = keymap.actions(&event(&chord), &Tx::default(), area).into_iter().map(|action| keymap.binding(action).id).collect();
        assert!(reached.contains(&id), "{area:?} on {chord} reaches {reached:?}");
    }
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    select(&mut s, &["R1"]);
    let selected = s.selected.clone();
    assert!(!selected.is_empty());
    let view = (s.canvases[super::BOARD].center, s.canvases[super::BOARD].points_per_nm);
    s.run(super::keymap::Action::ZoomRedraw);
    assert_eq!(selected, s.selected, "the selection stays");
    assert_eq!(view, (s.canvases[super::BOARD].center, s.canvases[super::BOARD].points_per_nm), "the view stays");
    assert_eq!(s.ui.view, View::Board);
}

#[test]
fn rotate_flip_lock_and_swap_keys_change_the_selected_footprints_and_say_why_when_nothing_is_selected() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    s.set_selection(Default::default());
    let toasts = s.ui.toasts.len();
    press(&mut s, "shift+delete");
    assert!(s.ui.toasts.len() > toasts, "Delete Full Track without a selection says why");
    select(&mut s, &["U1"]);
    press(&mut s, "mod+e");
    assert_eq!(s.ui.view, View::Footprint, "Ctrl+E with a footprint selected edits it in the footprint editor");
    assert!(s.footprint_editor.open.is_some());
}

fn page() -> super::keymap::editor::Editor {
    use kelvin_engine::action::default_bindings;
    use kelvin_engine::action::hotkey_store::HotkeyStore;
    let mut editor = super::keymap::editor::Editor { store: HotkeyStore::init(default_bindings(), true), filter: rune::TextEdit::new(""), shown: Vec::new(), selected: None, capture: None, conflict: None, notice: None, translations: kelvin_engine::i18n::Translations::english() };
    editor.update_shown_items();
    editor
}

fn page_row(editor: &super::keymap::editor::Editor, name: &str) -> (usize, usize) {
    for (i, section) in editor.store.get_sections().iter().enumerate() {
        for (j, hotkey) in section.hot_keys.iter().enumerate() {
            if editor.store.actions[hotkey.actions[0]].action.name == name {
                return (i, j);
            }
        }
    }
    panic!("{name} is not on the Hotkeys page");
}

#[test]
fn the_hotkeys_page_shows_the_key_of_each_action_and_a_changed_key_moves_the_action_of_the_kicad_preset() {
    use kelvin_engine::action::{default_bindings, hotkeys_basic::{key_code_from_key_name, key_name_from_key_code, read_hot_key_config_into_actions}};
    let mut editor = page();
    for id in SHARED_WITH_THE_BOARD_EDITOR {
        let key = find_action(id).unwrap().get_default_hot_key();
        assert_eq!(editor.columns(page_row(&editor, id))[1], key_name_from_key_code(key), "{id}");
    }
    let flip = page_row(&editor, "pcbnew.InteractiveEdit.flip");
    editor.edit_item(flip, key_code_from_key_name("Shift+Q"), false);
    editor.accept_conflict();
    assert_eq!(editor.columns(flip)[1], "Shift+Q");
    let file = std::env::temp_dir().join(format!("kelvin-flip-hotkey-{}.hotkeys", std::process::id()));
    editor.write(&file).unwrap();
    let mut bound = default_bindings();
    read_hot_key_config_into_actions(&file, &mut bound);
    std::fs::remove_file(&file).unwrap();
    let keymap = Keymap::with_hotkeys(Preset::KiCad, Some(super::keymap::kicad_hotkeys_of(bound)));
    let reached = |chord: &str| -> Vec<&str> { keymap.actions(&event(chord), &Tx::default(), Area::Board).into_iter().map(|action| keymap.binding(action).id).collect() };
    assert!(reached("shift+q").contains(&"pcbnew.InteractiveEdit.flip"), "the new key runs Flip");
    assert!(!reached("f").contains(&"pcbnew.InteractiveEdit.flip"), "the old key does not");
}

#[test]
fn edit_vertices_opens_the_corner_pane_that_follows_the_selection_and_each_edited_cell_applies_in_one_undo_step() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    s.set_selection(Default::default());
    s.run_kicad_action("pcbnew.InteractiveEdit.editVertices");
    assert!(s.vertex_pane.is_none(), "nothing is selected");
    let (id, corners) = {
        let zone = &s.engine.as_ref().unwrap().design().pcb().zones[0];
        (zone.uuid, zone.outline[0].points.clone())
    };
    s.set_selection([id].into_iter().collect());
    s.run_kicad_action("pcbnew.InteractiveEdit.editVertices");
    let listed: Vec<[i64; 2]> = corners.iter().map(|corner| [i64::from(corner.x), i64::from(corner.y)]).collect();
    assert_eq!(s.vertex_pane.as_ref().expect("the pane opens").corners(), listed.as_slice(), "the pane lists the corners of the zone");
    let tx = &mut Tx::default();
    let moved = corners[0] + kelvin_engine::geom::V2::new(1_000_000, 0);
    s.vertex_begin(0, 0, Some(&format!("{}", moved.x as f64 / 1e6)), tx);
    assert!(s.vertex_pane.as_ref().unwrap().editing());
    s.vertex_commit(0, 0, tx);
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().zones[0].outline[0].points[0], moved, "the cell applies on its own");
    assert_eq!(s.vertex_pane.as_ref().unwrap().corners()[0][0], i64::from(moved.x));
    s.vertex_begin(1, 1, Some("not a length"), tx);
    s.vertex_commit(0, 0, tx);
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().zones[0].outline[0].points[1], corners[1], "a text that is no length changes nothing");
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().zones[0].outline[0].points[0], corners[0], "one undo step takes the edited cell back");
    assert!(!s.sync_vertex_pane() || s.vertex_pane.as_ref().unwrap().corners() == listed.as_slice());
    assert_eq!(s.vertex_pane.as_ref().unwrap().corners(), listed.as_slice(), "the pane follows the undo");
    s.set_selection(Default::default());
    s.sync_vertex_pane();
    assert!(s.vertex_pane.as_ref().unwrap().corners().is_empty(), "the pane empties when nothing is selected");
    s.run_kicad_action("pcbnew.InteractiveEdit.editVertices");
    assert!(s.vertex_pane.is_none(), "the action closes an open pane");
}

#[test]
fn edit_vertices_in_the_footprint_editor_moves_a_corner_of_a_polygon_of_the_open_footprint() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    let document = s.footprint_editor.open.clone().expect("a footprint is open");
    let poly = "dddddddd-0000-4000-8000-0000000000c1";
    let text = format!("(fp_poly (pts (xy 0 0) (xy 4 0) (xy 4 4) (xy 0 4)) (stroke (width 0.1) (type solid)) (fill none) (layer \"F.SilkS\") (uuid \"{poly}\"))");
    s.engine_apply(kelvin_engine::core::Call { command: "footprint_item.add".into(), args: serde_json::json!({ "document": document, "text": text }) }).expect("the polygon is added");
    let id = kelvin_engine::kiid::Kiid::parse(poly).unwrap();
    s.set_selection([id].into_iter().collect());
    s.run_kicad_action("pcbnew.InteractiveEdit.editVertices");
    assert_eq!(s.vertex_pane.as_ref().expect("the pane opens in the footprint editor").corners().len(), 4);
    let tx = &mut Tx::default();
    s.vertex_begin(2, 1, Some("5"), tx);
    s.vertex_commit(0, 0, tx);
    let vertices = s.engine.as_ref().unwrap().query("board_item.vertices", &serde_json::json!({ "id": poly })).unwrap();
    assert_eq!(vertices["vertices"][2], serde_json::json!([4_000_000, 5_000_000]));
    s.canvases[crate::shell::FOOTPRINT].set_viewport([1200.0, 800.0]);
    s.canvases[crate::shell::FOOTPRINT].jump_to(([2_000_000.0, 2_000_000.0], 2e-5));
    s.ui.pointer = Some(super::tools::screen(&s, kelvin_engine::geom::V2::new(2_000_000, 100_000)));
    s.run_kicad_action("pcbnew.PointEditor.addCorner");
    let after = s.engine.as_ref().unwrap().query("board_item.vertices", &serde_json::json!({ "id": poly })).unwrap();
    assert_eq!(after["vertices"].as_array().unwrap().len(), 5, "Insert adds a corner on the side under the pointer");
}

#[test]
fn select_rows_columns_and_table_extend_the_selected_cells_to_whole_rows_columns_and_the_table() {
    use kelvin_engine::pcb::item::Drawing;
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    super::tools::table_cells_scene(&mut s);
    let (table, columns, count) = match s.engine.as_ref().unwrap().design().pcb().drawings.iter().rev().find_map(|d| match d { Drawing::Table(t) => Some(t), _ => None }) {
        Some(t) => (t.uuid, t.col_count as usize, t.cells.iter().map(|c| c.textbox.uuid).collect::<Vec<_>>()),
        None => panic!("the scene adds a table"),
    };
    s.set_selection([count[columns + 1]].into_iter().collect());
    s.run_kicad_action("common.InteractiveSelection.Rows");
    let rows: Vec<_> = (0..count.len()).filter(|k| s.selected.contains(&count[*k])).collect();
    assert_eq!(rows, (columns..2 * columns).collect::<Vec<_>>(), "the row of the cell");
    s.set_selection([count[columns + 1]].into_iter().collect());
    s.run_kicad_action("common.InteractiveSelection.SelectColumns");
    let cols: Vec<_> = (0..count.len()).filter(|k| s.selected.contains(&count[*k])).collect();
    assert_eq!(cols, (0..count.len()).filter(|k| k % columns == 1).collect::<Vec<_>>(), "the column of the cell");
    s.run_kicad_action("common.InteractiveSelection.SelectTable");
    assert_eq!(s.selected.iter().copied().collect::<Vec<_>>(), vec![table], "the table replaces the cells");
}

#[test]
fn enter_and_end_click_and_double_click_at_the_cursor_when_no_other_action_of_the_key_is_enabled() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    let at = s.engine.as_ref().unwrap().design().pcb().tracks.iter().find_map(|track| match track {
        kelvin_engine::pcb::track::BoardTrack::Track(track) => Some(kelvin_engine::geom::V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2)),
        _ => None,
    }).expect("the board has a track");
    s.canvases[super::BOARD].jump_to(([f64::from(at.x), f64::from(at.y)], 2e-5));
    s.ui.pointer = Some(super::tools::screen(&s, at));
    s.ui.inspector_open = false;
    assert!(press(&mut s, "enter"));
    assert!(!s.selected.is_empty(), "Enter clicks at the cursor");
    assert!(!s.ui.inspector_open);
    assert!(press(&mut s, "end"));
    assert!(s.ui.inspector_open, "End double-clicks at the cursor");
}

#[test]
fn select_rows_columns_and_table_work_on_the_cells_of_a_schematic_table() {
    use kelvin_engine::sch::screen::SchItem;
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.keymap = Keymap::new(Preset::KiCad);
    s.set_view(View::Schematic);
    let document = {
        let schematic = s.engine.as_ref().unwrap().design().schematic();
        schematic.screens[schematic.hierarchy[0].screen].file.file_name().unwrap().to_string_lossy().into_owned()
    };
    s.engine_call(kelvin_engine::core::Call { command: "table.add".into(), args: serde_json::json!({ "document": document, "start": [20_000_000, 20_000_000], "end": [140_000_000, 60_000_000], "cells": (0..12).map(|k| format!("c{k}")).collect::<Vec<_>>() }) });
    let (table, columns, cells) = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
            SchItem::Table(table) => Some((table.uuid, table.column_count as usize, table.cells.iter().map(|cell| cell.uuid).collect::<Vec<_>>())),
            _ => None,
        }).expect("the table was added")
    };
    assert!(columns >= 2 && cells.len() >= 2 * columns, "{} cells in {columns} columns", cells.len());
    s.set_selection([cells[columns + 1]].into_iter().collect());
    s.run_kicad_action("common.InteractiveSelection.Rows");
    let picked = |s: &State| -> Vec<usize> { (0..cells.len()).filter(|k| s.selected.contains(&cells[*k])).collect() };
    assert_eq!(picked(&s), (columns..2 * columns).collect::<Vec<_>>(), "the row of the cell");
    s.set_selection([cells[columns + 1]].into_iter().collect());
    s.run_kicad_action("common.InteractiveSelection.SelectColumns");
    assert_eq!(picked(&s), (0..cells.len()).filter(|k| k % columns == 1).collect::<Vec<_>>(), "the column of the cell");
    s.run_kicad_action("common.InteractiveSelection.SelectTable");
    assert_eq!(s.selected.iter().copied().collect::<Vec<_>>(), vec![table], "the table replaces the cells");
}
