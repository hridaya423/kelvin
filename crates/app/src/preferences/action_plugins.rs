// Port of KiCad 10.0.8 pcbnew/dialogs/panel_pcbnew_action_plugins.cpp (TransferDataToWindow, TransferDataFromWindow, OnMoveUpButtonClick, OnMoveDownButtonClick, OnReloadButtonClick) and PCB_EDIT_FRAME::GetOrderedActionPlugins of pcbnew/toolbars_pcb_editor.cpp.

use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, icon, row, text};
use rune_kit::Checkbox;
use serde_json::{Value, json};

use super::pages::File;
use super::{Preferences, panel};
use crate::shell::{State, icons};
use crate::shell::palette::form::chip;
use crate::shell::plugin_runner::{Entry, ordered};
use crate::theme::{Colors, radius, space, text as ty};

const SETTING: &str = "action_plugins";
const ROW_H: f32 = 30.0;
const NAME_W: f32 = 200.0;
const SHOW_W: f32 = 84.0;
const CLASS_W: f32 = 140.0;
const ICON: f32 = 16.0;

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
        let icons = self.plugins.icons();
        let trace = self.plugins.trace.clone();
        let python: Vec<String> = entries.iter().filter(|entry| self.plugins.has_python_environment(&entry.path)).map(|entry| entry.path.clone()).collect();
        let preferences = panel(self);
        preferences.plugin_entries = entries;
        preferences.plugin_icons = icons;
        preferences.plugin_trace = trace;
        preferences.plugin_python = python;
        preferences.plugin_errors_shown = false;
        preferences.plugin_selected = 0;
    }

    pub fn plugin_show_errors(&mut self) {
        let preferences = panel(self);
        preferences.plugin_errors_shown = !preferences.plugin_errors_shown;
    }

    pub fn plugin_recreate_environment(&mut self) {
        let preferences = panel(self);
        let Some(path) = preferences.plugin_rows().get(preferences.plugin_selected).map(|(entry, _)| entry.path.clone()) else { return };
        let started = self.plugins.recreate_environment(&path);
        let words = if started { "The environment of the plugin is made again." } else { "The environment of the plugin cannot be made again." };
        self.toast("Plugins", words, false);
    }
}

pub fn view(p: &Preferences, c: &Colors) -> El {
    let rows = p.plugin_rows();
    let selected = p.plugin_selected.min(rows.len().saturating_sub(1));
    let python = rows.get(selected).is_some_and(|(entry, _)| p.plugin_python.contains(&entry.path));
    let empty = rows.is_empty().then(|| text("No action plugins are installed. Put them in the scripting folders and press Reload.").font(ty::LABEL).color(c.ink_muted).wrap().px(12.0).py(6.0));
    let header_cell = |label: &str| text(label.to_owned()).font(ty::LABEL_STRONG).color(c.ink_muted).truncate();
    let header = row()
        .key("preferences-plugin-header")
        .px(space::ROW_PAD + 12.0)
        .gap(12.0)
        .items_center()
        .h(ROW_H)
        .child(header_cell("Action").w(NAME_W))
        .child(header_cell("Show Button").w(SHOW_W))
        .child(header_cell("Plugin").w(CLASS_W))
        .child(header_cell("Description").grow(1.0).min_w(0.0));
    let items = rows.into_iter().enumerate().map(|(index, (entry, visible))| {
        let on = index == selected;
        let check = Checkbox::new(visible).on_toggle(move |s: &mut State| s.plugin_toggle(index)).build(&p.kit).key(format!("preferences-plugin-visible-{index}")).label(format!("Show {} in the toolbar", entry.name));
        let picture = match p.plugin_icons.get(&entry.path) {
            Some(pixels) => el().key(format!("preferences-plugin-icon-{index}")).w(ICON).h(ICON).pixels_fit(pixels, SurfaceFit::Fit),
            None => icon(&icons::PLUGIN, ICON).key(format!("preferences-plugin-icon-{index}")).color(c.ink_muted),
        };
        row()
            .key(format!("preferences-plugin-{index}"))
            .h(ROW_H)
            .px(12.0)
            .gap(12.0)
            .items_center()
            .radius(radius::ROW)
            .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
            .hover(c.hover).press(c.pressed)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .role("option")
            .checked(on)
            .label(entry.name.clone())
            .on_press(move |s: &mut State| s.plugin_select(index))
            .child(row().gap(6.0).items_center().w(NAME_W).child(picture).child(text(entry.name).font(ty::LABEL).color(c.ink).truncate().grow(1.0).min_w(0.0)))
            .child(row().w(SHOW_W).child(check))
            .child(text(entry.class_name).font(ty::LABEL).color(c.ink_muted).w(CLASS_W).truncate())
            .child(text(entry.description).font(ty::LABEL).color(c.ink_muted).truncate().grow(1.0).min_w(0.0))
    });
    let button = |key: &str, label: &str, on_press: fn(&mut State)| chip(format!("preferences-plugin-{key}"), label.to_owned(), false, c).on_press(on_press);
    let actions = row()
        .gap(6.0)
        .px(space::ROW_PAD)
        .flex_wrap()
        .child(button("up", "Move up", |s| s.plugin_move(true)))
        .child(button("down", "Move down", |s| s.plugin_move(false)))
        .child(button("directory", "Open plugin directory", State::open_plugin_directory))
        .child(button("reload", "Reload plugins", State::plugin_reload))
        .children((!p.plugin_trace.is_empty()).then(|| button("errors", "Show plugin errors", State::plugin_show_errors)))
        .children(python.then(|| button("environment", "Recreate plugin environment", State::plugin_recreate_environment)));
    let errors = (p.plugin_errors_shown && !p.plugin_trace.is_empty()).then(|| {
        col().key("preferences-plugin-errors").px(space::ROW_PAD).max_h(160.0).scroll(ScrollSpec { stick_bottom: false }).child(text(p.plugin_trace.clone()).font(ty::MONO).color(c.ink).wrap().px(8.0).py(6.0))
    });
    col()
        .gap(4.0)
        .child(header)
        .child(col().key("preferences-plugin-list").gap(1.0).px(space::ROW_PAD).max_h(260.0).scroll(ScrollSpec { stick_bottom: false }).children(items).children(empty))
        .child(actions)
        .children(errors)
}
