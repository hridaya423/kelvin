// Port of KiCad 10.0.8 the GetPosition, Move, Rotate, MirrorHorizontally and MirrorVertically methods of the items of
// a library symbol: eeschema/sch_shape.cpp, sch_text.cpp (LAYER_DEVICE, with NormalizeJustification), sch_textbox.cpp,
// sch_field.cpp, sch_pin.cpp, and common/tool/selection.cpp (SELECTION::GetCenter).

use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::geom::shape::FlipDirection;
use crate::geom::util::ki_round;
use crate::sch::bounding_box::{field_bbox, lib_pin_bbox, shape_bbox, text_bbox, text_box, text_box_bbox};
use crate::sch::common::{EdaText, HAlign, VAlign};
use crate::sch::field::Field;
use crate::sch::lib_symbol::{LibItem, LibSymbol};
use crate::sch::screen::SchItem;
use crate::sch::symbol::Transform;
use crate::sch::symbol_editor::pins;
use crate::sch::transform::{field_rotate, shape_mirror, shape_rotate, text_box_mirror, text_box_rotate, text_rotate};

use super::super::sch_item;

/// `SCH_ITEM::GetPosition` of a draw item.
pub(super) fn position(item: &LibItem) -> V2 {
    match item {
        LibItem::Shape(shape) => sch_item::position(&SchItem::Shape(shape.clone())).unwrap_or(V2::ZERO),
        LibItem::Text(text) => text.text.pos,
        LibItem::TextBox(text_box) => text_box.start,
        LibItem::Pin(pin) => pin.position,
    }
}

/// `SCH_ITEM::Move`.
pub(super) fn move_by(item: &mut LibItem, delta: V2) {
    match item {
        LibItem::Shape(shape) => {
            let mut wrapped = SchItem::Shape(shape.clone());
            sch_item::move_item(&mut wrapped, delta);
            if let SchItem::Shape(moved) = wrapped {
                *shape = moved;
            }
        }
        LibItem::Text(text) => text.text.pos += delta,
        LibItem::TextBox(text_box) => sch_item::move_text_box(text_box, delta),
        LibItem::Pin(pin) => pin.position += delta,
    }
}

/// `SCH_ITEM::SetPosition`: a move by the offset from the item's position.
pub(super) fn set_position(item: &mut LibItem, at: V2) {
    let delta = at - position(item);
    move_by(item, delta);
}

pub(super) fn rotate(item: &mut LibItem, centre: V2, ccw: bool) {
    match item {
        LibItem::Shape(shape) => shape_rotate(shape, centre, ccw),
        LibItem::Text(text) => text_rotate(&mut text.text, centre, ccw),
        LibItem::TextBox(text_box) => text_box_rotate(text_box, centre, ccw),
        LibItem::Pin(pin) => pins::rotate(pin, centre, ccw),
    }
}

pub(super) fn mirror(item: &mut LibItem, centre: i32, direction: FlipDirection) {
    match item {
        LibItem::Shape(shape) => shape_mirror(shape, centre, direction),
        LibItem::Text(text) => device_text_mirror(&mut text.text, centre, direction),
        LibItem::TextBox(text_box) => text_box_mirror(text_box, centre, direction),
        LibItem::Pin(pin) => pins::mirror(pin, centre, direction),
    }
}

/// `SCH_FIELD::Rotate` of a field of a library symbol.
pub(super) fn field_rotate_in_library(field: &mut Field, centre: V2, ccw: bool) {
    field_rotate(field, centre, ccw);
}

/// `SCH_FIELD::MirrorHorizontally` and `MirrorVertically`: only the position moves.
pub(super) fn field_mirror(field: &mut Field, centre: i32, direction: FlipDirection) {
    let pos = &mut field.text.pos;
    match direction {
        FlipDirection::LeftRight => pos.x = -(pos.x - centre) + centre,
        FlipDirection::TopBottom => pos.y = -(pos.y - centre) + centre,
    }
}

fn is_horizontal(degrees: f64) -> bool {
    degrees == 0.0 || degrees == 180.0
}

/// `SCH_TEXT::NormalizeJustification`: the shift between the anchor and the centre of the text box.
fn normalize_justification(text: &mut EdaText, inverse: bool) {
    if text.h_align == HAlign::Center && text.v_align == VAlign::Center {
        return;
    }
    let bbox = text_box(text, &text.text);
    let (width, height) = (bbox.width() as i32, bbox.height() as i32);
    let mut delta = V2::ZERO;
    if is_horizontal(text.angle) {
        delta.x = match text.h_align {
            HAlign::Left => width / 2,
            HAlign::Right => -width / 2,
            HAlign::Center => 0,
        };
        delta.y = match text.v_align {
            VAlign::Top => -height / 2,
            VAlign::Bottom => height / 2,
            VAlign::Center => 0,
        };
    } else {
        delta.y = match text.h_align {
            HAlign::Left => width / 2,
            HAlign::Right => -width / 2,
            HAlign::Center => 0,
        };
        delta.x = match text.v_align {
            VAlign::Top => height / 2,
            VAlign::Bottom => -height / 2,
            VAlign::Center => 0,
        };
    }
    if inverse {
        text.pos -= delta;
    } else {
        text.pos += delta;
    }
}

fn flip_h(text: &mut EdaText) {
    text.h_align = match text.h_align {
        HAlign::Left => HAlign::Right,
        HAlign::Right => HAlign::Left,
        HAlign::Center => HAlign::Center,
    };
}

fn flip_v(text: &mut EdaText) {
    text.v_align = match text.v_align {
        VAlign::Top => VAlign::Bottom,
        VAlign::Bottom => VAlign::Top,
        VAlign::Center => VAlign::Center,
    };
}

/// `SCH_TEXT::MirrorHorizontally` and `MirrorVertically` on `LAYER_DEVICE`.
fn device_text_mirror(text: &mut EdaText, centre: i32, direction: FlipDirection) {
    normalize_justification(text, false);
    let horizontal = is_horizontal(text.angle);
    match direction {
        FlipDirection::LeftRight => {
            if horizontal { flip_h(text) } else { flip_v(text) }
            text.pos.x = -(text.pos.x - centre) + centre;
        }
        FlipDirection::TopBottom => {
            if horizontal { flip_v(text) } else { flip_h(text) }
            text.pos.y = -(text.pos.y - centre) + centre;
        }
    }
    normalize_justification(text, true);
}

/// `GetBoundingBox` of a draw item of the symbol.
pub(super) fn bbox(item: &LibItem, symbol: &LibSymbol) -> Box2I {
    let max_error = crate::sch::bounding_box::DrawingSettings::default().max_error;
    match item {
        LibItem::Shape(shape) => shape_bbox(shape, max_error),
        LibItem::Text(text) => text_bbox(&text.text, &text.text.text),
        LibItem::TextBox(text_box) => text_box_bbox(text_box, max_error),
        LibItem::Pin(pin) => lib_pin_bbox(pin, symbol, true),
    }
}

pub(super) fn field_box(field: &Field) -> Box2I {
    field_bbox(field, &field.text.text, field.text.pos, V2::ZERO, &Transform::IDENTITY)
}

/// `SELECTION::GetCenter`: the mean position when every item is a text, else the centre of the box of the others.
pub(super) fn selection_center(symbol: &LibSymbol, items: &[usize], fields: &[usize]) -> V2 {
    let only_text = fields.is_empty() && items.iter().all(|&index| matches!(symbol.items[index], LibItem::Text(_)));
    if only_text {
        let (mut x, mut y) = (0i64, 0i64);
        for &index in items {
            let at = position(&symbol.items[index]);
            x += i64::from(at.x);
            y += i64::from(at.y);
        }
        let count = items.len().max(1) as f64;
        return V2::new(ki_round(x as f64 / count), ki_round(y as f64 / count));
    }
    let mut bbox = Box2I::default();
    for &index in items.iter().filter(|&&index| !matches!(symbol.items[index], LibItem::Text(_))) {
        bbox.merge(&self::bbox(&symbol.items[index], symbol));
    }
    for &index in fields {
        bbox.merge(&field_box(&symbol.fields[index]));
    }
    bbox.center()
}
