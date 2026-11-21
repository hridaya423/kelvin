// Port of KiCad 10.0.8 eeschema/dialogs/dialog_bom_base.cpp: the generator list, the Name and Command line fields and the Messages of the Bill of Materials dialog in Kelvin's look.

use rune::{Cursor, El, FileDialogOptions, ScrollSpec, Tx, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, TextInput};

use super::{BomDialog, Entry, TITLE};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 920.0;
const HEIGHT: f32 = 560.0;
const HEADER_H: f32 = 48.0;
const FOOTER_H: f32 = 56.0;
const LIST_W: f32 = 280.0;
const ROW_H: f32 = 32.0;
const FIELD_LABEL_H: f32 = 24.0;

fn entry_row(d: &BomDialog, c: &Colors, index: usize, entry: &Entry) -> El {
    let on = d.selected == Some(index);
    let ink = if entry.missing { c.ink_muted } else { c.ink };
    row()
        .key(format!("bom-generator-{index}"))
        .h(ROW_H)
        .px(12.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("row")
        .checked(on)
        .label(entry.label())
        .fill(if on { c.accent_wash } else { rune::Color::TRANSPARENT })
        .on_press(move |s: &mut State| s.bom_dialog_select(index))
        .child(text(entry.label()).font(ty::LABEL).color(ink).truncate().min_w(0.0))
}

fn choose_generator(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions { title: "Generator File".into(), ..FileDialogOptions::default() };
    tx.open_file(options, |s: &mut State, result: rune::FileDialogResult, _: &mut Tx| {
        if let Ok(Some(path)) = result {
            s.bom_dialog_choose(&path);
        }
    });
}

fn list(d: &BomDialog, c: &Colors) -> El {
    let toolbar = row()
        .h(40.0)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .child(Button::new("Add").variant(ButtonVariant::Outline).control_size(ControlSize::Small).on_press_tx(choose_generator).build(&d.kit).key("bom-add"))
        .child(Button::new("Remove").variant(ButtonVariant::Outline).control_size(ControlSize::Small).disabled(d.selected.is_none()).on_press(|s: &mut State| s.bom_dialog_remove()).build(&d.kit).key("bom-remove"));
    let rows = d.entries.iter().enumerate().map(|(index, entry)| entry_row(d, c, index, entry));
    col()
        .w(LIST_W)
        .shrink()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(group_label(c, "Generators"))
        .child(toolbar)
        .child(col().key("bom-generators").grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).children(rows))
}

fn field(d: &BomDialog, c: &Colors, label: &'static str, key: &'static str, edit: fn(&mut State) -> &mut rune::TextEdit, changed: fn(&mut State)) -> El {
    let source = match key {
        "bom-name" => &d.name,
        _ => &d.command,
    };
    let input = TextInput::new(source)
        .width(None)
        .label(label)
        .text_style(ty::FIGURE)
        .height(28.0)
        .disabled(d.selected.is_none())
        .on_edit(edit)
        .on_change(move |s: &mut State, _| changed(s))
        .build(&d.kit)
        .key(key);
    col().gap(4.0).child(row().h(FIELD_LABEL_H).items_end().child(text(label).font(ty::MICRO).color(c.ink_muted))).child(row().fill(c.well).radius(radius::ROW).border(0.5, c.edge).child(input.grow(1.0).min_w(0.0)))
}

fn name_edit(s: &mut State) -> &mut rune::TextEdit {
    &mut s.bom_dialog.as_mut().expect("open").name
}

fn command_edit(s: &mut State) -> &mut rune::TextEdit {
    &mut s.bom_dialog.as_mut().expect("open").command
}

fn details(d: &BomDialog, c: &Colors) -> El {
    let messages = col().key("bom-messages").grow(1.0).min_h(0.0).fill(c.well).radius(radius::ROW).border(0.5, c.edge).px(8.0).py(8.0).scroll(ScrollSpec { stick_bottom: false }).child(text(d.messages.clone()).font(ty::FIGURE).color(c.ink).wrap());
    col()
        .grow(1.0)
        .min_w(0.0)
        .px(16.0).py(16.0)
        .gap(12.0)
        .child(field(d, c, "Name", "bom-name", name_edit, |s| s.bom_dialog_name_edited()))
        .child(field(d, c, "Command line", "bom-command", command_edit, |s| s.bom_dialog_command_edited()))
        .child(col().grow(1.0).min_h(0.0).gap(4.0).child(row().h(FIELD_LABEL_H).items_end().child(text("Messages").font(ty::MICRO).color(c.ink_muted))).child(messages))
}

fn adding(d: &BomDialog, c: &Colors) -> Option<El> {
    let adding = d.adding.as_ref()?;
    let input = TextInput::new(&adding.name).width(Some(260.0)).label("Generator nickname").text_style(ty::LABEL).height(28.0).on_edit(|s: &mut State| &mut s.bom_dialog.as_mut().expect("open").adding.as_mut().expect("adding").name).build(&d.kit).key("bom-add-name");
    Some(
        row()
            .h(48.0)
            .px(16.0)
            .gap(12.0)
            .items_center()
            .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
            .child(text("Generator nickname:").font(ty::LABEL).color(c.ink))
            .child(row().fill(c.well).radius(radius::ROW).border(0.5, c.edge).child(input))
            .child(text(adding.path.clone()).font(ty::MICRO).color(c.ink_muted).truncate().min_w(0.0).shrink())
            .child(spacer())
            .child(Button::new("Cancel").variant(ButtonVariant::Outline).control_size(ControlSize::Small).on_press(|s: &mut State| s.bom_dialog_cancel_add()).build(&d.kit).key("bom-add-cancel"))
            .child(Button::new("Add generator").variant(ButtonVariant::Submit).control_size(ControlSize::Small).on_press(|s: &mut State| s.bom_dialog_add()).build(&d.kit).key("bom-add-ok")),
    )
}

fn footer(d: &BomDialog, c: &Colors) -> El {
    let ready = d.selected.and_then(|index| d.entries.get(index)).is_some_and(|entry| !entry.missing);
    row()
        .h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(Button::new("Reset to Defaults").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.bom_dialog_reset()).build(&d.kit).key("bom-reset"))
        .child(text(d.error.clone().unwrap_or_default()).font(ty::LABEL).color(c.error).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Close").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.close_bom_dialog()).build(&d.kit).key("bom-close"))
        .child(Button::new("Generate").variant(ButtonVariant::Submit).disabled(!ready).on_press(|s: &mut State| s.bom_dialog_generate()).build(&d.kit).key("bom-generate"))
}

pub fn view(s: &State, d: &BomDialog, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let sheet = col()
        .key("bom-dialog")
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
        .child(row().grow(1.0).min_h(0.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(list(d, c)).child(details(d, c)))
        .children(adding(d, c))
        .child(footer(d, c));
    el().key("bom-dialog-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_bom_dialog();
        })
        .center()
        .child(sheet)
}
