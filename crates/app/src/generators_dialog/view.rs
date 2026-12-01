// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_generators_base.cpp in Kelvin's look: the notebook of pages, the data view of each page and the three rebuild buttons.

use rune::{Color, Cursor, El, ScrollSpec, TextStyle, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize};

use super::{GeneratorsDialog, TITLE, Table};
use crate::shell::State;
use crate::shell::chrome::group_label;
use crate::shell::palette::form::chip;
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 560.0;
const ROW_H: f32 = 28.0;
const NET_W: f32 = 200.0;

fn cell(label: String, width: Option<f32>, ink: Color, font: TextStyle) -> El {
    let cell = text(label).font(font).color(ink).truncate().min_w(0.0);
    match width {
        Some(width) => cell.w(width),
        None => cell.grow(1.0),
    }
}

fn header(c: &Colors) -> El {
    row().h(ROW_H).px(12.0).gap(8.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(cell("Net".to_owned(), Some(NET_W), c.ink_muted, ty::LABEL)).child(cell("Tuning".to_owned(), None, c.ink_muted, ty::LABEL))
}

fn line(c: &Colors, panel: &GeneratorsDialog, row_of: &super::Row) -> El {
    let on = panel.selected.contains(&row_of.id);
    let id = row_of.id;
    row().key(format!("generators-row-{id}"))
        .h(ROW_H)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("option")
        .checked(on)
        .label(format!("{} {}", row_of.net, row_of.tuning))
        .child(cell(row_of.net.clone(), Some(NET_W), c.ink, ty::LABEL))
        .child(cell(row_of.tuning.clone(), None, c.ink, ty::LABEL))
        .on_press_tx(move |s: &mut State, tx| {
            let mods = tx.mods();
            s.generators_row(id, mods.shift || mods.ctrl || mods.cmd);
        })
}

fn page(c: &Colors, panel: &GeneratorsDialog, table: &Table) -> El {
    let rows = table.rows.iter().map(|row_of| line(c, panel, row_of));
    col().child(header(c)).child(col().key("generators-rows").gap(1.0).max_h(280.0).scroll(ScrollSpec { stick_bottom: false }).children(rows))
}

pub fn view(s: &State, panel: &GeneratorsDialog, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let tables = s.generators_tables();
    let current = s.generators_current_page();
    let tabs = tables.iter().map(|table| {
        let name = table.name.clone();
        let on = current.as_deref() == Some(name.as_str());
        chip(format!("generators-page-{name}"), format!("{} ({})", table.name, table.rows.len()), on, c).on_press(move |s: &mut State| s.generators_page(&name))
    });
    let body = tables.iter().find(|table| current.as_deref() == Some(table.name.as_str())).map(|table| page(c, panel, table));
    let button = |label: &'static str, key: &'static str, press: fn(&mut State), variant: ButtonVariant| Button::new(label).variant(variant).control_size(ControlSize::Regular).on_press(press).build(&panel.kit).key(key);
    let actions = row()
        .px(space::ROW_PAD)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(button("Rebuild selected", "generators-rebuild-selected", State::generators_rebuild_selected, ButtonVariant::Neutral))
        .child(button("Rebuild this type", "generators-rebuild-type", State::generators_rebuild_type, ButtonVariant::Neutral))
        .child(button("Rebuild all", "generators-rebuild-all", State::generators_rebuild_all, ButtonVariant::Submit))
        .child(spacer())
        .child(button("Close", "generators-close", State::close_generators_dialog, ButtonVariant::Neutral));
    let sheet = col()
        .key("generators-dialog")
        .w(WIDTH.min(window[0] - 2.0 * space::EDGE))
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(row().h(44.0).px(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)))
        .child(group_label(c, "Generator types"))
        .child(row().role("tablist").label("Generator types").gap(6.0).px(space::ROW_PAD).pb(8.0).flex_wrap().children(tabs))
        .children(body)
        .child(actions);
    el().key("generators-dialog-anchor").pin(Some(16.0), None, None, Some(48.0)).child(sheet)
}
