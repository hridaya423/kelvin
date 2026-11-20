// Port of KiCad 10.0.8 common/dialogs/dialog_configure_preferences.cpp: the page list and the page of Preferences in Kelvin's look.

use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, TextInput};

use super::pages::{PAGES, Row};
use super::{Preferences, TITLE, edit_of};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 980.0;
const HEIGHT: f32 = 680.0;
const HEADER_H: f32 = 48.0;
const FOOTER_H: f32 = 56.0;
const TREE_W: f32 = 220.0;
const LABEL_W: f32 = 340.0;
const FIELD_W: f32 = 120.0;
const TEXT_W: f32 = 340.0;
const OPTION_H: f32 = 26.0;
const ROW_H: f32 = 30.0;

fn tree(p: &Preferences, c: &Colors) -> El {
    let mut tree = col().w(TREE_W).px(8.0).py(4.0).gap(2.0).border_sides([0.0, 0.5, 0.0, 0.0], c.rule);
    let mut group = "";
    for (index, page) in PAGES.iter().enumerate() {
        if page.group != group {
            group = page.group;
            tree = tree.child(group_label(c, group));
        }
        let on = index == p.page;
        tree = tree.child(
            row().key(format!("preferences-page-{index}"))
                .h(ROW_H)
                .px(12.0)
                .items_center()
                .radius(radius::ROW)
                .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
                .hover(c.hover)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .role("tab")
                .checked(on)
                .label(page.title)
                .motion(motion::FAST)
                .child(text(page.title).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(if on { c.ink } else { c.ink_muted }))
                .on_press(move |s: &mut State| s.preferences_page(index)),
        );
    }
    tree
}

fn labelled(c: &Colors, label: &'static str, control: El) -> El {
    row().gap(12.0).items_start().px(space::ROW_PAD).min_h(OPTION_H).child(row().min_h(OPTION_H).items_center().w(LABEL_W).shrink().child(text(label).font(ty::LABEL).color(c.ink).wrap())).child(control)
}

fn option(c: &Colors, index: usize, value: i64, label: &'static str, on: bool) -> El {
    row().key(format!("preferences-{index}-{value}"))
        .h(OPTION_H)
        .px(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .hover(c.hover)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("radio")
        .checked(on)
        .label(label)
        .motion(motion::FAST)
        .child(text(label).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(if on { c.ink } else { c.ink_muted }))
        .on_press(move |s: &mut State| s.preferences_pick(index, value))
}

fn field(p: &Preferences, index: usize, unit: &'static str, width: f32, c: &Colors) -> El {
    let input = TextInput::new(&p.edits[index])
        .width(Some(width))
        .label("Value")
        .text_style(ty::LABEL)
        .height(28.0)
        .on_edit(move |s: &mut State| edit_of(s, index))
        .on_change(move |s: &mut State, _| s.preferences_edited(index))
        .build(&p.kit)
        .key(format!("preferences-field-{index}"));
    let invalid = p.invalid.contains(&(p.page, index));
    row().gap(8.0).items_center().child(input).children((!unit.is_empty()).then(|| text(unit).font(ty::LABEL).color(c.ink_muted))).children(invalid.then(|| text("Enter a number.").font(ty::LABEL).color(c.error)))
}

fn body_row(p: &Preferences, index: usize, item: &Row, c: &Colors) -> El {
    let file = p.page_file();
    match item {
        Row::Group(title) => group_label(c, title).mt(10.0),
        Row::Check(label, _) | Row::Inverted(label, _) | Row::Flag(label, _, _) => {
            let on = p.flag(item, file);
            let check = Checkbox::new(on).on_toggle(move |s: &mut State| s.preferences_toggle(index)).build(&p.kit).key(format!("preferences-check-{index}")).label(*label);
            row().gap(8.0).items_center().px(space::ROW_PAD).min_h(ROW_H).child(check).child(text(*label).font(ty::LABEL).color(c.ink).wrap().grow(1.0).min_w(0.0))
        }
        Row::Pick(label, path, options) => {
            let now = p.number_of(file, path);
            labelled(c, label, col().gap(2.0).children(options.iter().map(|(value, name)| option(c, index, *value, name, *value == now)))).pb(8.0)
        }
        Row::Number { label, unit, .. } => labelled(c, label, field(p, index, unit, FIELD_W, c)),
        Row::Text(label, _) => labelled(c, label, field(p, index, "", TEXT_W, c)),
    }
}

fn body(p: &Preferences, c: &Colors, room: f32) -> El {
    let rows = PAGES[p.page].rows.iter().enumerate().map(|(index, item)| body_row(p, index, item, c));
    col().grow(1.0).min_w(0.0).h(room).child(col().key("preferences-rows").grow(1.0).min_h(0.0).py(8.0).gap(4.0).scroll(ScrollSpec { stick_bottom: false }).children(rows))
}

fn footer(p: &Preferences, c: &Colors) -> El {
    let note = if p.invalid.is_empty() { String::new() } else { "A field holds text that is not a number.".to_owned() };
    row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(note).font(ty::LABEL).color(c.error).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.close_preferences()).build(&p.kit).key("preferences-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).disabled(!p.invalid.is_empty()).on_press(|s: &mut State| s.preferences_ok()).build(&p.kit).key("preferences-ok"))
}

pub fn view(s: &State, p: &Preferences, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let room = h - FOOTER_H - HEADER_H;
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let sheet = col()
        .key("preferences")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(title)
        .child(row().h(room).child(tree(p, c).h(room)).child(body(p, c, room)))
        .child(footer(p, c));
    el().key("preferences-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_preferences();
        })
        .center()
        .child(sheet)
}
