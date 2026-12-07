// Port of KiCad 10.0.8 pcbnew/zone_manager/dialog_zone_manager.cpp (the list of the zones in priority order with the buttons to move a zone to the top, up, down and to the bottom).

use rune::{Cursor, El, col, el, row, text};

use super::form::{Form, Input, text_field};
use super::hotkeys::button;
use crate::dialogs::pcb::zone_manager::{self, Move};
use kelvin_app::canvas::CANVAS_MARK;

use crate::shell::{PREVIEW, State};
use crate::theme::{Colors, radius, text as ty};

const PREVIEW_H: f32 = 180.0;

const MOVES: [(&str, &str, Move); 4] = [("zone-move-top", "Top", Move::Top), ("zone-move-up", "Up", Move::Up), ("zone-move-down", "Down", Move::Down), ("zone-move-bottom", "Bottom", Move::Bottom)];

pub(super) fn toolbar(t: &crate::theme::Theme) -> El {
    let c = &t.c;
    col().gap(crate::theme::step::S1H).w_full()
        .child(text("Where zones overlap on a layer, the zone higher in the list wins: it is filled first and the zones below fill around it.").font(ty::LABEL).color(c.ink_muted).wrap().w_full())
        .child(row().gap(crate::theme::step::S1H).children(MOVES.iter().map(|(key, label, movement)| {
            let movement = *movement;
            button(key, label, false, &t.kit).on_press(move |s: &mut State| zone_manager::move_selected(s, movement))
        })))
}

pub(super) fn preview(c: &Colors) -> El {
    row().key("zone-preview").w_full().h(PREVIEW_H).radius(radius::ROW).border(0.5, c.edge).child(rune::effect(CANVAS_MARK + PREVIEW as u32).w_full().h_full())
}

pub(super) fn zone_row(s: &State, form: &Form, index: usize, c: &Colors) -> El {
    let field = &form.fields[index];
    let selected = form.cursor == Some(index);
    let id = field.source.as_ref().map(|source| source.value.clone()).unwrap_or_default();
    let facts = zone_manager::facts(s, &id);
    let (name, net, layers, place) = match &facts {
        Some(facts) => (
            facts.name.clone(),
            if facts.net.is_empty() { "no net".to_owned() } else { facts.net.clone() },
            facts.layers.clone(),
            format!("{:.1} mm\u{b2} at {:.1}, {:.1}", facts.area_mm2, facts.centre_mm.0, facts.centre_mm.1),
        ),
        None => (String::new(), String::new(), Vec::new(), String::new()),
    };
    let title = if name.is_empty() { text("(unnamed)").font(ty::LABEL).color(c.ink_muted) } else { text(name).font(ty::LABEL_STRONG).color(c.ink) };
    let swatches = row().gap(4.0).items_center().children(layers.iter().map(|(layer, color)| row().gap(4.0).items_center().child(el().size(10.0, 10.0).radius(radius::MARK).fill(*color).border(0.5, c.rule)).child(text(layer.clone()).font(ty::LABEL).color(c.ink))));
    let facts_col = col().gap(crate::theme::step::HALF).grow(1.0).min_w(0.0)
        .child(row().gap(8.0).items_center().child(title).child(text(net).font(ty::LABEL).color(c.ink)))
        .child(row().gap(crate::theme::step::S2H).items_center().child(swatches).child(text(place).font(ty::LABEL).color(c.ink_muted)));
    let number = match &field.input {
        Input::Text(edit) => text_field(field, index, edit, form.units, c).w(64.0),
        _ => el(),
    };
    row().key(format!("zone-row-{index}"))
        .gap(12.0)
        .items_center()
        .w_full()
        .px(8.0)
        .py(crate::theme::step::S1H)
        .radius(radius::ROW)
        .fill(if selected { c.active } else { rune::Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .role("row")
        .label(field.label.clone())
        .on_press(move |s: &mut State| zone_manager::select(s, index))
        .child(facts_col)
        .child(number)
}
