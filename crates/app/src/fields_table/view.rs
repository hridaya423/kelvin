// Port of KiCad 10.0.8 eeschema/dialogs/dialog_symbol_fields_table_base.cpp, the Edit tab: the fields and the toolbar and the grid of the dialog in Kelvin's look.

use std::borrow::Cow;

use rune::{Cursor, El, GrowthSpec, Key, ScrollSpec, col, el, icon, row, spacer, text, text_input};
use rune_kit::{Button, ButtonVariant, Checkbox, Select, SelectAppearance, TextInput};

use super::{Column, FieldsTable, Scope, TITLE, table};
use crate::shell::chrome::{caps, group_label};
use crate::shell::{State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 1120.0;
const HEIGHT: f32 = 700.0;
const SIDE_W: f32 = 300.0;
const HEADER_H: f32 = 48.0;
const FOOTER_H: f32 = 56.0;
const TOOLBAR_H: f32 = 52.0;
const ROW_H: f32 = 28.0;
const GRID_HEAD_H: f32 = 30.0;
const EDIT: &str = "fields-cell-edit";

fn grid_row(s: &State, i: usize) -> El {
    let c = &s.theme.c;
    let Some(t) = s.fields_table.as_ref() else { return el() };
    let Some(r) = t.rows.get(i) else { return el() };
    let cells = t.shown().into_iter().map(|(at, column)| cell(s, t, i, at, column, r.cells.get(at).map_or("", String::as_str), c));
    row().h(ROW_H).items_center().px(8.0).border_sides([0.0, 0.0, 0.5, 0.0], c.rule).children(cells)
}

fn width(column: &Column) -> Option<f32> {
    match column.name.as_str() {
        "Reference" => Some(120.0),
        "${QUANTITY}" | "${ITEM_NUMBER}" => Some(56.0),
        _ if column.attribute() => Some(96.0),
        _ => None,
    }
}

fn sized(e: El, column: &Column) -> El {
    match width(column) {
        Some(w) => e.w(w).shrink(),
        None => e.grow(1.0).min_w(96.0),
    }
}

fn cell(s: &State, t: &FieldsTable, row_at: usize, column_at: usize, column: &Column, shown: &str, c: &Colors) -> El {
    let editing = t.cell == Some((row_at, column_at));
    let key = format!("fields-cell-{row_at}-{column_at}");
    if editing {
        let input = text_input(&t.edit, ty::FIGURE)
            .key(EDIT)
            .label(column.label.clone())
            .single_line()
            .px(space::ROW_PAD)
            .py(3.0)
            .radius(radius::TIP)
            .fill(c.well)
            .border(1.0, c.accent)
            .caret(c.accent, c.accent_wash)
            .on_edit(|s: &mut State| &mut table(s).edit)
            .on_input_key(|s: &mut State, ev, _| match ev.key {
                Key::Enter => {
                    s.fields_table_commit();
                    true
                }
                Key::Escape => {
                    s.fields_table_cancel();
                    true
                }
                _ => false,
            });
        return sized(input, column);
    }
    let mixed = shown == "-- mixed values --";
    let ink = if mixed || column.derived() { c.ink_muted } else { c.ink };
    let label = if column.attribute() {
        match shown {
            "1" => "Yes",
            "0" => "No",
            other => other,
        }
    } else {
        shown
    };
    let face = if column.name == "Reference" || column.name.starts_with("${") && !column.attribute() { ty::FIGURE } else { ty::LABEL };
    let body = text(label.to_owned()).font(face).color(ink).truncate().help_when_truncated(label.to_owned());
    let base = sized(row().key(key).h(ROW_H - 2.0).px(space::ROW_PAD).items_center().radius(radius::TIP).child(body), column);
    if column.derived() {
        return base;
    }
    let _ = s;
    base.hover(c.hover).cursor(Cursor::Text).motion(motion::FAST).on_press_tx(move |s: &mut State, tx| {
        s.fields_table_commit();
        s.fields_table_begin(row_at, column_at, tx);
    })
}

fn grid_key(s: &State, i: usize) -> Cow<'_, str> {
    match s.fields_table.as_ref().and_then(|t| t.rows.get(i)).and_then(|r| r.members.first()) {
        Some(first) => Cow::Owned(format!("row-{}-{i}", first.id)),
        None => Cow::Borrowed("missing"),
    }
}

fn header(t: &FieldsTable, c: &Colors) -> El {
    let sorted = t.sorted_by();
    let heads = t.shown().into_iter().map(|(at, column)| {
        let arrow = sorted.filter(|(current, _)| *current == at).map(|(_, ascending)| {
            icon(if ascending { &icons::MOVE_UP } else { &icons::MOVE_DOWN }, 12.0).color(c.ink_muted)
        });
        let label = text(column.label.clone()).font(ty::LABEL_STRONG).color(c.ink).truncate();
        let head = row().key(format!("fields-head-{at}")).h(GRID_HEAD_H).px(space::ROW_PAD).gap(4.0).items_center().child(label).children(arrow);
        let head = sized(head, column);
        if column.name == "${ITEM_NUMBER}" {
            return head;
        }
        head.hover(c.hover).cursor(Cursor::Pointer).focusable(true).role("button").label(format!("Sort by {}", column.label)).on_press(move |s: &mut State| s.fields_table_sort(at))
    });
    row().h(GRID_HEAD_H).px(8.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.edge).children(heads)
}

fn grid(s: &State, t: &FieldsTable, c: &Colors) -> El {
    if t.rows.is_empty() {
        let (title, hint) = if t.filter.text.is_empty() {
            ("No symbols", "The schematic has no symbol in this scope.")
        } else {
            ("No symbol matches the filter", "Clear the filter to see every symbol of the scope.")
        };
        return col().grow(1.0).center().gap(4.0).child(text(title).font(ty::BODY_STRONG).color(c.ink)).child(text(hint).font(ty::LABEL).color(c.ink_muted));
    }
    let rows = col().key("fields-rows").growth(GrowthSpec::default()).virtual_rows(t.rows.len(), ROW_H, grid_key, grid_row);
    let _ = s;
    col().grow(1.0).min_h(0.0).child(header(t, c)).child(col().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
}

fn controls(t: &FieldsTable, c: &Colors) -> El {
    let k = &t.kit;
    let rows = t.columns.iter().enumerate().map(|(at, column)| {
        let show = Checkbox::new(column.show)
            .on_toggle(move |s: &mut State| s.fields_table_toggle(at, false))
            .build(k)
            .key(format!("fields-show-{at}"))
            .label(format!("Show {}", column.label));
        let group = Checkbox::new(column.group_by)
            .on_toggle(move |s: &mut State| s.fields_table_toggle(at, true))
            .build(k)
            .key(format!("fields-group-{at}"))
            .label(format!("Group by {}", column.label));
        row().h(ROW_H)
            .px(space::ROW_PAD)
            .gap(8.0)
            .items_center()
            .child(show)
            .child(text(column.label.clone()).font(ty::LABEL).color(c.ink).truncate().grow(1.0).min_w(0.0))
            .child(group)
    });
    let titles = row().h(space::ROW_H).px(space::ROW_PAD).gap(8.0).items_center().child(text("Show").font(ty::MICRO).color(c.ink_muted)).child(spacer()).child(text("Group by").font(ty::MICRO).color(c.ink_muted));
    col().w(SIDE_W)
        .border_sides([0.0, 0.5, 0.0, 0.0], c.rule)
        .child(group_label(c, "Fields"))
        .child(titles)
        .child(col().grow(1.0).min_h(0.0).px(4.0).scroll(ScrollSpec { stick_bottom: false }).children(rows))
}

fn toolbar(t: &FieldsTable, c: &Colors, layer: &mut Vec<El>) -> El {
    let k = &t.kit;
    let filter = TextInput::new(&t.filter)
        .width(Some(260.0))
        .label("Filter")
        .placeholder("Filter by reference")
        .on_edit(|s: &mut State| &mut table(s).filter)
        .on_change(|s: &mut State, _| s.fields_table_filter())
        .build(k)
        .key("fields-filter");
    let names: Vec<&str> = Scope::ALL.iter().map(|scope| scope.label()).collect();
    let scope = Select::new("fields-scope", &names)
        .appearance(SelectAppearance::Field)
        .width(190.0)
        .current(Some(t.scope.label()))
        .label("Scope")
        .open(t.menu)
        .on_toggle(|s: &mut State| {
            let t = table(s);
            t.menu = !t.menu;
        })
        .on_close(|s: &mut State| table(s).menu = false)
        .on_choose(|s: &mut State, chosen, _| {
            if let Some(scope) = Scope::ALL.into_iter().find(|scope| scope.label() == chosen) {
                s.fields_table_scope(scope);
            }
        })
        .build(k, layer);
    let group = Checkbox::new(t.grouping()).label("Group symbols").on_toggle(|s: &mut State| s.fields_table_group_symbols()).build(k).key("fields-group-symbols");
    row().h(TOOLBAR_H).px(16.0).gap(16.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(filter).child(scope).child(group)
}

fn footer(t: &FieldsTable, c: &Colors) -> El {
    let count = t.rows.len();
    let line = format!("{count} {}", if count == 1 { "row" } else { "rows" });
    row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(line).font(ty::LABEL).color(c.ink_muted))
        .child(spacer())
        .child(Button::new("Close").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.close_fields_table()).build(&t.kit))
}

pub fn view(s: &State, t: &FieldsTable, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let room = h - FOOTER_H - HEADER_H;
    let mut layer = Vec::new();
    let title = row().h(HEADER_H).px(16.0).gap(8.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let body = col().grow(1.0).min_w(0.0).h(room).child(toolbar(t, c, &mut layer)).child(grid(s, t, c));
    let sheet = col()
        .key("fields-table")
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
        .child(row().h(room).child(controls(t, c).h(room)).child(body))
        .child(footer(t, c));
    el().key("fields-table-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_fields_table();
        })
        .center()
        .child(sheet)
        .children(layer)
}
