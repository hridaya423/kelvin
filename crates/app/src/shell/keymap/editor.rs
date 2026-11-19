// Port of KiCad 10.0.8 common/widgets/widget_hotkey_list.cpp and common/dialogs/panel_hotkeys_editor.cpp.

use std::collections::BTreeMap;
use std::path::Path;

use kelvin_engine::action::hotkey_store::{HotkeyStore, get_section_name};
use kelvin_engine::action::hotkeys_basic::*;
use kelvin_engine::action::{BoundAction, default_bindings};
use kelvin_engine::project::user_settings_dir;
use rune::{Key, KeyEvent, TextEdit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Section(usize),
    Hotkey(usize, usize),
}

/// A key change that waits for the user to accept a conflict, as `WIDGET_HOTKEY_LIST::resolveKeyConflicts` asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub at: (usize, usize),
    pub alternate: bool,
    pub key: i32,
    pub message: String,
}

pub struct Editor {
    pub store: HotkeyStore<'static>,
    pub filter: TextEdit,
    pub shown: Vec<Line>,
    pub selected: Option<(usize, usize)>,
    pub capture: Option<((usize, usize), bool)>,
    pub conflict: Option<Conflict>,
    pub notice: Option<String>,
}

/// `WIDGET_HOTKEY_LIST`'s reserved keys.
const RESERVED: [&str; 2] = ["Ctrl+Tab", "Ctrl+Shift+Tab"];

/// KiCad's actions with the hotkeys of the user's `user.hotkeys`, as each KiCad frame loads them.
pub fn bound_actions() -> Vec<BoundAction<'static>> {
    let mut bound = default_bindings();
    if let Some(dir) = user_settings_dir() {
        read_hot_key_config_into_actions(&dir.join("user.hotkeys"), &mut bound);
    }
    bound
}

/// `HOTKEY_FILTER::FilterMatches`: the friendly name or the primary key's name contains the filter, ignoring case.
fn filter_matches(filter: &str, label: &str, keycode: i32) -> bool {
    let filter = filter.to_uppercase();
    filter.is_empty() || label.to_uppercase().contains(&filter) || key_name_from_key_code(keycode).to_uppercase().contains(&filter)
}

/// `WIDGET_HOTKEY_LIST::MapKeypressToKeycode`, from a Rune key event; `None` for Escape and for a key KiCad has no
/// code for.
pub fn keycode_of(ev: &KeyEvent) -> Option<i32> {
    let mut key = match &ev.key {
        Key::Escape => return None,
        Key::Text(t) => {
            let mut chars = t.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii() => c.to_ascii_uppercase() as i32,
                _ => return None,
            }
        }
        Key::Command(c) if c.is_ascii() => c.to_ascii_uppercase() as i32,
        Key::Enter => WXK_RETURN,
        Key::Tab => WXK_TAB,
        Key::Backspace => WXK_BACK,
        Key::Delete => WXK_DELETE,
        Key::Insert => WXK_INSERT,
        Key::Home => WXK_HOME,
        Key::End => WXK_END,
        Key::Left => WXK_LEFT,
        Key::Right => WXK_RIGHT,
        Key::Up => WXK_UP,
        Key::Down => WXK_DOWN,
        Key::PageUp => WXK_PAGEUP,
        Key::PageDown => WXK_PAGEDOWN,
        Key::Function(n @ 1..=24) => WXK_F1 + i32::from(*n) - 1,
        _ => return None,
    };
    let letter = (b'A' as i32..=b'Z' as i32).contains(&key);
    if ev.mods.shift && (letter || key > 256 || key == WXK_TAB || key == WXK_SPACE) {
        key |= MD_SHIFT;
    }
    if ev.mods.cmd || ev.mods.ctrl {
        key |= MD_CTRL;
    }
    if ev.mods.alt {
        key |= MD_ALT;
    }
    Some(key)
}

impl Editor {
    pub fn new() -> Editor {
        let mut editor = Editor {
            store: HotkeyStore::init(bound_actions(), true),
            filter: TextEdit::new(""),
            shown: Vec::new(),
            selected: None,
            capture: None,
            conflict: None,
            notice: None,
        };
        editor.update_shown_items();
        editor
    }

    /// `WIDGET_HOTKEY_LIST::updateShownItems`: every section, with the hotkeys that match the filter.
    pub fn update_shown_items(&mut self) {
        let filter = self.filter.text.trim().to_owned();
        self.shown.clear();
        for (i, section) in self.store.get_sections().iter().enumerate() {
            self.shown.push(Line::Section(i));
            for (j, hotkey) in section.hot_keys.iter().enumerate() {
                let action = self.store.actions[hotkey.actions[0]].action;
                if filter_matches(&filter, action.get_friendly_name(), hotkey.edit_keycode) {
                    self.shown.push(Line::Hotkey(i, j));
                }
            }
        }
        if self.selected.is_some_and(|at| !self.shown.contains(&Line::Hotkey(at.0, at.1))) {
            self.selected = None;
        }
    }

    pub fn section_name(&self, section: usize) -> &str {
        &self.store.get_sections()[section].section_name
    }

    /// The four columns of `WIDGET_HOTKEY_LIST::updateFromClientData`: the label (with " *" for an unsaved change),
    /// the key, the alternate key, and the description.
    pub fn columns(&self, (i, j): (usize, usize)) -> [String; 4] {
        let hotkey = &self.store.get_sections()[i].hot_keys[j];
        let bound = &self.store.actions[hotkey.actions[0]];
        let action = bound.action;
        let mut label = action.get_friendly_name().to_owned();
        if label.is_empty() {
            label = action.name.to_owned();
        }
        label = label.replace("...", "").replace('\u{2026}', "");
        if hotkey.edit_keycode != bound.hot_key {
            label.push_str(" *");
        }
        let description = action.get_description().replace(['\n', '\r'], " ");
        [label, key_name_from_key_code(hotkey.edit_keycode), key_name_from_key_code(hotkey.edit_keycode_alt), description]
    }

    fn action_index(&self, (i, j): (usize, usize)) -> usize {
        self.store.get_sections()[i].hot_keys[j].actions[0]
    }

    /// `WIDGET_HOTKEY_LIST::editItem` after the prompt gave `key` (0 clears): a reserved key is refused, a conflict
    /// waits for `accept_conflict`.
    pub fn edit_item(&mut self, at: (usize, usize), key: i32, alternate: bool) {
        if let Some(name) = RESERVED.iter().find(|name| key != 0 && key_code_from_key_name(name) == key) {
            self.notice = Some(format!("'{name}' is a reserved hotkey in KiCad and cannot be assigned."));
            return;
        }
        self.change_hotkey(at, key, alternate);
    }

    /// `WIDGET_HOTKEY_LIST::changeHotkey`. KiCad compares the new key with the primary key also when it sets the
    /// alternate one; that is kept.
    fn change_hotkey(&mut self, at: (usize, usize), key: i32, alternate: bool) {
        let (_, exists) = key_name_from_key_code_found(key);
        let hotkey = &self.store.get_sections()[at.0].hot_keys[at.1];
        if !exists || hotkey.edit_keycode == key {
            return;
        }
        if key != 0
            && let Some(other) = self.store.check_key_conflicts(self.action_index(at), key)
        {
            let action = self.store.actions[other.actions[0]].action;
            let message = format!(
                "'{}' is already assigned to '{}' in section '{}'. Both bindings are kept, but only one runs per key press. Continue?",
                key_name_from_key_code(key),
                action.get_friendly_name(),
                get_section_name(action)
            );
            self.conflict = Some(Conflict { at, alternate, key, message });
            return;
        }
        self.set_key(at, key, alternate);
    }

    fn set_key(&mut self, at: (usize, usize), key: i32, alternate: bool) {
        let hotkey = &mut self.store.get_sections_mut()[at.0].hot_keys[at.1];
        if alternate {
            hotkey.edit_keycode_alt = key;
        } else {
            hotkey.edit_keycode = key;
        }
    }

    pub fn accept_conflict(&mut self) {
        if let Some(conflict) = self.conflict.take() {
            self.set_key(conflict.at, conflict.key, conflict.alternate);
        }
    }

    pub fn reject_conflict(&mut self) {
        self.conflict = None;
    }

    /// `WIDGET_HOTKEY_LIST::resetItem` with `ID_RESET`: the keys the row had when the editor opened.
    pub fn undo_changes(&mut self, at: (usize, usize)) {
        let bound = self.store.actions[self.action_index(at)];
        self.change_hotkey(at, bound.hot_key, false);
        self.change_hotkey(at, bound.hot_key, true);
    }

    /// `ID_DEFAULT`: the action's default keys.
    pub fn restore_defaults(&mut self, at: (usize, usize)) {
        let action = self.store.actions[self.action_index(at)].action;
        self.change_hotkey(at, action.get_default_hot_key(), false);
        self.change_hotkey(at, action.get_default_hot_key_alt(), true);
    }

    /// `ID_CLEAR` and `ID_CLEAR_ALT`.
    pub fn clear(&mut self, at: (usize, usize), alternate: bool) {
        self.change_hotkey(at, 0, alternate);
    }

    /// `WIDGET_HOTKEY_LIST::ResetAllHotkeys`: every hotkey, shown or not, to its default or to the keys it had when
    /// the editor opened.
    pub fn reset_all(&mut self, to_default: bool) {
        if to_default {
            self.store.reset_all_hotkeys_to_default();
        } else {
            self.store.reset_all_hotkeys_to_original();
        }
        self.update_shown_items();
    }

    /// `PANEL_HOTKEYS_EDITOR::ImportHotKeys`: the file's keys overlay the editor's.
    pub fn import(&mut self, file: &Path) {
        let mut imported = BTreeMap::new();
        read_hot_key_config(file, &mut imported);
        let names: Vec<Vec<&'static str>> =
            self.store.get_sections().iter().map(|s| s.hot_keys.iter().map(|h| self.store.actions[h.actions[0]].action.name).collect()).collect();
        for (section, names) in self.store.get_sections_mut().iter_mut().zip(names) {
            for (hotkey, name) in section.hot_keys.iter_mut().zip(names) {
                if let Some(&(primary, alternate)) = imported.get(name) {
                    hotkey.edit_keycode = primary;
                    hotkey.edit_keycode_alt = alternate;
                }
            }
        }
        self.update_shown_items();
    }

    /// `PANEL_HOTKEYS_EDITOR::TransferDataFromWindow`: the editor's keys go to the actions, and `WriteHotKeyConfig`
    /// writes them over the file's. The store's pseudo actions (gestures, platform commands) have no name and are
    /// not in the panel's action list, so they are not written.
    pub fn write(&mut self, file: &Path) -> std::io::Result<()> {
        self.store.save_all_hotkeys();
        let actions: Vec<BoundAction> = self.store.actions.iter().filter(|b| !b.action.name.is_empty()).copied().collect();
        write_hot_key_config(file, &actions)
    }
}

#[cfg(test)]
mod tests {
    use kelvin_engine::action::find_action;

    use super::*;

    fn at(editor: &Editor, name: &str) -> (usize, usize) {
        for (i, section) in editor.store.get_sections().iter().enumerate() {
            for (j, hotkey) in section.hot_keys.iter().enumerate() {
                if editor.store.actions[hotkey.actions[0]].action.name == name {
                    return (i, j);
                }
            }
        }
        panic!("{name} is not in the editor");
    }

    fn defaults() -> Editor {
        let mut editor = Editor {
            store: HotkeyStore::init(default_bindings(), true),
            filter: TextEdit::new(""),
            shown: Vec::new(),
            selected: None,
            capture: None,
            conflict: None,
            notice: None,
        };
        editor.update_shown_items();
        editor
    }

    #[test]
    fn a_key_in_use_asks_before_it_moves() {
        let mut editor = defaults();
        let zoom = at(&editor, "common.Control.zoomFitScreen");
        let save = find_action("common.Control.save").unwrap().default_hotkey;
        editor.edit_item(zoom, save, false);
        let conflict = editor.conflict.clone().expect("Ctrl+S is Save's key");
        assert!(conflict.message.starts_with("'Ctrl+S' is already assigned to 'Save' in section 'Common'."), "{}", conflict.message);
        assert_eq!(editor.columns(zoom)[1], "Home");
        editor.accept_conflict();
        assert_eq!(editor.columns(zoom)[1], "Ctrl+S");
        assert!(editor.columns(zoom)[0].ends_with(" *"));
        editor.undo_changes(zoom);
        assert_eq!(editor.columns(zoom)[1], "Home");
        editor.edit_item(zoom, key_code_from_key_name("Ctrl+Tab"), false);
        assert_eq!(editor.notice.as_deref(), Some("'Ctrl+Tab' is a reserved hotkey in KiCad and cannot be assigned."));
    }

    #[test]
    fn the_filter_matches_names_and_keys() {
        let mut editor = defaults();
        editor.filter = TextEdit::new("zoom to fit");
        editor.update_shown_items();
        let hotkeys: Vec<&Line> = editor.shown.iter().filter(|l| matches!(l, Line::Hotkey(..))).collect();
        assert!(!hotkeys.is_empty() && hotkeys.len() < 20);
        editor.filter = TextEdit::new("ctrl+shift+z");
        editor.update_shown_items();
        assert!(editor.shown.iter().any(|l| matches!(l, Line::Hotkey(..))));
    }

    /// The file equals `WriteHotKeyConfig`'s for the same changes: every named action once, sorted by name, the
    /// name, a tab, the key name, a tab, the alternate's name, and a newline.
    #[test]
    fn the_written_file_is_kicads() {
        let dir = std::env::temp_dir().join(format!("kelvin-hotkeys-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("user.hotkeys");
        let _ = std::fs::remove_file(&file);
        let mut editor = defaults();
        let changes = [("pcbnew.InteractiveRouter.SingleTrack", "Shift+X", false), ("eeschema.InteractiveDrawing.placeSymbol", "Alt+F5", true), ("common.Control.zoomFitScreen", "", false)];
        for (name, key, alternate) in changes {
            let row = at(&editor, name);
            editor.edit_item(row, key_code_from_key_name(key), alternate);
            editor.accept_conflict();
        }
        editor.write(&file).unwrap();
        let written = std::fs::read_to_string(&file).unwrap();

        let mut expected: BTreeMap<&str, (i32, i32)> = kelvin_engine::action::ACTIONS.iter().map(|a| (a.name, (a.get_default_hot_key(), a.get_default_hot_key_alt()))).collect();
        for (name, key, alternate) in changes {
            let entry = expected.get_mut(name).unwrap();
            if alternate { entry.1 = key_code_from_key_name(key) } else { entry.0 = key_code_from_key_name(key) }
        }
        let text: String = expected.iter().map(|(name, (a, b))| format!("{name}\t{}\t{}\n", key_name_from_key_code(*a), key_name_from_key_code(*b))).collect();
        assert_eq!(written, text);
        assert!(written.contains("pcbnew.InteractiveRouter.SingleTrack\tShift+X\t\n"));

        let mut reread = defaults();
        reread.import(&file);
        let row = at(&reread, "eeschema.InteractiveDrawing.placeSymbol");
        assert_eq!(reread.columns(row)[2], "Alt+F5");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn key_events_become_kicad_codes() {
        use rune::Mods;
        let ev = |key: Key, shift: bool, cmd: bool| KeyEvent { key, mods: Mods { shift, cmd, ..Mods::default() } };
        assert_eq!(keycode_of(&ev(Key::Text("x".into()), false, false)), Some('X' as i32));
        assert_eq!(keycode_of(&ev(Key::Text("X".into()), true, false)), Some(MD_SHIFT + 'X' as i32));
        assert_eq!(keycode_of(&ev(Key::Text("%".into()), true, false)), Some('%' as i32));
        assert_eq!(keycode_of(&ev(Key::Command('z'), true, true)), Some(MD_CTRL + MD_SHIFT + 'Z' as i32));
        assert_eq!(keycode_of(&ev(Key::Function(5), false, false)), Some(WXK_F1 + 4));
        assert_eq!(keycode_of(&ev(Key::Escape, false, false)), None);
    }
}
