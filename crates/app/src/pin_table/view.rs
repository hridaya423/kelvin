// Port of KiCad 10.0.8 eeschema/dialogs/dialog_lib_edit_pin_table_base.cpp: the summary, the filters, the grid of pins and the buttons of the dialog in Kelvin's look.

use std::borrow::Cow;

use rune::{Cursor, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Tx, col, el, row, spacer, text, text_input};
use rune_kit::{Button, ButtonVariant, Checkbox};

use super::{COLUMNS, Filter, Kind, NUMBER, PinTable, cell_key, row_key, table};
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 1320.0;
const HEIGHT: f32 = 680.0;
const HEADER_H: f32 = 48.0;
const FOOTER_H: f32 = 56.0;
const SUMMARY_H: f32 = 44.0;
const ROW_H: f32 = 28.0;
const GRID_HEAD_H: f32 = 30.0;
pub(super) const EDIT: &str = "pins-cell-edit";
const WIDTHS: [Option<f32>; 13] = [
    Some(72.0),
    None,
    Some(112.0),
    Some(128.0),
    Some(84.0),
    Some(132.0),
    Some(120.0),
    Some(96.0),
    Some(76.0),
    Some(76.0),
    Some(64.0),
    Some(84.0),
    Some(92.0),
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

fn cell_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Up => s.pin_table_step(-1, 0, tx),
        Key::Down => s.pin_table_step(1, 0, tx),
        Key::Left => s.pin_table_step(0, -1, tx),
        Key::Right => s.pin_table_step(0, 1, tx),
        Key::Delete => s.pin_table_delete(),
        Key::Enter | Key::Function(2) => {
            let (row, column) = table(s).active;
            s.pin_table_begin(row, column, None, tx);
        }
        _ => match typed_text(ev) {
            Some(" ") => {
                let (row, column) = table(s).active;
                s.pin_table_begin(row, column, None, tx);
            }
            Some(typed) => {
                let (row, column) = table(s).active;
                if matches!(COLUMNS[column].kind, Kind::Text | Kind::Length) {
                    s.pin_table_begin(row, column, Some(typed), tx);
                }
            }
            None => return false,
        },
    }
    true
}

fn cell(t: &PinTable, shown_row: usize, at: usize, column: usize, c: &Colors) -> El {
    let spec = &COLUMNS[column];
    if t.cell == Some((shown_row, column)) {
        let input = text_input(&t.edit, ty::FIGURE)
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
                    Key::Enter => s.pin_table_commit(1, 0, tx),
                    Key::Tab => s.pin_table_commit(0, if ev.mods.shift { -1 } else { 1 }, tx),
                    Key::Escape => s.pin_table_cancel(tx),
                    _ => return false,
                }
                true
            });
        return sized(input, column);
    }
    let draft = &t.rows[at];
    let shown = t.shown_text(column, &draft.cells[column]);
    let changed = draft.id.is_some() && draft.cells[column] != draft.original[column];
    let active = t.active == (shown_row, column);
    let duplicate = column == NUMBER && t.is_duplicate(at);
    let ink = if duplicate { c.error } else if changed || draft.id.is_none() { c.accent } else { c.ink };
    let face = if matches!(spec.kind, Kind::Text | Kind::Length) { ty::FIGURE } else { ty::LABEL };
    let body = text(shown.clone()).font(face).color(ink).truncate().help_when_truncated(shown.clone());
    let flips = !matches!(spec.kind, Kind::Text | Kind::Length);
    sized(row().key(cell_key(shown_row, column)).h(ROW_H - 2.0).px(space::ROW_PAD).items_center().radius(radius::TIP).child(body), column)
        .fill(if active { c.active } else { rune::Color::TRANSPARENT })
        .hover(c.hover)
        .cursor(if flips { Cursor::Pointer } else { Cursor::Text })
        .motion(motion::FAST)
        .focusable(active)
        .role("button")
        .label(format!("{}: {shown}", spec.label))
        .on_press_tx(move |s: &mut State, tx| {
            s.pin_table_commit(0, 0, tx);
            if flips || table(s).active == (shown_row, column) {
                s.pin_table_begin(shown_row, column, None, tx);
            } else {
                s.pin_table_activate(shown_row, column, tx);
            }
        })
        .on_key(cell_keys)
}

fn grid_row(s: &State, shown_row: usize) -> El {
    let c = &s.theme.c;
    let Some(t) = s.pin_table.as_ref() else { return el() };
    let Some(&at) = t.shown().get(shown_row) else { return el() };
    let wash = if t.is_duplicate(at) { c.error.alpha(0.12) } else { rune::Color::TRANSPARENT };
    row().h(ROW_H).items_center().px(8.0).fill(wash).border_sides([0.0, 0.0, 0.5, 0.0], c.rule).children((0..COLUMNS.len()).map(|column| cell(t, shown_row, at, column, c)))
}

fn grid_key(s: &State, shown_row: usize) -> Cow<'_, str> {
    match s.pin_table.as_ref() {
        Some(t) => Cow::Owned(row_key(t, shown_row)),
        None => Cow::Borrowed("missing"),
    }
}

fn header(t: &PinTable, c: &Colors) -> El {
    let heads = COLUMNS.iter().enumerate().map(|(at, column)| {
        let title = if column.kind == Kind::Length { format!("{} ({})", column.label, t.length_unit()) } else { column.label.to_owned() };
        sized(row().h(GRID_HEAD_H).px(space::ROW_PAD).items_center().child(text(title).font(ty::LABEL_STRONG).color(c.ink).truncate()), at)
    });
    row().h(GRID_HEAD_H).px(8.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.edge).children(heads)
}

fn grid(t: &PinTable, c: &Colors) -> El {
    let count = t.shown().len();
    if count == 0 {
        let (title, hint) = if t.rows.is_empty() {
            ("This symbol has no pins", "Add pin puts the first row in the table.")
        } else {
            ("No pin matches the filters", "Clear a filter to see the other pins.")
        };
        return col().grow(1.0).center().gap(4.0).child(text(title).font(ty::BODY_STRONG).color(c.ink)).child(text(hint).font(ty::LABEL).color(c.ink_muted));
    }
    let rows = col().key("pins-rows").growth(GrowthSpec::default()).virtual_rows(count, ROW_H, grid_key, grid_row);
    col().grow(1.0).min_h(0.0).child(header(t, c)).child(col().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
}

fn summary(t: &PinTable, c: &Colors) -> El {
    let numbers = t.numbers();
    let count = t.rows.len();
    let duplicates = numbers.get_duplicates();
    let facts = [
        ("Pin numbers", numbers.get_summary()),
        ("Pins", count.to_string()),
        ("Duplicate pins", duplicates.clone()),
    ];
    let items = facts.into_iter().map(|(label, value)| {
        let warn = label == "Duplicate pins" && duplicates != "none";
        row()
            .gap(6.0)
            .items_center()
            .min_w(0.0)
            .child(text(label).font(ty::LABEL).color(c.ink_muted))
            .child(text(if value.is_empty() { "none".to_owned() } else { value.clone() }).font(ty::FIGURE).color(if warn { c.error } else { c.ink }).truncate().help_when_truncated(value))
    });
    row().h(SUMMARY_H).px(16.0).gap(24.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).children(items)
}

fn filters(t: &PinTable, c: &Colors) -> El {
    let k = &t.kit;
    let unit = Checkbox::new(t.by_unit).label("Current unit only").on_toggle(|s: &mut State| s.pin_table_filter(Filter::Unit)).build(k).key("pins-filter-unit");
    let body = Checkbox::new(t.by_body).label("Current body style only").on_toggle(|s: &mut State| s.pin_table_filter(Filter::Body)).build(k).key("pins-filter-body");
    let picked = Checkbox::new(t.by_selection).label("Selected pins only").on_toggle(|s: &mut State| s.pin_table_filter(Filter::Selection)).build(k).key("pins-filter-selection");
    row().h(44.0).px(16.0).gap(20.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(unit).child(body).child(picked)
}

fn footer(t: &PinTable, c: &Colors) -> El {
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
        .child(Button::new("Add pin").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.pin_table_add()).build(k).key("pins-add"))
        .child(Button::new("Delete pin").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.pin_table_delete()).build(k).key("pins-delete"))
        .child(text(message).font(ty::LABEL).color(ink).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Export\u{2026}").variant(ButtonVariant::Ghost).on_press_tx(|s: &mut State, tx| s.pin_table_transfer("lib_symbol.pin_table", tx)).build(k).key("pins-export"))
        .child(Button::new("Import\u{2026}").variant(ButtonVariant::Ghost).on_press_tx(|s: &mut State, tx| s.pin_table_transfer("lib_pin.import_table", tx)).build(k).key("pins-import"))
        .child(Button::new("Cancel").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.close_pin_table()).build(k).key("pins-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.pin_table_ok()).build(k).key("pins-ok"))
}

pub fn view(s: &State, t: &PinTable, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let title = row()
        .h(HEADER_H)
        .px(16.0)
        .gap(16.0)
        .items_center()
        .child(text(super::TITLE).font(ty::BODY_STRONG).color(c.ink))
        .child(text(format!("{} \u{b7} {}", t.library, t.symbol)).font(ty::LABEL).color(c.ink_muted).truncate())
        .child(spacer())
        .child(caps(c, &["Esc".into()]));
    let sheet = col()
        .key("pin-table")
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
        .child(filters(t, c))
        .child(grid(t, c))
        .child(footer(t, c));
    el().key("pin-table-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_pin_table();
        })
        .center()
        .child(sheet)
}
