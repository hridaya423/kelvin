// Port of KiCad 10.0.8 pcbnew/pcb_fields_grid_table.cpp (the orientation cell is a GRID_CELL_COMBOBOX over 0, 90, -90 and 180
// degrees) and pcbnew/grid_layer_box_helpers.cpp (the layer cell is a read-only GRID_CELL_LAYER_SELECTOR over all layers).

use kelvin_engine::pcb::layer::Lset;
use kelvin_engine::settings::layer_id::layer_name;
use std::borrow::Cow;

use rune::{Color, Cursor, El, GrowthSpec, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, text};

use super::{FpFields, LAYER, ORIENTATION, cell_key, table};
use crate::shell::{LayerId, State};
use crate::theme::{radius, space, text as ty};

const WIDTH: f32 = 220.0;
pub const LIST: &str = "fpf-pick-list";
const VISIBLE_ROWS: f32 = 10.0;
const ORIENTATIONS: [&str; 4] = ["0", "90", "-90", "180"];

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: String,
    pub value: String,
    pub layer: Option<i32>,
}

pub struct Pick {
    pub row: usize,
    pub column: usize,
    pub index: Option<usize>,
    pub choices: Vec<Choice>,
}

pub fn layer_choices() -> Vec<Choice> {
    Lset(u128::MAX).ui_order().into_iter().map(|id| Choice { label: layer_name(id.0), value: layer_name(id.0), layer: Some(id.0) }).collect()
}

fn orientation_choices() -> Vec<Choice> {
    ORIENTATIONS.iter().map(|angle| Choice { label: format!("{angle}°"), value: (*angle).to_owned(), layer: None }).collect()
}

pub fn open(t: &FpFields, row: usize, column: usize) -> Option<Pick> {
    let choices = match column {
        LAYER => layer_choices(),
        ORIENTATION => orientation_choices(),
        _ => return None,
    };
    let current = &t.rows[row].cells[column];
    let index = choices.iter().position(|choice| choice.value == *current);
    Some(Pick { row, column, index, choices })
}

pub fn anchor(pick: &Pick) -> String {
    if pick.column == LAYER { cell_key(pick.row, pick.column) } else { super::view::EDIT.to_owned() }
}

pub fn step(s: &mut State, delta: isize, tx: &mut Tx) {
    let t = table(s);
    let Some(pick) = t.pick.as_mut() else { return };
    let last = pick.choices.len() as isize - 1;
    let at = pick.index.map_or(if delta > 0 { -1 } else { last + 1 }, |index| index as isize);
    let index = (at + delta).clamp(0, last) as usize;
    pick.index = Some(index);
    if pick.column == ORIENTATION {
        let mut edit = TextEdit::new(&pick.choices[index].value);
        edit.set_selection(0, edit.text.len());
        edit.focused = true;
        t.edit = edit;
    }
    tx.scroll_into_view_in(LIST, option_key(index));
}

pub fn accept(s: &mut State, tx: &mut Tx) {
    let Some(pick) = table(s).pick.as_ref() else { return };
    if let Some(index) = pick.index {
        s.fp_fields_choose(index, tx);
    }
}

pub fn keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Up => step(s, -1, tx),
        Key::Down => step(s, 1, tx),
        Key::Home => step(s, isize::MIN / 2, tx),
        Key::End => step(s, isize::MAX / 2, tx),
        Key::Enter => accept(s, tx),
        Key::Escape => s.fp_fields_cancel(tx),
        _ => return false,
    }
    true
}

pub fn option_key(index: usize) -> String {
    format!("fpf-pick-{index}")
}

fn option_row(s: &State, at: usize) -> El {
    let c = &s.theme.c;
    let Some(pick) = s.fp_fields.as_ref().and_then(|t| t.pick.as_ref()) else { return el() };
    let choice = &pick.choices[at];
    let swatch = choice.layer.map(|layer| el().size(12.0, 12.0).radius(radius::KEYCAP).fill(s.layer_color(LayerId(layer as u8))).border(0.5, c.edge));
    row().key(option_key(at))
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if pick.index == Some(at) { c.active } else { Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .role("option")
        .on_press_tx(move |s: &mut State, tx| s.fp_fields_choose(at, tx))
        .children(swatch)
        .child(text(choice.label.clone()).font(ty::LABEL).color(c.ink).truncate())
}

pub fn view(s: &State, t: &FpFields) -> Option<El> {
    let pick = t.pick.as_ref()?;
    let c = &s.theme.c;
    let rows = col().key(LIST).growth(GrowthSpec::default()).virtual_rows(pick.choices.len(), space::ROW_H, |_: &State, at| Cow::Owned(option_key(at)), option_row);
    let body = col().max_h(space::ROW_H * VISIBLE_ROWS).shrink().min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(rows);
    let popup = col()
        .key("fpf-pick")
        .w(WIDTH)
        .padding(radius::INSET)
        .fill(c.raised)
        .radius(radius::PANEL)
        .border(0.5, c.edge)
        .shadow(12.0, 32.0, c.shadow)
        .role("listbox")
        .min_h(0.0)
        .child(body)
        .anchored_fit(anchor(pick), rune::Side::Bottom, rune::Align::Start, 4.0);
    Some(if pick.column == LAYER {
        popup.focusable(true).autofocus().on_key(keys).modal_tx(true, |s: &mut State, tx| s.fp_fields_cancel(tx))
    } else {
        popup
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layer_list_holds_every_layer_once_front_copper_first() {
        let choices = layer_choices();
        let names: Vec<&str> = choices.iter().map(|choice| choice.label.as_str()).collect();
        assert_eq!(names[0], "F.Cu");
        for expected in ["B.Cu", "In1.Cu", "In30.Cu", "F.Fab", "B.Courtyard", "Edge.Cuts", "Margin", "User.Drawings", "User.1", "User.9"] {
            assert!(names.contains(&expected), "{expected} is in the list: {names:?}");
        }
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), names.len(), "{names:?}");
        assert!(names.iter().all(|name| *name != "undefined" && !name.starts_with("Rescue")), "{names:?}");
    }

    #[test]
    fn the_orientation_list_is_the_four_angles_of_kicad() {
        let labels: Vec<String> = orientation_choices().into_iter().map(|choice| choice.label).collect();
        assert_eq!(labels, ["0°", "90°", "-90°", "180°"]);
    }
}
