// Port of KiCad 10.0.8 pcbnew/pcb_textbox.cpp (GetDrawPos, GetShownText) and common/eda_shape.cpp
// (GetCornersInSequence).

use crate::font::get_font;
use crate::font::strings::restore_escaped_markers;
use crate::geom::V2;

use super::board::Board;
use super::footprint::Footprint;
use super::shape::EdaShape;
use super::text::{HAlign, VAlign};
use super::text_polygons::resolved_text;
use super::textbox::TextBox;
use super::trigo::{euclidean_norm, rotate_point, EdaAngle, ANGLE_180, ANGLE_270, ANGLE_90};
use super::units::ki_round;

/// `EDA_SHAPE::GetCornersInSequence`.
pub fn corners_in_sequence(shape: &EdaShape, max_error: i32, angle: EdaAngle) -> [V2; 4] {
    let angle = angle.normalized();
    let bbox = shape.bounding_box(max_error);
    let (left, top, right, bottom) = (bbox.left(), bbox.top(), bbox.right(), bbox.bottom());
    if angle.0 == 0.0 {
        return [V2::new(left, top), V2::new(right, top), V2::new(right, bottom), V2::new(left, bottom)];
    } else if angle == ANGLE_90 {
        return [V2::new(left, bottom), V2::new(left, top), V2::new(right, top), V2::new(right, bottom)];
    } else if angle == ANGLE_180 {
        return [V2::new(right, bottom), V2::new(left, bottom), V2::new(left, top), V2::new(right, top)];
    } else if angle == ANGLE_270 {
        return [V2::new(right, top), V2::new(right, bottom), V2::new(left, bottom), V2::new(left, top)];
    }
    let mut corners: Vec<V2> = shape.poly.iter().flat_map(|polygon| polygon.first()).flat_map(|chain| chain.points.iter().copied()).collect();
    while corners.len() < 4 {
        let last = corners.last().copied().unwrap_or_default();
        corners.push(last + V2::new(10, 10));
    }
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (corners[0], corners[0], corners[0], corners[0]);
    for &corner in &corners {
        if corner.x < min_x.x {
            min_x = corner;
        }
        if corner.x > max_x.x {
            max_x = corner;
        }
        if corner.y < min_y.y {
            min_y = corner;
        }
        if corner.y > max_y.y {
            max_y = corner;
        }
    }
    if angle < ANGLE_90 {
        [min_x, min_y, max_x, max_y]
    } else if angle < ANGLE_180 {
        [max_y, min_x, min_y, max_x]
    } else if angle < ANGLE_270 {
        [max_x, max_y, min_x, min_y]
    } else {
        [min_y, max_x, max_y, min_x]
    }
}

fn mid(a: V2, b: V2) -> V2 {
    V2::new((a.x + b.x) / 2, (a.y + b.y) / 2)
}

/// `PCB_TEXTBOX::GetDrawPos( aIsFlipped )`.
pub fn textbox_draw_pos(board: &Board, textbox: &TextBox, is_flipped: bool) -> V2 {
    let text = &textbox.text;
    let corners = corners_in_sequence(&textbox.shape, board.design.max_error, text.angle);
    let mut h_align = text.h_align;
    if text.mirrored != is_flipped {
        h_align = match h_align {
            HAlign::Left => HAlign::Right,
            HAlign::Center => HAlign::Center,
            HAlign::Right => HAlign::Left,
        };
    }
    let center = V2::new(
        (corners[0].x + corners[1].x + corners[2].x + corners[3].x) / 4,
        (corners[0].y + corners[1].y + corners[2].y + corners[3].y) / 4,
    );
    let anchor = match (h_align, text.v_align) {
        (HAlign::Left, VAlign::Top) => corners[0],
        (HAlign::Center, VAlign::Top) => mid(corners[0], corners[1]),
        (HAlign::Right, VAlign::Top) => corners[1],
        (HAlign::Left, VAlign::Center) => mid(corners[0], corners[3]),
        (HAlign::Center, VAlign::Center) => center,
        (HAlign::Right, VAlign::Center) => mid(corners[1], corners[2]),
        (HAlign::Left, VAlign::Bottom) => corners[3],
        (HAlign::Center, VAlign::Bottom) => mid(corners[3], corners[2]),
        (HAlign::Right, VAlign::Bottom) => corners[2],
    };
    let mut offset = V2::default();
    match h_align {
        HAlign::Left => offset.x = textbox.margin_left,
        HAlign::Right => offset.x = -textbox.margin_right,
        HAlign::Center => {}
    }
    match text.v_align {
        VAlign::Top => offset.y = textbox.margin_top,
        VAlign::Bottom => offset.y = -textbox.margin_bottom,
        VAlign::Center => {}
    }
    anchor + rotate_point(offset, text.angle)
}

/// `PCB_TEXTBOX::GetShownText( true, aDepth )`: the resolved text, broken into lines that fit the box.
pub fn textbox_shown_text(board: &Board, footprint: Option<&Footprint>, textbox: &TextBox, depth: i32) -> String {
    let resolved = resolved_text(board, footprint, textbox.layer, &textbox.text.text, depth, &|_| false);
    wrapped_text(board, textbox, &resolved, textbox.text.stroke_width)
}

/// The line breaking that ends `PCB_TEXTBOX::GetShownText` and `PCB_TABLECELL::GetShownText`.
pub fn wrapped_text(board: &Board, textbox: &TextBox, resolved: &str, pen_width: i32) -> String {
    let text = &textbox.text;
    let corners = corners_in_sequence(&textbox.shape, board.design.max_error, text.angle);
    let side = corners[1] - corners[0];
    let mut col_width = ki_round(euclidean_norm(side.x as f64, side.y as f64));
    if text.angle.0 == 0.0 || text.angle.0 == 180.0 {
        col_width -= textbox.margin_left + textbox.margin_right;
    } else {
        col_width -= textbox.margin_top + textbox.margin_bottom;
    }
    let font = get_font(&text.font_name, text.bold, text.italic, &[]);
    let broken = font.linebreak_text(resolved, col_width, text.size, pen_width, text.bold, text.italic);
    restore_escaped_markers(&broken)
}
