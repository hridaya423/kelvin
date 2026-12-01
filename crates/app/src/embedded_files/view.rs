// Port of KiCad 10.0.8 common/tool/embed_tool.cpp: the list of embedded files and the three actions in Kelvin's look.

use rune::{Cursor, El, FileDialogOptions, ScrollSpec, Tx, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize};

use super::{EmbeddedFilesDialog, TITLE};
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 520.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const TOOLBAR_H: f32 = 48.0;
const ROW_H: f32 = 32.0;
const LIST_H: f32 = 240.0;
const TYPE_W: f32 = 110.0;

fn add_file(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions { title: "Select a file to embed".into(), ..FileDialogOptions::default() };
    tx.open_file(options, |s: &mut State, result: rune::FileDialogResult, _: &mut Tx| {
        if let Ok(Some(path)) = result {
            s.embedded_files_add(&path);
        }
    });
}

fn extract_file(s: &mut State, tx: &mut Tx) {
    let Some(name) = s.embedded_files.as_ref().and_then(|dialog| dialog.selected.clone()) else { return };
    let options = FileDialogOptions { title: "Extract embedded file".into(), file_name: Some(name), ..FileDialogOptions::default() };
    tx.save_file(options, |s: &mut State, result: rune::FileDialogResult, _: &mut Tx| {
        if let Ok(Some(path)) = result {
            s.embedded_files_extract(&path);
        }
    });
}

fn file_row(s: &State, c: &Colors, index: usize, name: String, kind: &'static str, on: bool) -> El {
    let chosen = name.clone();
    row().key(format!("embedded-file-{index}"))
        .h(ROW_H)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("row")
        .checked(on)
        .label(name.clone())
        .fill(crate::shell::chrome::stripe(s, index, if on { c.accent_wash } else { rune::Color::TRANSPARENT }))
        .on_press(move |s: &mut State| s.embedded_files_select(&chosen))
        .child(text(name).font(ty::LABEL).color(c.ink).truncate().grow(1.0).min_w(0.0))
        .child(text(kind).font(ty::LABEL).color(c.ink_muted).w(TYPE_W))
}

fn toolbar(d: &EmbeddedFilesDialog, c: &Colors) -> El {
    let none = d.selected.is_none();
    row().h(TOOLBAR_H)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(Button::new("Add File...").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press_tx(add_file).build(&d.kit).key("embedded-add"))
        .child(Button::new("Remove File").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(none).on_press(|s: &mut State| s.embedded_files_remove()).build(&d.kit).key("embedded-remove"))
        .child(Button::new("Extract File...").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(none).on_press_tx(extract_file).build(&d.kit).key("embedded-extract"))
}

pub fn view(s: &State, d: &EmbeddedFilesDialog, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let files = s.embedded_file_list();
    let empty = files.is_empty().then(|| text("No files are embedded.").font(ty::LABEL).color(c.ink_muted).pin(Some(12.0), Some(8.0), None, None));
    let rows = files.into_iter().enumerate().map(|(index, (name, kind))| {
        let on = d.selected.as_deref() == Some(name.as_str());
        file_row(s, c, index, name, kind, on)
    });
    let list = col().key("embedded-rows").h(LIST_H).mx(16.0).my(12.0).radius(radius::ROW).fill(c.well).border(0.5, c.edge).role("list").label(TITLE).scroll(ScrollSpec { stick_bottom: false }).children(rows).children(empty);
    let fonts = s.embedded_fonts().map(|on| {
        row().h(TOOLBAR_H).px(16.0).items_center().child(Checkbox::new(on).label("Embed fonts").on_toggle(move |s: &mut State| s.embedded_files_set_fonts(!on)).build(&d.kit).key("embedded-fonts"))
    });
    let (message, ink) = match &d.status {
        Some((text, error)) => (text.clone(), if *error { c.error } else { c.ink }),
        None => (String::new(), c.ink_muted),
    };
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let footer = row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(message).font(ty::LABEL).color(ink).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_embedded_files()).build(&d.kit).key("embedded-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.close_embedded_files_ok()).build(&d.kit).key("embedded-ok").default_button());
    let sheet = col()
        .key("embedded-files")
        .w(w)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(title)
        .child(toolbar(d, c))
        .child(list)
        .children(fonts)
        .child(footer);
    el().key("embedded-files-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_embedded_files();
        })
        .center()
        .child(sheet)
}
