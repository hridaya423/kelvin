// Port of KiCad 10.0.8 eeschema/dialogs/dialog_lib_edit_pin_table_base.cpp: the summary, the filters, the grid of pins and the buttons of the dialog in Kelvin's look.

use std::borrow::Cow;

use rune::{Cursor, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Tx, col, el, row, spacer, text, text_input};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, SegmentedControl};

use super::{COLUMNS, Filter, Kind, NUMBER, PinTable, cell_key, row_key, table};
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 1320.0;
const HEIGHT: f32 = 720.0;
const MARK_W: f32 = 36.0;
const COUNT_W: f32 = 64.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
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
    Some(104.0),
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
        Key::Up if ev.mods.shift => s.pin_table_extend(-1, tx),
        Key::Down if ev.mods.shift => s.pin_table_extend(1, tx),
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

fn cell(t: &PinTable, shown_row: usize, column: usize, c: &Colors) -> El {
    let spec = &COLUMNS[column];
    if t.cell == Some((shown_row, column)) {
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
                    Key::Enter => s.pin_table_commit(1, 0, tx),
                    Key::Tab => s.pin_table_commit(0, if ev.mods.shift { -1 } else { 1 }, tx),
                    Key::Escape => s.pin_table_cancel(tx),
                    _ => return false,
                }
                true
            });
        return sized(input, column);
    }
    let shown = t.row_text(shown_row, column);
    let mixed = t.row_value(shown_row, column).1;
    let active = t.active == (shown_row, column);
    let duplicate = column == NUMBER && t.row_is_duplicate(shown_row);
    let ink = if duplicate { c.error } else if mixed { c.ink_muted } else if t.row_changed(shown_row, column) { c.accent } else { c.ink };
    let face = if matches!(spec.kind, Kind::Text | Kind::Length) { ty::FIGURE } else { ty::LABEL };
    let body = text(if mixed { "Mixed".to_owned() } else { shown.clone() }).font(face).color(ink).truncate().help_when_truncated(shown.clone());
    let flips = !matches!(spec.kind, Kind::Text | Kind::Length);
    sized(row().key(cell_key(shown_row, column)).h(ROW_H - 2.0).px(space::ROW_PAD).items_center().radius(radius::TIP).child(body), column)
        .fill(if active { c.active } else { rune::Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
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

fn mark_cell(t: &PinTable, shown_row: usize) -> El {
    let on = t.marked.contains(&shown_row);
    let box_ = Checkbox::new(on).label("Select pin row").hide_label().on_toggle(move |s: &mut State| s.pin_table_mark(shown_row)).build(&t.kit).key(format!("pins-mark-{shown_row}"));
    row().w(MARK_W).shrink().h(ROW_H - 2.0).items_center().child(box_)
}

fn count_cell(t: &PinTable, shown_row: usize, c: &Colors) -> El {
    row().w(COUNT_W).shrink().h(ROW_H - 2.0).px(space::ROW_PAD).items_center().child(text(t.layout[shown_row].len().to_string()).font(ty::FIGURE).color(c.ink_muted))
}

fn grid_row(s: &State, shown_row: usize) -> El {
    let c = &s.theme.c;
    let Some(t) = s.pin_table.as_ref() else { return el() };
    if shown_row >= t.layout.len() {
        return el();
    }
    let wash = if t.row_is_duplicate(shown_row) {
        c.error.alpha(0.12)
    } else if t.marked.contains(&shown_row) {
        c.accent_wash
    } else {
        crate::shell::chrome::stripe(s, shown_row, rune::Color::TRANSPARENT)
    };
    let count = t.counted.then(|| count_cell(t, shown_row, c));
    row()
        .h(ROW_H)
        .items_center()
        .px(8.0)
        .fill(wash)
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(mark_cell(t, shown_row))
        .children(count)
        .children((0..COLUMNS.len()).map(|column| cell(t, shown_row, column, c)))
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
        sized(row().h(GRID_HEAD_H).px(space::ROW_PAD).items_center().child(text(title).font(ty::MICRO).color(c.ink).max_lines(2)), at)
    });
    let count = t.counted.then(|| row().w(COUNT_W).shrink().h(GRID_HEAD_H).px(space::ROW_PAD).items_center().child(text("Count").font(ty::MICRO).color(c.ink)));
    row().h(GRID_HEAD_H).px(8.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.edge).child(el().w(MARK_W).shrink()).children(count).children(heads)
}

fn grid(t: &PinTable, c: &Colors) -> El {
    let count = t.layout.len();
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
    let group = Checkbox::new(t.by_name).label("Group by name").on_toggle(|s: &mut State| s.pin_table_group_by_name()).build(k).key("pins-group-name");
    let selected = Button::new("Group selected pins")
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Regular)
        .disabled(t.marked.len() < 2)
        .on_press(|s: &mut State| s.pin_table_group_selected())
        .build(k)
        .key("pins-group-selected");
    let hint = (t.marked.len() < 2).then(|| text("Tick two rows to group them.").font(ty::LABEL).color(c.ink_muted));
    let unit = Checkbox::new(t.by_unit).label("Current unit only").on_toggle(|s: &mut State| s.pin_table_filter(Filter::Unit)).build(k).key("pins-filter-unit");
    let body = Checkbox::new(t.by_body).label("Current body style only").on_toggle(|s: &mut State| s.pin_table_filter(Filter::Body)).build(k).key("pins-filter-body");
    let picked = Checkbox::new(t.by_selection).label("Selected pins only").on_toggle(|s: &mut State| s.pin_table_filter(Filter::Selection)).build(k).key("pins-filter-selection");
    row()
        .h(44.0)
        .px(16.0)
        .gap(16.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(group)
        .child(selected)
        .children(hint)
        .child(spacer())
        .child(unit)
        .child(body)
        .child(picked)
}

fn transfer(t: &PinTable, c: &Colors) -> El {
    let k = &t.kit;
    let export = SegmentedControl::new(&["All pins", "Only shown pins"], Some(usize::from(t.export_shown_only)))
        .label("Export")
        .fit()
        .on_pick(|s: &mut State, index, _| table(s).export_shown_only = index == 1)
        .build(k)
        .key("pins-export-scope");
    let import = SegmentedControl::new(&["Replace all existing pins", "Append to existing pins"], Some(usize::from(!t.import_replace)))
        .label("Import")
        .fit()
        .on_pick(|s: &mut State, index, _| table(s).import_replace = index == 0)
        .build(k)
        .key("pins-import-mode");
    let small = |label: &'static str, key: &'static str, press: fn(&mut State, &mut Tx)| Button::new(label).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press_tx(press).build(k).key(key);
    row()
        .h(48.0)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(text("Export").font(ty::LABEL_STRONG).color(c.ink))
        .child(export)
        .child(small("To file\u{2026}", "pins-export-file", |s, tx| s.pin_table_export(true, tx)))
        .child(small("To clipboard", "pins-export-clipboard", |s, tx| s.pin_table_export(false, tx)))
        .child(spacer())
        .child(text("Import").font(ty::LABEL_STRONG).color(c.ink))
        .child(import)
        .child(small("From file\u{2026}", "pins-import-file", |s, tx| s.pin_table_import(true, tx)))
        .child(small("From clipboard", "pins-import-clipboard", |s, tx| s.pin_table_import(false, tx)))
}

fn pending(t: &PinTable, c: &Colors) -> Option<El> {
    let pending = t.pending.as_ref()?;
    let k = &t.kit;
    let messages = pending.messages.join("  ");
    Some(
        row()
            .key("pins-import-errors")
            .px(16.0)
            .py(8.0)
            .gap(12.0)
            .items_center()
            .fill(c.error.alpha(0.1))
            .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
            .role("alertdialog")
            .label("Errors")
            .child(text(messages.clone()).font(ty::LABEL).color(c.error).min_w(0.0).shrink().truncate().help_when_truncated(messages))
            .child(spacer())
            .child(Button::new("Import anyway").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.pin_table_import_answer(true)).build(k).key("pins-import-anyway"))
            .child(Button::new("Cancel import").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.pin_table_import_answer(false)).build(k).key("pins-import-discard")),
    )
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
        .child(Button::new("Add pin").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.pin_table_add()).build(k).key("pins-add"))
        .child(Button::new("Delete pin").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.pin_table_delete()).build(k).key("pins-delete"))
        .child(text(message).font(ty::LABEL).color(ink).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_pin_table()).build(k).key("pins-cancel"))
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
        .child(transfer(t, c))
        .children(pending(t, c))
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
