// Port of KiCad 10.0.8 pcbnew/dialogs/panel_pcbnew_action_plugins.cpp (TransferDataToWindow, TransferDataFromWindow, OnMoveUpButtonClick, OnMoveDownButtonClick, OnReloadButtonClick) and PCB_EDIT_FRAME::GetOrderedActionPlugins of pcbnew/toolbars_pcb_editor.cpp.

use rune::{Color, Cursor, El, ScrollSpec, col, row, text};
use rune_kit::Checkbox;
use serde_json::{Value, json};

use super::pages::File;
use super::{Preferences, panel};
use crate::shell::State;
use crate::shell::palette::form::chip;
use crate::shell::plugin_runner::{Entry, ordered};
use crate::theme::{Colors, radius, space, text as ty};

const SETTING: &str = "action_plugins";
const ROW_H: f32 = 30.0;
const NAME_W: f32 = 200.0;

impl Preferences {
    pub fn plugin_rows(&self) -> Vec<(Entry, bool)> {
        ordered(&self.plugin_entries, self.json(File::Pcbnew, SETTING).unwrap_or(&Value::Null))
    }

    fn store_plugins(&mut self, rows: &[(Entry, bool)]) {
        self.put(File::Pcbnew, SETTING, Value::Array(rows.iter().map(|(entry, visible)| json!({ entry.path.as_str(): visible })).collect()));
    }
}

impl State {
    pub fn plugin_select(&mut self, index: usize) {
        panel(self).plugin_selected = index;
    }

    pub fn plugin_toggle(&mut self, index: usize) {
        let preferences = panel(self);
        let mut rows = preferences.plugin_rows();
        let Some(row) = rows.get_mut(index) else { return };
        row.1 = !row.1;
        preferences.plugin_selected = index;
        preferences.store_plugins(&rows);
    }

    pub fn plugin_move(&mut self, up: bool) {
        let preferences = panel(self);
        let mut rows = preferences.plugin_rows();
        let row = preferences.plugin_selected;
        let other = if up { row.checked_sub(1) } else { Some(row + 1).filter(|&other| other < rows.len()) };
        let Some(other) = other.filter(|_| row < rows.len()) else { return };
        rows.swap(row, other);
        preferences.store_plugins(&rows);
        preferences.plugin_selected = other;
    }

    pub fn plugin_reload(&mut self) {
        self.refresh_plugins();
        let entries = self.plugins.entries.clone();
        let preferences = panel(self);
        preferences.plugin_entries = entries;
        preferences.plugin_selected = 0;
    }
}

pub fn view(p: &Preferences, c: &Colors) -> El {
    let rows = p.plugin_rows();
    let selected = p.plugin_selected.min(rows.len().saturating_sub(1));
    let empty = rows.is_empty().then(|| text("No action plugins are installed. Put them in the scripting folders and press Reload.").font(ty::LABEL).color(c.ink_muted).wrap().px(12.0).py(6.0));
    let items = rows.into_iter().enumerate().map(|(index, (entry, visible))| {
        let on = index == selected;
        let check = Checkbox::new(visible).on_toggle(move |s: &mut State| s.plugin_toggle(index)).build(&p.kit).key(format!("preferences-plugin-visible-{index}")).label(format!("Show {} in the toolbar", entry.name));
        row()
            .key(format!("preferences-plugin-{index}"))
            .h(ROW_H)
            .px(12.0)
            .gap(12.0)
            .items_center()
            .radius(radius::ROW)
            .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
            .hover(c.hover)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .role("option")
            .checked(on)
            .label(entry.name.clone())
            .on_press(move |s: &mut State| s.plugin_select(index))
            .child(check)
            .child(text(entry.name).font(ty::LABEL).color(c.ink).w(NAME_W).truncate())
            .child(text(entry.description).font(ty::LABEL).color(c.ink_muted).truncate().grow(1.0).min_w(0.0))
    });
    let button = |key: &str, label: &str, on_press: fn(&mut State)| chip(format!("preferences-plugin-{key}"), label.to_owned(), false, c).on_press(on_press);
    let actions = row()
        .gap(6.0)
        .px(space::ROW_PAD)
        .flex_wrap()
        .child(button("up", "Move up", |s| s.plugin_move(true)))
        .child(button("down", "Move down", |s| s.plugin_move(false)))
        .child(button("reload", "Reload plugins", State::plugin_reload));
    col().gap(4.0).child(col().key("preferences-plugin-list").gap(1.0).px(space::ROW_PAD).max_h(260.0).scroll(ScrollSpec { stick_bottom: false }).children(items).children(empty)).child(actions)
}
