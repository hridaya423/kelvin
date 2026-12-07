mod choose;
pub mod color;
mod edit;
#[cfg(test)]
mod gate;
#[cfg(test)]
mod item_dialog_tests;
mod scenes;
mod symbol;
mod value;

use std::borrow::Cow;

use kelvin_engine::libeval::units::{EdaDataType, EdaUnits, IuScale, PCB_IU_SCALE, SCH_IU_SCALE};
use kelvin_engine::properties::units::{get_text, string_from_value};
use rune::{Align, Color, Cursor, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Side, Tx, col, el, icon, row, spacer, text, text_input};

pub use edit::{Draft, Popup};
pub use scenes::{long_sheet_path, scene};

use super::chrome::{face, group_label, icon_button, surface};
use super::keymap::Action;
use super::model::{PropValue, Property, Selection, StandInNote, ItemAction, Units};
use super::props::Edit;
use super::{LayerId, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

pub const WIDTH: f32 = 296.0;
const NAME_WIDTH: f32 = 144.0;
const SWATCH: f32 = 12.0;
const SWITCH_W: f32 = 26.0;
const VISIBLE_ROWS: f32 = 20.0;
const MIN_ROWS: f32 = 3.0;
const FIELD: &str = "inspector-field";

pub fn row_key(name: &str) -> String {
    format!("prop-{name}")
}

pub fn cell_key(name: &str) -> String {
    format!("prop-cell-{name}")
}

fn units_of(units: Units) -> EdaUnits {
    match units {
        Units::Mm => EdaUnits::Mm,
        Units::Mil => EdaUnits::Mils,
        Units::Inch => EdaUnits::Inch,
    }
}

fn plain(t: &str, ink: Color) -> El {
    text(t.to_owned()).font(ty::LABEL).color(ink).truncate().help_when_truncated(t.to_owned())
}

fn quiet(t: &str, help: &str, c: &Colors) -> El {
    text(t.to_owned()).font(ty::LABEL).color(c.ink_muted).help(help.to_owned())
}

fn measure(scale: &IuScale, units: EdaUnits, iu: i64, data_type: EdaDataType, ink: Color, c: &Colors) -> El {
    let figure = string_from_value(scale, units, iu as f64, false, data_type);
    let unit = get_text(units, data_type);
    row().gap(4.0).items_center().child(text(figure).font(ty::FIGURE).color(ink)).child(text(unit.trim().to_owned()).font(ty::LABEL).color(c.ink_muted))
}

fn swatched(fill: Color, label: &str, ink: Color, c: &Colors) -> El {
    row().gap(8.0)
        .items_center()
        .w_full()
        .min_w(0.0)
        .child(el().w(SWATCH).h(SWATCH).radius(radius::KEYCAP).fill(fill).border(0.5, c.edge))
        .child(plain(label, ink).shrink())
}

pub(super) fn switch(on: Option<bool>, c: &Colors) -> El {
    let lit = on == Some(true);
    let x = match on {
        Some(true) => 12.0,
        Some(false) => 2.0,
        None => 7.0,
    };
    el().size(SWITCH_W, 16.0)
        .radius(radius::ROW)
        .fill(if lit { c.accent } else { c.well })
        .border(0.5, c.edge)
        .motion(motion::FAST)
        .child(el().size(12.0, 12.0).radius(radius::TIP).fill(if lit { c.accent_ink } else { c.ink_muted }).absolute(x, 2.0).motion(motion::FAST))
}

fn value(s: &State, p: &Property, ink: Color, c: &Colors) -> El {
    match &p.value {
        PropValue::Text(t) if p.name == super::props::HIERARCHICAL_PATH => plain(t, ink).truncate_head(),
        PropValue::Text(t) if t.is_empty() => quiet("\u{2014}", "This field is empty.", c),
        PropValue::Text(t) => plain(t, ink),
        PropValue::Distance { iu, schematic, area: false } => {
            let (figure, unit) = super::model::length(if *schematic { iu * 100 } else { *iu }, s.doc.cursor.units);
            row().gap(4.0).items_center().child(text(figure).font(ty::FIGURE).color(ink)).child(text(unit).font(ty::LABEL).color(c.ink_muted))
        }
        PropValue::Distance { iu, schematic, area: true } => {
            let scale = if *schematic { &SCH_IU_SCALE } else { &PCB_IU_SCALE };
            measure(scale, units_of(s.doc.cursor.units), *iu, EdaDataType::Area, ink, c)
        }
        PropValue::Time { iu } => measure(&PCB_IU_SCALE, EdaUnits::Ps, *iu, EdaDataType::Time, ink, c),
        PropValue::Flag(on) if p.edit == Edit::Toggle => switch(Some(*on), c),
        PropValue::Flag(on) => plain(if *on { "Yes" } else { "No" }, ink),
        PropValue::Color { css, hex } => swatched(rune::color::hex(hex).unwrap_or(Color::TRANSPARENT), css, ink, c),
        PropValue::Layer { id, name } => swatched(s.layer_color(LayerId(*id as u8)), name, ink, c),
        PropValue::Mixed if p.edit == Edit::Toggle => switch(None, c),
        PropValue::Mixed => quiet("Mixed", "The selected items have different values.", c),
        PropValue::Unavailable => quiet("Unavailable", "Kelvin cannot read this property yet.", c),
    }
}

fn field_keys(s: &mut State, name: &str, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Enter => {
            if s.commit_edit(tx) {
                tx.focus(cell_key(name), true);
            }
        }
        Key::Escape => s.cancel_edit(tx),
        Key::Tab => return s.travel(name, !ev.mods.shift, tx),
        Key::Up | Key::Down => {
            let Some(next) = super::number_step::step_field(&s.ui.inspect.field.text, None, ev.key == Key::Up, ev.mods.shift) else { return false };
            s.ui.inspect.field.text = next;
            let end = s.ui.inspect.field.text.len();
            s.ui.inspect.field.set_selection(0, end);
            s.ui.inspect.error = None;
        }
        _ => return false,
    }
    true
}

fn cell_keys(s: &mut State, name: &str, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Enter => s.begin_edit(name, tx),
        Key::Text(t) if t == " " => s.begin_edit(name, tx),
        Key::Tab => return s.travel(name, !ev.mods.shift, tx),
        _ => return false,
    }
    true
}

fn field(s: &State, name: &str, c: &Colors) -> El {
    let refused = s.ui.inspect.error.is_some();
    let keys_for = name.to_owned();
    text_input(&s.ui.inspect.field, ty::FIGURE).color(c.ink)
        .key(FIELD)
        .label(name.to_owned())
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .px(space::ROW_PAD)
        .py(3.0)
        .radius(radius::TIP)
        .fill(c.well)
        .border(1.0, if refused { c.error } else { c.accent })
        .caret(c.accent, c.accent_wash)
        .on_edit(|s: &mut State| &mut s.ui.inspect.field)
        .on_input_change(|s: &mut State, _| s.ui.inspect.error = None)
        .on_input_key(move |s: &mut State, ev, tx| field_keys(s, &keys_for, ev, tx))
}

fn prop_row(s: &State, p: &Property, c: &Colors) -> El {
    let d = &s.ui.inspect;
    let editing = d.row.as_deref() == Some(p.name.as_str()) && s.draft_live();
    let label = s.tr(&p.name).to_owned();
    let toggle = p.edit == Edit::Toggle;
    let name = text(label.clone()).font(ty::LABEL).color(c.ink_muted).w(if toggle { WIDTH - 2.0 * space::ROW_PAD - 16.0 - SWITCH_W } else { NAME_WIDTH }).shrink().max_lines(1).truncate().help_when_truncated(label);
    let base = row().key(cell_key(&p.name)).min_h(space::ROW_H).px(space::ROW_PAD).py(crate::theme::step::HALF).gap(8.0).items_center().radius(radius::ROW).child(name);
    let line = match &p.edit {
        Edit::ReadOnly(reason) => {
            let shown = el().grow(1.0).min_w(0.0).child(value(s, p, c.ink_muted, c));
            let line = base.child(shown);
            match reason {
                Some(reason) => line.help(reason.clone()),
                None => line,
            }
        }
        edit => {
            let open = editing && d.popup.is_none() && *edit == Edit::Field;
            let cell = if open {
                field(s, &p.name, c)
            } else if toggle {
                row().grow(1.0).min_w(0.0).justify_end().child(value(s, p, c.ink, c))
            } else {
                el().grow(1.0).min_w(0.0).child(value(s, p, c.ink, c))
            };
            let chevron = matches!(edit, Edit::Choice { .. }).then(|| icon(&rune_kit::glyphs::CHEVRON_DOWN, 12.0).color(c.ink_muted));
            let (press, keys) = (p.name.clone(), p.name.clone());
            base.child(cell)
                .children(chevron)
                .fill(if editing && d.popup.is_some() { c.active } else { Color::TRANSPARENT })
                .hover(c.hover).press(c.pressed)
                .cursor(Cursor::Pointer)
                .focusable(!open)
                .role("button")
                .label(p.name.clone())
                .motion(motion::FAST)
                .on_press_tx(move |s: &mut State, tx| s.begin_edit(&press, tx))
                .on_key(move |s: &mut State, ev, tx| cell_keys(s, &keys, ev, tx))
        }
    };
    let error = editing.then(|| d.error.clone()).flatten();
    let message = error.map(|m| row().w_full().px(space::ROW_PAD).pb(crate::theme::step::S1H).child(text(m).font(ty::LABEL).color(c.error).wrap().grow(1.0).min_w(0.0)));
    col().w_full().child(line).children(message)
}

fn action_button(s: &State, action: ItemAction, reference: &str) -> El {
    super::chrome::button(&s.theme.kit, format!("inspector-{action:?}"), action.label(), super::chrome::Weight::Secondary)
        .grow(1.0)
        .h(28.0)
        .help(action.help(reference))
        .on_press(move |s: &mut State| s.item_action(action))
}

enum Entry<'a> {
    Group(&'a str),
    Prop(&'a Property),
}

fn said(p: &Property) -> bool {
    !(matches!(p.edit, super::props::Edit::ReadOnly(_)) && matches!(&p.value, PropValue::Text(text) if text.is_empty()))
}

fn entries(sel: &Selection) -> impl Iterator<Item = Entry<'_>> {
    let leads = |g: &&super::model::PropertyGroup| sel.kind == "Symbol" && g.title == "Fields";
    let first = sel.groups.iter().filter(leads);
    let rest = sel.groups.iter().filter(move |g| !leads(g));
    first.chain(rest).filter(|g| g.props.iter().any(said)).flat_map(|g| std::iter::once(Entry::Group(&g.title)).chain(g.props.iter().filter(|p| said(p)).map(Entry::Prop)))
}

fn entry_key(s: &State, i: usize) -> Cow<'_, str> {
    match s.doc.selection.as_ref().and_then(|sel| entries(sel).nth(i)) {
        Some(Entry::Group(title)) => Cow::Owned(format!("group-{title}")),
        Some(Entry::Prop(p)) => Cow::Owned(row_key(&p.name)),
        None => Cow::Borrowed("missing"),
    }
}

fn entry_row(s: &State, i: usize) -> El {
    let c = &s.theme.c;
    match s.doc.selection.as_ref().and_then(|sel| entries(sel).nth(i)) {
        Some(Entry::Group(title)) => group_label(c, s.tr(title)),
        Some(Entry::Prop(p)) => prop_row(s, p, c),
        None => el(),
    }
}

fn title(s: &State, sel: &Selection, c: &Colors) -> El {
    row().h(space::CONTROL + 8.0)
        .pl(12.0)
        .pr(4.0)
        .gap(8.0)
        .items_center()
        .child(
            col().min_w(0.0)
                .shrink()
                .child(row().gap(8.0).items_center().child(text(sel.reference.clone()).font(ty::BODY_STRONG).color(c.ink).truncate()).child(text(sel.kind.clone()).font(ty::LABEL).color(c.ink_muted)))
                .children((!sel.value.is_empty()).then(|| text(sel.value.clone()).font(ty::LABEL).color(c.ink_muted).truncate())),
        )
        .child(spacer())
        .child(
            icon_button(c, "inspector-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .label("Hide Inspector")
                .help("Hide Inspector")
                .help_keys(s.keymap.caps(Action::ToggleInspector))
                .on_press(|s: &mut State| s.run(Action::ToggleInspector)),
        )
}

const TITLE_H: f32 = space::CONTROL + 8.0;
const ACTIONS_H: f32 = 44.0;
const ACTIONS_PER_ROW: usize = 2;

const ACTION_BUTTONS: usize = 2;

fn actions_height(sel: &Selection) -> f32 {
    match sel.actions.len() {
        0 => 0.0,
        count if count <= ACTION_BUTTONS => ACTIONS_H,
        count => 9.0 + space::ROW_H * count.div_ceil(ACTIONS_PER_ROW) as f32,
    }
}

fn action_link(s: &State, action: ItemAction, reference: &str) -> El {
    let c = &s.theme.c;
    row().key(format!("inspector-{action:?}"))
        .w((WIDTH - 8.0) / ACTIONS_PER_ROW as f32)
        .h(space::ROW_H)
        .px(8.0)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .role("button")
        .label(action.label())
        .help(action.help(reference))
        .on_press(move |s: &mut State| s.item_action(action))
        .child(text(super::chrome::ellipsis(action.label())).font(ty::LABEL).color(c.ink).truncate())
}

pub const FIRST_ROWS: usize = 4;
const ROWS_PER_FRAME: usize = 4;

impl State {
    pub fn stage_inspector(&mut self) {
        self.ui.inspector_rows = FIRST_ROWS;
    }

    pub fn reveal_inspector_rows(&mut self) -> bool {
        if self.ui.inspector_rows == usize::MAX {
            return false;
        }
        self.ui.inspector_rows += ROWS_PER_FRAME;
        if self.ui.inspector_rows >= VISIBLE_ROWS as usize {
            self.ui.inspector_rows = usize::MAX;
        }
        true
    }
}

fn stand_in_height(sel: &Selection) -> f32 {
    sel.stand_in.as_ref().map_or(0.0, |note| space::ROW_H * if note.height_estimated { 3.0 } else { 2.0 } + 4.0)
}

fn stand_in_row(s: &State, note: &StandInNote, c: &Colors) -> El {
    let missing = match &note.tried {
        Some(path) => format!("The 3D model was not found: {path}."),
        None => "The footprint names no 3D model.".to_owned(),
    };
    let height = if note.height_estimated { "Its height is an estimate: nothing in the footprint gives it." } else { "Its height follows the package standard or the footprint name." };
    let press = match (note.in_view, s.viewer3d.shown_parts().fill_missing) {
        (true, _) => "Press to highlight every synthesized part in the 3D view.",
        (false, true) => "Synthesized parts are hidden. Press to show them in the 3D view.",
        (false, false) => "The Classic look leaves it out. The Studio look and Studio exports include it. Press to show it in the Classic look.",
    };
    let help = format!("{missing} Kelvin builds this {} from the pads, the outlines, the footprint name and the value. {height} {press}", note.package);
    let in_view = note.in_view;
    let marked = in_view && s.viewer3d.mark_synthesized;
    let name = row()
        .h(space::ROW_H)
        .gap(8.0)
        .items_center()
        .child(el().size(8.0, 8.0).radius(radius::FULL).fill(c.warning))
        .child(text(format!("{}: {}", if note.in_view { "Synthesized 3D" } else { "No 3D model" }, note.package)).font(ty::LABEL).color(c.ink).truncate().shrink().min_w(0.0));
    let estimated = note.height_estimated.then(|| row().h(space::ROW_H).pl(16.0).items_center().child(text("Estimated height").font(ty::LABEL).color(c.ink)));
    let highlight = row()
        .h(space::ROW_H)
        .pl(16.0)
        .gap(8.0)
        .items_center()
        .child(text(if note.in_view { "Highlight in the 3D view" } else { "Show in the 3D view" }).font(ty::LABEL).color(c.ink_muted))
        .child(spacer())
        .child(switch(Some(marked), c));
    col()
        .key("inspector-stand-in")
        .mx(4.0)
        .mb(4.0)
        .px(space::ROW_PAD)
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .press(c.pressed)
        .focusable(true)
        .role("button")
        .label("Synthesized 3D part")
        .help(help)
        .on_press(move |s: &mut State| match in_view {
            true => s.toggle_synthesized_marks(),
            false => s.show_synthesized_parts(),
        })
        .child(name)
        .children(estimated)
        .child(highlight)
}

pub fn rows_within(sel: &Selection, height: f32) -> usize {
    let chrome = TITLE_H + 4.0 + stand_in_height(sel) + actions_height(sel);
    let fits = ((height - chrome) / space::ROW_H).floor().max(1.0) as usize;
    fits.min(VISIBLE_ROWS as usize)
}

pub fn natural_height(sel: &Selection) -> f32 {
    TITLE_H + 4.0 + stand_in_height(sel) + space::ROW_H * entries(sel).count().min(VISIBLE_ROWS as usize) as f32 + actions_height(sel)
}

pub fn view(s: &State, sel: &Selection, rows: usize) -> El {
    let c = &s.theme.c;
    let count = entries(sel).count();
    let most = space::ROW_H * rows as f32 + 4.0;
    let least = (space::ROW_H * (count as f32).min(MIN_ROWS) + 4.0).min(most);
    let list = (count > 0).then(|| {
        let rows_el = col().key("inspector-rows").growth(GrowthSpec::default()).virtual_rows(count, space::ROW_H, entry_key, entry_row);
        let list = col().key("inspector-list").px(4.0).pb(4.0).child(rows_el);
        list.shrink().min_h(least).max_h(most).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0)
    });
    let actions = (!sel.actions.is_empty()).then(|| {
        if sel.actions.len() <= ACTION_BUTTONS {
            col().px(8.0).py(8.0).child(row().gap(crate::theme::step::S1H).children(sel.actions.iter().map(|&a| action_button(s, a, &sel.reference))))
        } else {
            let lines = sel.actions.chunks(ACTIONS_PER_ROW).map(|line| row().children(line.iter().map(|&a| action_link(s, a, &sel.reference))));
            col().px(4.0).pt(4.0).pb(4.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).children(lines)
        }
    });
    surface(c)
        .key("inspector")
        .w(WIDTH)
        .shrink()
        .instant_changes()
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "inspector-face").shrink().child(title(s, sel, c)).children(sel.stand_in.as_ref().map(|note| stand_in_row(s, note, c))).children(list).children(actions))
}

pub fn overlay(s: &State) -> Option<El> {
    let d = &s.ui.inspect;
    let name = d.row.as_deref()?;
    if !s.ui.panels || !s.ui.inspector_open || !s.draft_live() {
        return None;
    }
    let c = &s.theme.c;
    match d.popup.as_ref()? {
        edit::Popup::Choice { .. } => choose::view(s, &cell_key(name), c),
        edit::Popup::Color(picker) => Some(
            color::view(picker, &s.theme)
                .anchored_fit(cell_key(name), Side::Bottom, Align::End, 4.0)
                .modal_tx(true, |s: &mut State, tx| s.cancel_edit(tx)),
        ),
    }
}
