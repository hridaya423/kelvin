// Port of KiCad 10.0.8 common/widgets/lib_tree.cpp (LIB_TREE::onHeaderContextMenu) and common/lib_tree_model_adapter.cpp (the shown columns, SetShownColumns), over the rows of the chooser.

use kelvin_engine::settings::eeschema_settings::new_eeschema_settings;
use kelvin_engine::settings::pcbnew_settings::new_pcbnew_settings;
use kelvin_engine::project::user_settings_dir;
use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox};

use super::chooser::Chooser;
use super::keymap::Action;
use super::palette::menu::{Menu, Pick, Row};
use super::palette::Target;
use super::State;
use crate::dialogs::session_only;
use crate::theme::{kit, space, text as ty};

pub const AVAILABLE: [&str; 2] = ["Item", "Description"];

pub struct ColumnsForm {
    pub rows: Vec<(String, bool)>,
    pub cursor: usize,
}

fn configured(s: &State, chooser: &Chooser) -> Vec<String> {
    if chooser.footprints { s.ui.pcbnew.base.params.lib_tree_columns.clone() } else { s.ui.eeschema.base.params.lib_tree_columns.clone() }
}

pub fn normalized(list: &[String]) -> Vec<String> {
    let mut shown: Vec<String> = Vec::new();
    for name in list {
        if AVAILABLE.contains(&name.as_str()) && !shown.contains(name) {
            shown.push(name.clone());
        }
    }
    if shown.is_empty() {
        shown = AVAILABLE.iter().map(|name| (*name).to_owned()).collect();
    }
    if shown[0] != "Item" {
        shown.retain(|name| name != "Item");
        shown.insert(0, "Item".to_owned());
    }
    shown
}

pub fn shown(s: &State, chooser: &Chooser) -> Vec<String> {
    normalized(&configured(s, chooser))
}

pub fn configurable(chooser: &Chooser) -> bool {
    chooser.blocks.is_none() && chooser.unfold.is_none()
}

pub fn open(s: &mut State) {
    let Some(chooser) = s.chooser.as_ref().filter(|chooser| configurable(chooser)) else { return };
    let mut rows: Vec<(String, bool)> = shown(s, chooser).into_iter().map(|name| (name, true)).collect();
    let hidden: Vec<(String, bool)> = AVAILABLE.iter().filter(|name| !rows.iter().any(|(shown, _)| shown == **name)).map(|name| ((*name).to_owned(), false)).collect();
    rows.extend(hidden);
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.columns = Some(ColumnsForm { rows, cursor: 0 });
    }
}

pub fn menu(s: &mut State, at: [f32; 2]) {
    let Some(chooser) = s.chooser.as_ref().filter(|chooser| configurable(chooser)) else { return };
    let _ = chooser;
    s.palette.menu = Some(Menu {
        at,
        rows: vec![Row::Item { label: "Select Columns...".to_owned(), keys: Vec::new(), pick: Pick::Run(Target::Command(Action::SelectLibTreeColumns)), disabled: None, checked: None }],
        open: None,
        open_sub: None,
        clear: None,
        anchor: None,
    });
}

fn form(s: &mut State) -> Option<&mut ColumnsForm> {
    s.chooser.as_mut()?.columns.as_mut()
}

pub fn toggle(s: &mut State, index: usize) {
    if let Some(form) = form(s)
        && let Some(entry) = form.rows.get_mut(index)
    {
        form.cursor = index;
        entry.1 = !entry.1;
    }
}

pub fn select(s: &mut State, index: usize) {
    if let Some(form) = form(s) {
        form.cursor = index.min(form.rows.len().saturating_sub(1));
    }
}

pub fn move_by(s: &mut State, down: bool) {
    let Some(form) = form(s) else { return };
    let from = form.cursor;
    let to = if down { from + 1 } else { from.wrapping_sub(1) };
    if to < form.rows.len() {
        form.rows.swap(from, to);
        form.cursor = to;
    }
}

pub fn cancel(s: &mut State) {
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.columns = None;
    }
}

pub fn ok(s: &mut State) {
    let Some(chooser) = s.chooser.as_mut() else { return };
    let footprints = chooser.footprints;
    let Some(form) = chooser.columns.take() else { return };
    let wanted = normalized(&form.rows.iter().filter(|(_, on)| *on).map(|(name, _)| name.clone()).collect::<Vec<_>>());
    if footprints {
        s.ui.pcbnew.base.params.lib_tree_columns.clone_from(&wanted);
    } else {
        s.ui.eeschema.base.params.lib_tree_columns.clone_from(&wanted);
    }
    persist(footprints, wanted);
}

fn persist(footprints: bool, wanted: Vec<String>) {
    if session_only() {
        return;
    }
    let Some(dir) = user_settings_dir() else { return };
    if footprints {
        let mut settings = new_pcbnew_settings();
        let _ = settings.load_from_file(Some(&dir));
        settings.values.base.params.lib_tree_columns = wanted;
        settings.save_to_file(Some(&dir), false);
    } else {
        let mut settings = new_eeschema_settings();
        let _ = settings.load_from_file(Some(&dir));
        settings.values.base.params.lib_tree_columns = wanted;
        settings.save_to_file(Some(&dir), false);
    }
}

pub fn view(s: &State, form: &ColumnsForm) -> El {
    let c = &s.theme.c;
    let k = kit(c);
    let rows = form.rows.iter().enumerate().map(|(i, (name, on))| {
        let lit = i == form.cursor;
        let check = Checkbox::new(*on).on_toggle(move |s: &mut State| toggle(s, i)).build(&k).key(format!("chooser-column-check-{i}")).label(name.clone());
        row()
            .key(format!("chooser-column-{i}"))
            .h(space::ROW_H)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(crate::theme::radius::ROW)
            .fill(if lit { c.accent_wash } else { rune::Color::TRANSPARENT })
            .on_press(move |s: &mut State| select(s, i))
            .child(check)
            .child(text(name.clone()).font(ty::LABEL).color(c.ink))
    });
    col()
        .key("chooser-columns")
        .gap(8.0)
        .child(text("Select Columns").font(ty::LABEL_STRONG).color(c.ink))
        .child(text("Check the columns to show. The Item column always comes first.").font(ty::LABEL).color(c.ink_muted).wrap())
        .child(col().gap(2.0).children(rows))
        .child(
            row()
                .gap(6.0)
                .child(Button::new("Move Up").variant(ButtonVariant::Neutral).on_press(|s: &mut State| move_by(s, false)).build(&k).key("chooser-columns-up"))
                .child(Button::new("Move Down").variant(ButtonVariant::Neutral).on_press(|s: &mut State| move_by(s, true)).build(&k).key("chooser-columns-down")),
        )
        .child(
            row()
                .gap(6.0)
                .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| cancel(s)).build(&k).key("chooser-columns-cancel"))
                .child(Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| ok(s)).build(&k).key("chooser-columns-ok")),
        )
}
