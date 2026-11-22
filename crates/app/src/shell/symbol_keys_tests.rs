use kelvin_engine::action::find_action;
use kelvin_engine::action::hotkeys_basic::*;
use rune::{Key, KeyEvent, Mods, Tx};

use super::keymap::{Area, Keymap, Preset};

pub(in crate::shell) const SYMBOL_EDITOR_HOTKEYS: &[&str] = &[
    "common.Control.cursorClick",
    "common.Control.cursorDblClick",
    "common.Control.cursorDown",
    "common.Control.cursorLeft",
    "common.Control.cursorRight",
    "common.Control.cursorUp",
    "common.Control.gridFast1",
    "common.Control.gridFast2",
    "common.Control.gridFastCycle",
    "common.Control.gridNext",
    "common.Control.gridPrev",
    "common.Control.libraryTreeSearch",
    "common.Control.resetLocalCoords",
    "common.Control.save",
    "common.Control.showDatasheet",
    "common.Control.toggleGridOverrides",
    "common.Control.toggleUnits",
    "common.Control.zoomCenter",
    "common.Interactive.copy",
    "common.Interactive.copyAsText",
    "common.Interactive.cut",
    "common.Interactive.cycleArcEditMode",
    "common.Interactive.duplicate",
    "common.Interactive.find",
    "common.Interactive.findAndReplace",
    "common.Interactive.findNext",
    "common.Interactive.paste",
    "common.Interactive.selectAll",
    "common.Interactive.undo",
    "common.Interactive.unselectAll",
    "common.SuiteControl.openPreferences",
    "eeschema.EditorControl.editLibSymbolWithSymbolEditor",
    "eeschema.EditorControl.importGraphics",
    "eeschema.EditorControl.nextNetItem",
    "eeschema.InteractiveEdit.mirrorH",
    "eeschema.InteractiveEdit.mirrorV",
    "eeschema.InteractiveEdit.properties",
    "eeschema.InteractiveEdit.rotateCCW",
    "eeschema.InteractiveEdit.rotateCW",
    "eeschema.InteractiveEdit.swap",
    "eeschema.InteractiveMove.move",
    "eeschema.InteractiveSelection.SelectConnection",
    "eeschema.InteractiveSelection.SelectNode",
    "eeschema.SymbolDrawing.placeSymbolPin",
    "eeschema.SymbolLibraryControl.newSymbol",
    "eeschema.SymbolLibraryControl.saveLibraryAs",
];

const UNBOUND: &[(&str, &str)] = &[
    ("common.Control.cursorClick", "Kelvin has no keyboard cursor that clicks"),
    ("common.Control.cursorDblClick", "Kelvin has no keyboard cursor that double-clicks"),
    ("common.Control.toggleGridOverrides", "Kelvin has no model of the grid overrides"),
    ("common.Interactive.cycleArcEditMode", "the arc point editor of the symbol editor has no mode cycle"),
    ("common.Interactive.duplicate", "the symbol editor has no clipboard of items: no command copies, cuts, pastes or duplicates items"),
    ("eeschema.InteractiveSelection.SelectConnection", "KiCad returns an empty set in the symbol editor (no connection graph)"),
    ("eeschema.InteractiveSelection.SelectNode", "Alt+3 runs the 3D viewer action in this keymap and nothing in KiCad's symbol editor"),
];

fn event_of(code: i32) -> KeyEvent {
    let key = code & !MD_MODIFIER_MASK;
    let (shift, cmd, alt) = (code & MD_SHIFT != 0, code & MD_CTRL != 0, code & MD_ALT != 0);
    let letter = (b'A' as i32..=b'Z' as i32).contains(&key);
    let key = match key {
        WXK_RETURN => Key::Enter,
        WXK_TAB => Key::Tab,
        WXK_END => Key::End,
        WXK_LEFT => Key::Left,
        WXK_RIGHT => Key::Right,
        WXK_UP => Key::Up,
        WXK_DOWN => Key::Down,
        k if (WXK_F1..WXK_F1 + 24).contains(&k) => Key::Function((k - WXK_F1 + 1) as u8),
        k if cmd => Key::Command((k as u8 as char).to_ascii_lowercase()),
        k if letter && shift => Key::Text((k as u8 as char).to_string()),
        k if letter => Key::Text((k as u8 as char).to_ascii_lowercase().to_string()),
        k => Key::Text((k as u8 as char).to_string()),
    };
    KeyEvent { key, mods: Mods { shift, cmd, alt, ..Mods::default() } }
}

#[test]
fn each_default_hotkey_of_an_action_that_the_symbol_editor_handles_runs_that_action_with_the_kicad_keys() {
    let keymap = Keymap::new(Preset::KiCad);
    let mut wrong = Vec::new();
    let mut fixed = Vec::new();
    for &id in SYMBOL_EDITOR_HOTKEYS {
        let code = find_action(id).unwrap_or_else(|| panic!("{id} is an action of KiCad")).get_default_hot_key();
        let ran = keymap.actions(&event_of(code), &Tx::default(), Area::Symbol).first().copied();
        let row = if id == "eeschema.InteractiveMove.move" { "pcbnew.InteractiveMove.move" } else { id };
        let expected = keymap.binds.iter().find(|b| b.id == row).map(|b| b.action);
        let works = expected.is_some() && ran == expected;
        match (works, UNBOUND.iter().any(|(name, _)| *name == id)) {
            (false, false) => wrong.push(format!("{id}: pressed {code:#x}, ran {ran:?}, wanted {expected:?}")),
            (true, true) => fixed.push(id),
            _ => {}
        }
    }
    assert!(wrong.is_empty(), "{} of {} keys run another action or none: {}", wrong.len(), SYMBOL_EDITOR_HOTKEYS.len(), wrong.join("; "));
    assert!(fixed.is_empty(), "these keys work now, drop them from UNBOUND: {fixed:?}");
}
