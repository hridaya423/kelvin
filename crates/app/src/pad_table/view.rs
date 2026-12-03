// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_fp_edit_pad_table_base.cpp: the summary, the grid of pads and the buttons of the dialog in Kelvin's look.

use std::borrow::Cow;

use rune::{Cursor, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Tx, col, el, row, spacer, text, text_input};
use rune_kit::{Button, ButtonVariant};

use super::{COLUMNS, Kind, NUMBER, PadTable, cell_key, row_key, table};
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 1200.0;
const HEIGHT: f32 = 620.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const SUMMARY_H: f32 = 44.0;
const ROW_H: f32 = 28.0;
const GRID_HEAD_H: f32 = 30.0;
pub(super) const EDIT: &str = "pads-cell-edit";
const WIDTHS: [Option<f32>; 11] = [
    Some(72.0),
    Some(112.0),
    Some(168.0),
    Some(92.0),
    Some(92.0),
    Some(84.0),
    Some(84.0),
    Some(84.0),
    Some(84.0),
    Some(140.0),
    Some(132.0),
];

fn sized(e: El, column: usize) -> El {
    match WIDTHS[column] {
        Some(w) => e.w(w).shrink(),
        None => e.grow(1.0).min_w(120.0),
    }
}

fn typed_text(ev: &KeyEvent) -> Option<&str> {
    match &ev.key {
        Key::Text(t) if !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt => Some(t.as_str()),
        _ => None,
    }
}

pub(crate) fn cell_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Up => s.pad_table_step(-1, 0, tx),
        Key::Down => s.pad_table_step(1, 0, tx),
        Key::Left => s.pad_table_step(0, -1, tx),
        Key::Right => s.pad_table_step(0, 1, tx),
        Key::Enter | Key::Function(2) => {
            let (row, column) = table(s).active;
            s.pad_table_begin(row, column, None, tx);
        }
        Key::Text(t) if (ev.mods.cmd || ev.mods.ctrl) && !ev.mods.alt && matches!(t.as_str(), "c" | "x" | "v") => match t.as_str() {
            "v" => s.pad_table_paste(tx),
            other => s.pad_table_copy(tx, other == "x"),
        },
        _ => match typed_text(ev) {
            Some(" ") => {
                let (row, column) = table(s).active;
                s.pad_table_begin(row, column, None, tx);
            }
            Some(typed) => {
                let (row, column) = table(s).active;
                if !matches!(COLUMNS[column].kind, Kind::Choice(_)) {
                    s.pad_table_begin(row, column, Some(typed), tx);
                }
            }
            None => return false,
        },
    }
    true
}

fn cell(t: &PadTable, at: usize, column: usize, c: &Colors) -> El {
    let spec = &COLUMNS[column];
    if t.cell == Some((at, column)) {
        let input = text_input(&t.edit, ty::FIGURE).color(c.ink)
            .key(EDIT)
            .label(spec.label)
            .single_line()
            .px(space::ROW_PAD)
            .py(3.0)
            .radius(radius::TIP)
            .fill(c.well)
            .border(1.0, c.accent)
            .caret(c.accent, c.accent_wash)
            .on_edit(|s: &mut State| &mut table(s).edit)
            .on_input_key(|s: &mut State, ev, tx| {
                match ev.key {
                    Key::Enter => s.pad_table_commit(1, 0, tx),
                    Key::Tab => s.pad_table_commit(0, if ev.mods.shift { -1 } else { 1 }, tx),
                    Key::Escape => s.pad_table_cancel(tx),
                    _ => return false,
                }
                true
            });
        return sized(input, column);
    }
    let draft = &t.rows[at];
    let shown = t.shown_text(column, &draft.cells[column]);
    let changed = draft.cells[column] != draft.original[column];
    let active = t.active == (at, column);
    let duplicate = column == NUMBER && t.is_duplicate(at);
    let locked = matches!(column, super::DRILL_X | super::DRILL_Y) && !t.drill_editable(at);
    let ink = if duplicate { c.error } else if locked { c.ink_muted } else if changed { c.accent } else { c.ink };
    let flips = matches!(spec.kind, Kind::Choice(_));
    let face = if flips { ty::LABEL } else { ty::FIGURE };
    let body = text(shown.clone()).font(face).color(ink).truncate().help_when_truncated(shown.clone());
    sized(row().key(cell_key(at, column)).h(ROW_H - 2.0).px(space::ROW_PAD).items_center().radius(radius::TIP).child(body), column)
        .fill(if active { c.active } else { rune::Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(if flips { Cursor::Pointer } else { Cursor::Text })
        .motion(motion::FAST)
        .focusable(active)
        .role("button")
        .label(format!("{}: {shown}", spec.label))
        .on_press_tx(move |s: &mut State, tx| {
            s.pad_table_commit(0, 0, tx);
            if flips || table(s).active == (at, column) {
                s.pad_table_begin(at, column, None, tx);
            } else {
                s.pad_table_activate(at, column, tx);
            }
        })
        .on_key(cell_keys)
}

fn grid_row(s: &State, at: usize) -> El {
    let c = &s.theme.c;
    let Some(t) = s.pad_table.as_ref() else { return el() };
    if at >= t.rows.len() {
        return el();
    }
    let wash = if t.is_duplicate(at) { c.error.alpha(0.12) } else { crate::shell::chrome::stripe(s, at, rune::Color::TRANSPARENT) };
    row().h(ROW_H).items_center().px(8.0).fill(wash).border_sides([0.0, 0.0, 0.5, 0.0], c.rule).children((0..COLUMNS.len()).map(|column| cell(t, at, column, c)))
}

fn grid_key(_: &State, at: usize) -> Cow<'_, str> {
    Cow::Owned(row_key(at))
}

fn header(c: &Colors) -> El {
    let heads = COLUMNS.iter().enumerate().map(|(at, column)| {
        sized(row().h(GRID_HEAD_H).px(space::ROW_PAD).items_center().child(text(column.label).font(ty::LABEL_STRONG).color(c.ink).truncate()), at)
    });
    row().h(GRID_HEAD_H).px(8.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.edge).children(heads)
}

fn grid(t: &PadTable, c: &Colors) -> El {
    let count = t.rows.len();
    if count == 0 {
        return col()
            .grow(1.0)
            .center()
            .gap(4.0)
            .child(text("This footprint has no pads").font(ty::BODY_STRONG).color(c.ink))
            .child(text("Place pads in the footprint editor to list them here.").font(ty::LABEL).color(c.ink_muted));
    }
    let rows = col().key("pads-rows").growth(GrowthSpec::default()).virtual_rows(count, ROW_H, grid_key, grid_row);
    col().grow(1.0).min_h(0.0).child(header(c)).child(col().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
}

fn summary(t: &PadTable, c: &Colors) -> El {
    let numbers = t.numbers();
    let duplicates = numbers.get_duplicates();
    let facts = [("Pad numbers", numbers.get_summary()), ("Pad count", t.rows.len().to_string()), ("Duplicate pads", duplicates.clone())];
    let items = facts.into_iter().map(|(label, value)| {
        let warn = label == "Duplicate pads" && duplicates != "none";
        row()
            .gap(6.0)
            .items_center()
            .min_w(0.0)
            .child(text(label).font(ty::LABEL).color(c.ink_muted))
            .child(text(if value.is_empty() { "none".to_owned() } else { value.clone() }).font(ty::FIGURE).color(if warn { c.error } else { c.ink }).truncate().help_when_truncated(value))
    });
    row()
        .h(SUMMARY_H)
        .px(16.0)
        .gap(24.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .children(items)
        .child(spacer())
        .child(text(format!("Lengths in {}, delay in ps", t.length_unit())).font(ty::LABEL).color(c.ink_muted))
}

fn footer(t: &PadTable, c: &Colors) -> El {
    let k = &t.kit;
    let (message, ink) = match &t.status {
        Some((text, error)) => (text.clone(), if *error { c.error } else { c.ink }),
        None if t.changed() => ("OK writes the changes as one step.".to_owned(), c.ink_muted),
        None => (String::new(), c.ink_muted),
    };
    row().h(FOOTER_H)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(message).font(ty::LABEL).color(ink).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_pad_table()).build(k).key("pads-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.pad_table_ok()).build(k).key("pads-ok"))
}

pub fn view(s: &State, t: &PadTable, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let title = row()
        .h(HEADER_H)
        .px(16.0)
        .gap(16.0)
        .items_center()
        .child(text(super::TITLE).font(ty::BODY_STRONG).color(c.ink))
        .child(text(t.document.clone()).font(ty::LABEL).color(c.ink_muted).truncate())
        .child(spacer())
        .child(caps(c, &["Esc".into()]));
    let sheet = col()
        .key("pad-table")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(super::TITLE)
        .child(title)
        .child(summary(t, c))
        .child(grid(t, c))
        .child(footer(t, c));
    el().key("pad-table-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_pad_table();
        })
        .center()
        .child(sheet)
}
