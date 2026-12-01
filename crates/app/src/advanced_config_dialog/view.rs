// Port of KiCad 10.0.8 kicad/dialogs/dialog_edit_cfg.cpp: the filter and the grid Key and Value in Kelvin's look.

use kelvin_engine::project::advanced_entries::{ENTRIES, Kind};
use rune::{El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, TextInput};

use super::{EditAdvancedConfig, TITLE, edit_of, filter_of};
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 760.0;
const HEIGHT: f32 = 560.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const FILTER_H: f32 = 44.0;
const HEAD_H: f32 = 30.0;
const ROW_H: f32 = 36.0;
const KEY_W: f32 = 320.0;
const VALUE_W: f32 = 200.0;
const RESET_W: f32 = 80.0;

fn value_cell(p: &EditAdvancedConfig, index: usize) -> El {
    if ENTRIES[index].kind == Kind::Bool {
        let shown = p.value_of(index).to_owned();
        return Button::new(shown).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(move |s: &mut State| s.advanced_config_toggle(index)).build(&p.kit).key(format!("advanced-toggle-{index}"));
    }
    TextInput::new(&p.edits[index])
        .width(None)
        .label(ENTRIES[index].key)
        .text_style(ty::MONO)
        .height(28.0)
        .on_edit(move |s: &mut State| edit_of(s, index))
        .build(&p.kit)
        .key(format!("advanced-value-{index}"))
}

fn line(p: &EditAdvancedConfig, c: &Colors, index: usize) -> El {
    let extant = p.extant(index);
    let key = text(ENTRIES[index].key).font(if extant { ty::MONO_STRONG } else { ty::MONO }).color(if extant { c.ink } else { c.ink_muted }).truncate().min_w(0.0);
    let reset = extant.then(|| Button::new("Reset").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(move |s: &mut State| s.advanced_config_reset(index)).build(&p.kit).key(format!("advanced-reset-{index}")).help("Reset to default"));
    row().key(format!("advanced-row-{index}"))
        .h(ROW_H)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .child(row().w(KEY_W).shrink().items_center().child(key))
        .child(row().w(VALUE_W).shrink().child(value_cell(p, index).grow(1.0).min_w(0.0)))
        .child(row().w(RESET_W).shrink().children(reset))
}

fn head_cell(c: &Colors, title: &'static str, width: f32) -> El {
    row().w(width).shrink().items_center().child(text(title).font(ty::MICRO).color(c.ink_muted))
}

pub fn view(s: &State, p: &EditAdvancedConfig, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let filter = row().h(FILTER_H).px(16.0).items_center().child(TextInput::new(&p.filter).width(None).label("Filter").placeholder("Filter").text_style(ty::LABEL).height(28.0).on_edit(filter_of).build(&p.kit).key("advanced-filter").grow(1.0).min_w(0.0));
    let head = row().h(HEAD_H).px(12.0).gap(8.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(head_cell(c, "Key", KEY_W)).child(head_cell(c, "Value", VALUE_W)).child(el().w(RESET_W).shrink());
    let shown = p.shown();
    let rows: Vec<El> = if shown.is_empty() { vec![text("No key matches the filter.").font(ty::LABEL).color(c.ink_muted).px(16.0).py(12.0)] } else { shown.into_iter().map(|index| line(p, c, index)).collect() };
    let footer = row().h(FOOTER_H).px(16.0).gap(12.0).items_center().border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(spacer()).child(Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.advanced_config_ok()).build(&p.kit).key("advanced-ok").default_button());
    let sheet = col()
        .key("edit-advanced-config")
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
        .child(filter)
        .child(head)
        .child(col().key("advanced-rows").grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).children(rows))
        .child(footer);
    el().key("edit-advanced-config-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.advanced_config_ok();
        })
        .center()
        .child(sheet)
}
