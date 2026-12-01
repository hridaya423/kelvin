// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_board_statistics_base.cpp: the options, the report and the file of the dialog in Kelvin's look.

use std::borrow::Cow;

use rune::{El, GrowthSpec, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, TextInput};

use super::{BoardStatistics, Options, TITLE};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 980.0;
const HEIGHT: f32 = 660.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const TOOLBAR_H: f32 = 52.0;
const SIDE_W: f32 = 260.0;
const ROW_H: f32 = 28.0;
const LINE_H: f32 = 18.0;

fn option(p: &BoardStatistics, c: &Colors, name: &'static str, key: &'static str, on: bool, flip: fn(&mut Options)) -> El {
    let check = Checkbox::new(on).on_toggle(move |s: &mut State| s.board_statistics_option(flip)).build(&p.kit).key(key).label(name);
    row().min_h(ROW_H).px(space::ROW_PAD).gap(8.0).items_center().child(check).child(text(name).font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0))
}

fn side(p: &BoardStatistics, c: &Colors) -> El {
    let o = p.options;
    col().w(SIDE_W)
        .border_sides([0.0, 0.5, 0.0, 0.0], c.rule)
        .child(group_label(c, "Options"))
        .child(option(p, c, "Exclude footprints with no pads", "statistics-no-pads", o.exclude_footprints_without_pads, |o| o.exclude_footprints_without_pads = !o.exclude_footprints_without_pads))
        .child(option(p, c, "Subtract holes from board area", "statistics-holes-board", o.subtract_holes_from_board, |o| o.subtract_holes_from_board = !o.subtract_holes_from_board))
        .child(option(p, c, "Subtract holes from copper areas", "statistics-holes-copper", o.subtract_holes_from_copper, |o| o.subtract_holes_from_copper = !o.subtract_holes_from_copper))
}

fn line_key(s: &State, i: usize) -> Cow<'_, str> {
    let _ = s;
    Cow::Owned(format!("statistics-line-{i}"))
}

fn line(s: &State, i: usize) -> El {
    let Some(p) = s.board_statistics.as_ref() else { return el() };
    let line = p.report.lines().nth(i).unwrap_or_default();
    row().h(LINE_H).px(12.0).items_center().child(text(line.to_owned()).font(ty::MONO).color(s.theme.c.ink).truncate().grow(1.0).min_w(0.0))
}

fn body(p: &BoardStatistics, c: &Colors, room: f32) -> El {
    let output = TextInput::new(&p.output)
        .width(None)
        .label("Report file")
        .text_style(ty::LABEL)
        .height(ROW_H + 4.0)
        .on_edit(|s: &mut State| &mut s.board_statistics.as_mut().expect("open").output)
        .on_submit(|s: &mut State, _| s.board_statistics_write())
        .build(&p.kit)
        .key("statistics-output");
    let write = Button::new("Generate Report File").variant(ButtonVariant::Submit).control_size(ControlSize::Regular).on_press(|s: &mut State| s.board_statistics_write()).build(&p.kit).key("statistics-write").default_button();
    let toolbar = row().h(TOOLBAR_H).px(16.0).gap(12.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(text("Report file").font(ty::LABEL).color(c.ink_muted)).child(output.grow(1.0).min_w(0.0)).child(write);
    let lines = p.report.lines().count();
    let rows = col().key("statistics-rows").growth(GrowthSpec::default()).virtual_rows(lines, LINE_H, line_key, line);
    let report = col().grow(1.0).min_h(0.0).mx(12.0).my(12.0).radius(radius::ROW).fill(c.well).border(0.5, c.edge).py(6.0).role("log").label("Board statistics report").child(col().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(rows));
    col().grow(1.0).min_w(0.0).h(room).child(toolbar).child(report)
}

fn footer(p: &BoardStatistics, c: &Colors) -> El {
    let (message, ink) = match &p.status {
        Some((text, error)) => (text.clone(), if *error { c.error } else { c.ink }),
        None => (String::new(), c.ink_muted),
    };
    row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(message).font(ty::LABEL).color(ink).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Close").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_board_statistics()).build(&p.kit))
}

pub fn view(s: &State, p: &BoardStatistics, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let room = h - FOOTER_H - HEADER_H;
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let sheet = col()
        .key("board-statistics")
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
        .child(row().h(room).child(side(p, c).h(room)).child(body(p, c, room)))
        .child(footer(p, c));
    el().key("board-statistics-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_board_statistics();
        })
        .center()
        .child(sheet)
}
