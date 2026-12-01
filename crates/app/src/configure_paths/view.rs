// Port of KiCad 10.0.8 common/dialogs/dialog_configure_paths_base.cpp: the Environment Variables grid with its buttons in Kelvin's look.

use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, TextInput};

use super::{ConfigurePaths, TITLE, edit_of};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 920.0;
const HEIGHT: f32 = 460.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const TOOLBAR_H: f32 = 44.0;
const HEAD_H: f32 = 30.0;
const ROW_H: f32 = 36.0;
const SELECT_W: f32 = 36.0;
const NAME_W: f32 = 280.0;
const EXTERNAL_W: f32 = 140.0;

fn head_cell(c: &Colors, title: &'static str, width: Option<f32>) -> El {
    let cell = row().items_center().px(8.0).child(text(title).font(ty::MICRO).color(c.ink_muted));
    match width {
        Some(width) => cell.w(width).shrink(),
        None => cell.grow(1.0).min_w(0.0),
    }
}

fn input(p: &ConfigurePaths, index: usize, value: bool) -> El {
    let variable = &p.rows[index];
    let edit = if value { &variable.value } else { &variable.name };
    TextInput::new(edit)
        .width(None)
        .label(if value { "Path" } else { "Name" })
        .text_style(ty::LABEL)
        .height(28.0)
        .on_edit(move |s: &mut State| edit_of(s, index, value))
        .on_change(move |s: &mut State, _| s.configure_paths_select(index))
        .build(&p.kit)
        .key(format!("paths-{}-{index}", if value { "value" } else { "name" }))
}

fn line(s: &State, p: &ConfigurePaths, c: &Colors, index: usize) -> El {
    let variable = &p.rows[index];
    let on = p.selected == Some(index);
    let marker = row().key(format!("paths-select-{index}")).w(SELECT_W).shrink().h(ROW_H).items_center().justify_center().cursor(Cursor::Pointer).focusable(true).role("row").checked(on).label("Select row").on_press(move |s: &mut State| s.configure_paths_select(index)).child(text((index + 1).to_string()).font(ty::MONO).color(if on { c.ink } else { c.ink_muted }));
    let name = if variable.immutable {
        row().w(NAME_W).shrink().px(12.0).items_center().child(text(variable.name.text.clone()).font(ty::MONO).color(c.ink_muted).truncate().min_w(0.0))
    } else {
        row().w(NAME_W).shrink().px(4.0).child(input(p, index, false).grow(1.0).min_w(0.0))
    };
    let external = row().w(EXTERNAL_W).shrink().px(8.0).items_center().children(variable.external.then(|| text("Defined externally").font(ty::MICRO).color(c.ink_muted)));
    row().key(format!("paths-row-{index}")).h(ROW_H).px(12.0).items_center().fill(crate::shell::chrome::stripe(s, index, if on { c.accent_wash } else { Color::TRANSPARENT })).child(marker).child(name).child(row().grow(1.0).min_w(0.0).px(4.0).child(input(p, index, true).grow(1.0).min_w(0.0))).child(external)
}

fn toolbar(p: &ConfigurePaths, c: &Colors) -> El {
    let removable = p.selected.is_some_and(|row| p.rows.get(row).is_some_and(|variable| !variable.immutable));
    row().h(TOOLBAR_H)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .child(Button::new("Add").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.configure_paths_add()).build(&p.kit).key("paths-add"))
        .child(Button::new("Remove").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(!removable).on_press(|s: &mut State| s.configure_paths_remove()).build(&p.kit).key("paths-remove"))
        .child(spacer())
        .child(text("Variables that the system defines take precedence over this table.").font(ty::LABEL).color(c.ink_muted))
}

fn footer(p: &ConfigurePaths, c: &Colors) -> El {
    let message = p.status.clone().unwrap_or_default();
    row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(message).font(ty::LABEL).color(c.error).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_configure_paths()).build(&p.kit).key("paths-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.configure_paths_ok()).build(&p.kit).key("paths-ok").default_button())
}

pub fn view(s: &State, p: &ConfigurePaths, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let head = row().h(HEAD_H).px(12.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(el().w(SELECT_W).shrink()).child(head_cell(c, "Name", Some(NAME_W))).child(head_cell(c, "Path", None)).child(el().w(EXTERNAL_W).shrink());
    let rows = (0..p.rows.len()).map(|index| line(s, p, c, index));
    let sheet = col()
        .key("configure-paths")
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
        .child(group_label(c, "Environment Variables"))
        .child(toolbar(p, c))
        .child(head)
        .child(col().key("paths-rows").grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).children(rows))
        .child(footer(p, c));
    el().key("configure-paths-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_configure_paths();
        })
        .center()
        .child(sheet)
}
