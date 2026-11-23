// Port of KiCad 10.0.8 kicad/dialogs/dialog_edit_cfg.cpp (the grid of the keys of `kicad_advanced`: TransferDataToWindow, OnCellChange, OnResetDefault, OnCellLeftDClick, applyFilter, saveSettings).

use kelvin_engine::project::advanced_config::AdvancedConfig;
use kelvin_engine::project::advanced_entries::{ENTRIES, FILE_NAME, Kind, saved_text, user_file, value_texts};
use kelvin_engine::project::user_settings_dir;
use rune::{El, ScrollSpec, TextEdit, col, el, row, text};
use rune_kit::{Checkbox, TextInput};

use super::{Preferences, panel};
use crate::dialogs::session_only;
use crate::shell::State;
use crate::shell::chrome::group_label;
use crate::shell::palette::form::chip;
use crate::theme::{Colors, space, text as ty};

pub struct Advanced {
    pub file: String,
    pub order: Vec<usize>,
    pub memory: Vec<String>,
    pub values: Vec<String>,
    pub extant: Vec<bool>,
    pub edits: Vec<TextEdit>,
    pub filter: TextEdit,
}

impl Advanced {
    pub fn read(file: String) -> Advanced {
        let values = value_texts(&file);
        let mut order: Vec<usize> = (0..ENTRIES.len()).collect();
        order.sort_by_key(|&index| ENTRIES[index].key.to_lowercase());
        let extant = ENTRIES.iter().zip(&values).map(|(entry, value)| entry.default_text() != *value).collect();
        let edits = values.iter().map(|value| TextEdit::new(value.clone())).collect();
        Advanced { file, order, memory: values.clone(), values, extant, edits, filter: TextEdit::new("") }
    }

    pub fn shown(&self) -> Vec<usize> {
        let filter = self.filter.text.to_uppercase();
        self.order.iter().copied().filter(|&index| filter.is_empty() || ENTRIES[index].key.to_uppercase().contains(&filter)).collect()
    }

    fn commit(&mut self, index: usize, value: String) {
        self.edits[index] = TextEdit::new(value.clone());
        self.values[index] = value;
        self.extant[index] = true;
        self.save();
    }

    fn save(&mut self) {
        for index in 0..ENTRIES.len() {
            if self.extant[index] {
                self.memory[index] = self.values[index].clone();
            }
        }
        self.file = saved_text(&self.file, &self.memory);
    }
}

pub fn filter_of(s: &mut State) -> &mut TextEdit {
    &mut panel(s).advanced.as_mut().expect("the page holds the grid").filter
}

fn value_of(s: &mut State, index: usize) -> &mut TextEdit {
    &mut panel(s).advanced.as_mut().expect("the page holds the grid").edits[index]
}

fn write_file(s: &mut State) {
    let Some(advanced) = panel(s).advanced.as_ref() else { return };
    let text = advanced.file.clone();
    if !session_only()
        && let Some(dir) = user_settings_dir()
    {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(FILE_NAME), &text);
        s.ui.advanced = AdvancedConfig::from_user_settings();
    } else {
        s.ui.advanced = AdvancedConfig::parse(&text);
    }
}

impl State {
    pub fn advanced_edited(&mut self, index: usize) {
        let advanced = panel(self).advanced.as_mut().expect("the page holds the grid");
        let value = advanced.edits[index].text.clone();
        advanced.commit(index, value);
        write_file(self);
    }

    pub fn advanced_toggle(&mut self, index: usize) {
        let advanced = panel(self).advanced.as_mut().expect("the page holds the grid");
        let lower = advanced.values[index].to_lowercase();
        let was_true = matches!(lower.as_str(), "true" | "yes" | "1");
        advanced.commit(index, if was_true { "false" } else { "true" }.to_owned());
        write_file(self);
    }

    pub fn advanced_reset(&mut self, index: usize) {
        let advanced = panel(self).advanced.as_mut().expect("the page holds the grid");
        let default = ENTRIES[index].default_text();
        advanced.edits[index] = TextEdit::new(default.clone());
        advanced.values[index] = default;
        advanced.extant[index] = false;
        advanced.save();
        write_file(self);
    }
}

impl Preferences {
    pub fn open_advanced(&mut self) {
        if self.advanced.is_none() {
            self.advanced = Some(Advanced::read(user_file()));
        }
    }
}

pub fn view(p: &Preferences, c: &Colors) -> El {
    let Some(advanced) = p.advanced.as_ref() else { return el() };
    let filter = TextInput::new(&advanced.filter).width(None).label("Filter").placeholder(" Filter").text_style(ty::LABEL).height(28.0).on_edit(filter_of).build(&p.kit).key("preferences-advanced-filter");
    let shown = advanced.shown();
    let rows: Vec<El> = shown
        .iter()
        .map(|&index| {
            let entry = &ENTRIES[index];
            let extant = advanced.extant[index];
            let font = if extant { ty::LABEL_STRONG } else { ty::LABEL };
            let key = text(entry.key).font(font).color(c.ink).max_lines(1).truncate();
            let control = match entry.kind {
                Kind::Bool(_) => {
                    let on = matches!(advanced.values[index].as_str(), "true");
                    Checkbox::new(on).on_toggle(move |s: &mut State| s.advanced_toggle(index)).build(&p.kit).key(format!("preferences-advanced-value-{index}")).label(entry.key)
                }
                _ => TextInput::new(&advanced.edits[index])
                    .width(Some(200.0))
                    .label(entry.key)
                    .text_style(font)
                    .height(26.0)
                    .on_edit(move |s: &mut State| value_of(s, index))
                    .on_change(move |s: &mut State, _| s.advanced_edited(index))
                    .build(&p.kit)
                    .key(format!("preferences-advanced-value-{index}")),
            };
            let reset = extant.then(|| chip(format!("preferences-advanced-reset-{index}"), "Reset to default".to_owned(), false, c).on_press(move |s: &mut State| s.advanced_reset(index)));
            row().key(format!("preferences-advanced-{index}")).gap(12.0).items_center().px(space::ROW_PAD).min_h(30.0).child(el().w(300.0).child(key)).child(control).children(reset)
        })
        .collect();
    let empty = shown.is_empty().then(|| text("No key matches the filter.").font(ty::LABEL).color(c.ink_muted).px(space::ROW_PAD).py(8.0));
    col()
        .gap(4.0)
        .child(text("Keys that differ from their default are bold. Each change is saved to the file kicad_advanced at once.").font(ty::LABEL).color(c.ink_muted).wrap().px(space::ROW_PAD))
        .child(row().px(space::ROW_PAD).child(filter.grow(1.0).min_w(0.0)))
        .child(group_label(c, "Keys").mt(6.0))
        .child(col().key("preferences-advanced-rows").gap(1.0).max_h(400.0).scroll(ScrollSpec { stick_bottom: false }).children(rows).children(empty))
}
