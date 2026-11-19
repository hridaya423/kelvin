// Port of KiCad 10.0.8 common/hash_eda.cpp (hash_fp_item). Each function returns the values that KiCad combines
// into the hash, in order, as a key: two items get equal keys exactly when KiCad gives them equal hashes, hash
// collisions aside.

use std::fmt::Write;

use crate::geom::shape::ErrorLoc;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::layer::{Lset, PcbLayerId, F_CU};
use crate::pcb::pad::{Pad, PadAttrib};
use crate::pcb::padstack::PadShape;
use crate::pcb::shape::{poly_set_vertices, Shape, ShapeType};
use crate::pcb::text::{EdaText, Text};
use crate::pcb::textbox::TextBox;
use crate::pcb::track::Via;
use crate::pcb::trigo::rotate_point;

pub const HASH_POS: i32 = 0x01;
pub const REL_COORD: i32 = 0x02;
pub const HASH_ROT: i32 = 0x08;
pub const HASH_LAYER: i32 = 0x10;

fn angle_key(degrees: f64) -> u64 {
    if degrees == 0.0 { 0 } else { degrees.to_bits() }
}

fn fp_relative(footprint: Option<&Footprint>, point: V2, flags: i32) -> V2 {
    match footprint {
        Some(footprint) if flags & REL_COORD != 0 => rotate_point(point - footprint.pos, -footprint.orient),
        _ => point,
    }
}

fn board_item(key: &mut String, layers: Lset, flags: i32) {
    if flags & HASH_LAYER != 0 {
        let _ = write!(key, " layers {}", layers.0);
    }
}

/// `hash_fp_item` of a `PCB_SHAPE`.
pub fn shape_key(shape: &Shape, footprint: Option<&Footprint>, flags: i32) -> String {
    let base = &shape.base;
    let mut key = String::from("shape");
    board_item(&mut key, shape.layer_set(), flags);
    let _ = write!(key, " {:?} {} {:?} {:?}", base.shape, base.width(), base.fill, base.stroke.style);
    if matches!(base.shape, ShapeType::Arc | ShapeType::Circle) {
        let _ = write!(key, " {}", base.radius());
    }
    if flags & HASH_POS != 0 {
        let mut points = vec![base.start, base.end];
        match base.shape {
            ShapeType::Circle => points.push(base.start),
            ShapeType::Arc => points.push(base.arc_mid()),
            ShapeType::Poly => points.extend(poly_set_vertices(&base.poly)),
            ShapeType::Bezier => points.extend([base.bezier_c1, base.bezier_c2]),
            _ => {}
        }
        let mut points: Vec<V2> = points.into_iter().map(|p| fp_relative(footprint, p, flags)).collect();
        if points[0].x > points[1].x || points[0].y > points[1].y {
            points.swap(0, 1);
        }
        for p in points {
            let _ = write!(key, " {},{}", p.x, p.y);
        }
    }
    key
}

fn eda_text_fields(key: &mut String, text: &EdaText) {
    let _ = write!(
        key,
        " {:?} {} {} {} {} {} {} {}",
        text.text, text.italic, text.bold, text.mirrored, text.size.x, text.size.y, text.h_align as i32, text.v_align as i32
    );
}

/// `hash_fp_item` of a `PCB_TEXT`, or of a `PCB_FIELD` other than the reference and the value.
pub fn text_key(text: &Text, footprint: Option<&Footprint>, flags: i32) -> String {
    let base = &text.base;
    let mut key = String::from("text");
    board_item(&mut key, Lset::of(&[text.layer]), flags);
    eda_text_fields(&mut key, base);
    if flags & HASH_POS != 0 {
        let pos = fp_relative(footprint, base.pos, flags);
        let _ = write!(key, " {},{}", pos.x, pos.y);
    }
    if flags & HASH_ROT != 0 {
        let _ = write!(key, " {}", angle_key(base.angle.degrees()));
    }
    key
}

/// `hash_fp_item` of a `PCB_TEXTBOX`.
pub fn textbox_key(textbox: &TextBox, footprint: Option<&Footprint>, flags: i32) -> String {
    let text = &textbox.text;
    let mut key = String::from("textbox");
    board_item(&mut key, Lset::of(&[textbox.layer]), flags);
    eda_text_fields(&mut key, text);
    if flags & HASH_ROT != 0 {
        let _ = write!(key, " {}", angle_key(text.angle.degrees()));
    }
    let _ = write!(key, " {:?} {} {:?}", textbox.shape.shape, textbox.shape.stroke.width, textbox.shape.stroke.style);
    if flags & HASH_POS != 0 {
        let (start, end) = (fp_relative(footprint, textbox.shape.start, flags), fp_relative(footprint, textbox.shape.end, flags));
        let _ = write!(key, " {},{} {},{}", start.x, start.y, end.x, end.y);
    }
    key
}

/// `hash_fp_item` of a footprint graphic: `"0"` for the kinds that KiCad does not hash.
pub fn drawing_key(drawing: &Drawing, footprint: Option<&Footprint>, flags: i32) -> String {
    match drawing {
        Drawing::Shape(shape) => shape_key(shape, footprint, flags),
        Drawing::Text(text) => text_key(text, footprint, flags),
        Drawing::TextBox(textbox) => textbox_key(textbox, footprint, flags),
        Drawing::Barcode(barcode) => {
            let mut key = String::from("barcode");
            board_item(&mut key, Lset::of(&[barcode.layer]), flags);
            let _ = write!(
                key,
                " {} {} {:?} {:?} {:?} {} {:?} {} {:?}",
                barcode.width,
                barcode.height,
                barcode.pos,
                barcode.margin,
                barcode.text,
                barcode.text_size,
                barcode.kind,
                angle_key(barcode.angle.degrees()),
                barcode.error_correction
            );
            key
        }
        Drawing::Table(table) => {
            let mut key = String::from("table");
            board_item(&mut key, Lset::of(&[table.layer]), flags);
            let _ = write!(
                key,
                " {} {} {} {} {:?} {:?}",
                table.stroke_external, table.stroke_header_separator, table.stroke_columns, table.stroke_rows, table.separators_stroke, table.border_stroke
            );
            key
        }
        Drawing::Dimension(_) | Drawing::Target(_) | Drawing::ReferenceImage(_) => "0".into(),
    }
}

/// `hash_fp_item` of a `PAD`. `flash_layer` answers `PAD::FlashLayer` for the pad.
pub fn pad_key(board: &Board, pad: &Pad, footprint: Option<&Footprint>, flags: i32, flash_layer: impl Fn(PcbLayerId) -> bool) -> String {
    let mut key = format!("pad {:?}", pad.attribute);
    let all_layers_shape = pad.shape(F_CU);
    for layer in pad.padstack.unique_layers() {
        let props = &pad.padstack.copper_layer(layer).shape;
        let _ = write!(key, " {:?} {:?} {:?}", props.shape, props.size, props.offset);
        match all_layers_shape {
            PadShape::ChamferedRect => {
                let _ = write!(key, " {} {}", props.chamfered_rect_positions, angle_key(props.chamfered_rect_ratio));
            }
            PadShape::RoundRect => {
                let _ = write!(key, " {}", pad.padstack.round_rect_radius(layer));
            }
            PadShape::Trapezoid => {
                let _ = write!(key, " {:?}", props.trapezoid_delta_size);
            }
            PadShape::Custom => {
                let max_error = board.design.max_error;
                let mut poly = ShapePolySet::new();
                pad.transform_shape_to_polygon(&mut poly, layer, 0, max_error, ErrorLoc::Inside, max_error);
                for chain in poly.cpolygons().iter().flatten() {
                    for p in chain.cpoints() {
                        let _ = write!(key, " {},{}", p.x - pad.pos.x, p.y - pad.pos.y);
                    }
                }
            }
            _ => {}
        }
    }
    if matches!(pad.attribute, PadAttrib::Pth | PadAttrib::Npth) {
        let drill = &pad.padstack.drill;
        let _ = write!(key, " drill {:?} {:?}", drill.size, drill.shape);
        for layer in pad.padstack.layer_set.seq() {
            let _ = write!(key, " {}", flash_layer(layer));
        }
    }
    board_item(&mut key, pad.padstack.layer_set, flags);
    if flags & HASH_POS != 0 {
        let pos = fp_relative(footprint, pad.pos, flags);
        let _ = write!(key, " {},{}", pos.x, pos.y);
    }
    if flags & HASH_ROT != 0 {
        let _ = write!(key, " {}", angle_key(pad.padstack.orientation.degrees()));
    }
    key
}

/// `hash_fp_item` of a `PCB_VIA`. `flash_layer` answers `PCB_VIA::FlashLayer` for the via.
pub fn via_key(board: &Board, via: &Via, flash_layer: impl Fn(PcbLayerId) -> bool) -> String {
    let mut key = format!("via {} {} {}", via.drill_value(&board.legacy, board.net_name(via.net)), via.top_layer().0, via.bottom_layer().0);
    for layer in via.board_layer_set(board).seq() {
        let _ = write!(key, " {} {}", via.width(layer), flash_layer(layer));
    }
    key
}

/// The hashes of a footprint's graphics and pads, sorted. `pad_flash` answers `PAD::FlashLayer` for the pad with
/// the given index.
pub fn footprint_item_keys(
    board: &Board,
    footprint: &Footprint,
    flags: i32,
    pad_flash: impl Fn(usize, PcbLayerId) -> bool,
) -> Vec<String> {
    let mut keys: Vec<String> = footprint.drawings.iter().map(|drawing| drawing_key(drawing, Some(footprint), flags)).collect();
    keys.extend(footprint.pads.iter().enumerate().map(|(index, pad)| pad_key(board, pad, Some(footprint), flags, |layer| pad_flash(index, layer))));
    keys.sort();
    keys
}

/// `hash_fp_item` of a `FOOTPRINT`.
pub fn footprint_key(
    board: &Board,
    footprint: &Footprint,
    flags: i32,
    pad_flash: impl Fn(usize, PcbLayerId) -> bool,
) -> Vec<String> {
    let mut key = String::from("footprint");
    board_item(&mut key, Lset::of(&[footprint.layer]), flags);
    if flags & HASH_POS != 0 {
        let _ = write!(key, " {},{}", footprint.pos.x, footprint.pos.y);
    }
    if flags & HASH_ROT != 0 {
        let _ = write!(key, " {}", angle_key(footprint.orient.degrees()));
    }
    let mut keys = vec![key];
    keys.extend(footprint_item_keys(board, footprint, flags, pad_flash));
    keys
}
