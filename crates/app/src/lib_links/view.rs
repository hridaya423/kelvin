// Port of KiCad 10.0.8 eeschema/dialogs/dialog_edit_symbols_libid_base.cpp: the grid of Symbols, Current Library Reference and New Library Reference with its buttons in Kelvin's look.

use rune::{El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, TextInput};

use super::{LibLinks, TITLE, edit_of};
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 960.0;
const HEIGHT: f32 = 560.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const TOOLBAR_H: f32 = 48.0;
const HEAD_H: f32 = 30.0;
const REFS_W: f32 = 240.0;
const CURRENT_W: f32 = 280.0;

fn head_cell(c: &Colors, title: &'static str, width: Option<f32>) -> El {
    let cell = match width {
        Some(width) => row().w(width),
        None => row().grow(1.0).min_w(0.0),
    };
    cell.px(8.0).items_center().child(text(title).font(ty::MICRO).color(c.ink_muted))
}

fn line(links: &LibLinks, c: &Colors, index: usize) -> El {
    let entry = &links.rows[index];
    let refs = col().w(REFS_W).px(8.0).py(8.0).child(text(entry.references.clone()).font(ty::LABEL).color(c.ink).wrap());
    let current_ink = if entry.orphan { c.error } else { c.ink };
    let current = col()
        .w(CURRENT_W)
        .px(8.0)
        .py(8.0)
        .gap(2.0)
        .child(text(entry.lib_id.clone()).font(ty::FIGURE).color(current_ink).wrap())
        .children(entry.orphan.then(|| text("not found in any library").font(ty::MICRO).color(c.error)));
    let input = TextInput::new(&entry.new)
        .width(None)
        .label("New Library Reference")
        .placeholder("Library:Symbol")
        .text_style(ty::FIGURE)
        .height(28.0)
        .on_edit(move |s: &mut State| edit_of(s, index))
        .build(&links.kit)
        .key(format!("links-new-{index}"));
    let chips = (entry.candidates.len() > 1).then(|| {
        row().gap(6.0).items_center().wrap().children(entry.candidates.iter().enumerate().map(|(at, candidate)| {
            Button::new(candidate.clone())
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Regular)
                .on_press(move |s: &mut State| s.lib_links_choose(index, at))
                .build(&links.kit)
                .key(format!("links-candidate-{index}-{at}"))
        }))
    });
    let new = col().grow(1.0).min_w(0.0).px(4.0).py(6.0).gap(4.0).child(row().fill(c.well).radius(radius::ROW).border(0.5, c.edge).child(input.grow(1.0).min_w(0.0))).children(chips);
    row().key(format!("links-row-{index}")).px(12.0).items_start().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(refs).child(current).child(new)
}

fn toolbar(links: &LibLinks) -> El {
    row().h(TOOLBAR_H)
        .px(16.0)
        .gap(16.0)
        .items_center()
        .child(Button::new("Map Orphans").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.lib_links_map_orphans()).build(&links.kit).key("links-map"))
        .child(Checkbox::new(links.update_fields).label("Update symbol fields from new library").on_toggle(|s: &mut State| s.lib_links_update_fields()).build(&links.kit).key("links-update-fields"))
}

fn footer(links: &LibLinks, c: &Colors) -> El {
    let (message, ink) = match &links.status {
        Some((message, error)) => (message.clone(), if *error { c.error } else { c.ink }),
        None => (String::new(), c.ink),
    };
    row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(message).font(ty::LABEL).color(ink).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_lib_links()).build(&links.kit).key("links-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.lib_links_ok()).build(&links.kit).key("links-ok"))
}

pub fn view(s: &State, links: &LibLinks, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let head = row().h(HEAD_H).px(12.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(head_cell(c, "Symbols", Some(REFS_W))).child(head_cell(c, "Current Library Reference", Some(CURRENT_W))).child(head_cell(c, "New Library Reference", None));
    let body = if links.rows.is_empty() {
        col().grow(1.0).center().gap(4.0).child(text("The schematic has no symbol").font(ty::BODY_STRONG).color(c.ink)).child(text("Place a symbol to see its library reference here.").font(ty::LABEL).color(c.ink_muted))
    } else {
        col().key("links-rows").grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).children((0..links.rows.len()).map(|index| line(links, c, index)))
    };
    let sheet = col()
        .key("lib-links")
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
        .child(head)
        .child(body)
        .child(toolbar(links))
        .child(footer(links, c));
    el().key("lib-links-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_lib_links();
        })
        .center()
        .child(sheet)
}
