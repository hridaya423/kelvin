// Port of KiCad 10.0.8 pcbnew/plot_brditems_plotter.cpp (the PCB_TEXTBOX_T cases of PlotBoardGraphicItem and
// PlotFootprintGraphicItems) with pcbnew/pcb_textbox.cpp (GetDrawPos, GetShownText) and common/eda_shape.cpp
// (GetCornersInSequence).

use crate::geom::V2;
use crate::pcb::board_bbox::shape_bbox;
use crate::pcb::footprint::Footprint;
use crate::pcb::shape::{EdaShape, Shape};
use crate::pcb::text::{HAlign, Text, VAlign};
use crate::pcb::text_polygons::shown_text;
use crate::pcb::textbox::TextBox;
use crate::pcb::trigo::{rotate_point, EdaAngle, ANGLE_0, ANGLE_180, ANGLE_270, ANGLE_90};
use crate::plot::plotter::PlotTextMode;

use super::brditems::BrdItemsPlotter;
use super::brditems_text::draw_font;

/// `EDA_SHAPE::GetCornersInSequence` for a cardinal angle.
pub(super) fn corners_in_sequence(shape: &EdaShape, angle: EdaAngle, max_error: i32) -> [V2; 4] {
    let angle = angle.normalized();
    let mut bbox = shape_bbox(shape, max_error);
    bbox.normalize();
    let (left, top, right, bottom) = (bbox.left(), bbox.top(), bbox.right(), bbox.bottom());
    if angle == ANGLE_0 {
        [V2::new(left, top), V2::new(right, top), V2::new(right, bottom), V2::new(left, bottom)]
    } else if angle == ANGLE_90 {
        [V2::new(left, bottom), V2::new(left, top), V2::new(right, top), V2::new(right, bottom)]
    } else if angle == ANGLE_180 {
        [V2::new(right, bottom), V2::new(left, bottom), V2::new(left, top), V2::new(right, top)]
    } else if angle == ANGLE_270 {
        [V2::new(right, top), V2::new(right, bottom), V2::new(left, bottom), V2::new(left, top)]
    } else {
        todo!("GetCornersInSequence for a text box at a non-cardinal angle")
    }
}

fn midpoint(a: V2, b: V2) -> V2 {
    V2::new((a.x + b.x) / 2, (a.y + b.y) / 2)
}

/// `PCB_TEXTBOX::GetDrawPos( false )`.
fn textbox_draw_pos(textbox: &TextBox, max_error: i32) -> V2 {
    let text = &textbox.text;
    let corners = corners_in_sequence(&textbox.shape, text.angle, max_error);
    let mut horizontal = text.h_align;
    if text.mirrored {
        horizontal = match horizontal {
            HAlign::Left => HAlign::Right,
            HAlign::Center => HAlign::Center,
            HAlign::Right => HAlign::Left,
        };
    }
    let mid_top = midpoint(corners[0], corners[1]);
    let mid_bottom = midpoint(corners[3], corners[2]);
    let mid_left = midpoint(corners[0], corners[3]);
    let mid_right = midpoint(corners[1], corners[2]);
    let center = V2::new(
        (corners[0].x + corners[1].x + corners[2].x + corners[3].x) / 4,
        (corners[0].y + corners[1].y + corners[2].y + corners[3].y) / 4,
    );
    let text_anchor = match (horizontal, text.v_align) {
        (HAlign::Left, VAlign::Top) => corners[0],
        (HAlign::Center, VAlign::Top) => mid_top,
        (HAlign::Right, VAlign::Top) => corners[1],
        (HAlign::Left, VAlign::Center) => mid_left,
        (HAlign::Center, VAlign::Center) => center,
        (HAlign::Right, VAlign::Center) => mid_right,
        (HAlign::Left, VAlign::Bottom) => corners[3],
        (HAlign::Center, VAlign::Bottom) => mid_bottom,
        (HAlign::Right, VAlign::Bottom) => corners[2],
    };
    let mut offset = V2::default();
    match horizontal {
        HAlign::Left => offset.x = textbox.margin_left,
        HAlign::Right => offset.x = -textbox.margin_right,
        HAlign::Center => {}
    }
    match text.v_align {
        VAlign::Top => offset.y = textbox.margin_top,
        VAlign::Bottom => offset.y = -textbox.margin_bottom,
        VAlign::Center => {}
    }
    text_anchor + rotate_point(offset, text.angle)
}

impl BrdItemsPlotter<'_> {
    /// The `PCB_TEXTBOX_T` case: the text, then the border when it is enabled.
    pub fn plot_textbox(&mut self, textbox: &TextBox, footprint: Option<usize>) {
        self.out.p().set_text_mode(PlotTextMode::Stroke);
        self.plot_textbox_text(textbox, footprint);
        if textbox.border_enabled {
            let mut shape = Shape::new(textbox.shape.shape);
            shape.base = textbox.shape.clone();
            shape.layer = textbox.layer;
            self.plot_shape(&shape, footprint);
        }
        self.out.p().set_text_mode(self.opts.text_mode);
    }

    /// `PlotText` of a text box or a table cell.
    pub(super) fn plot_textbox_text(&mut self, textbox: &TextBox, footprint: Option<usize>) {
        let board = self.board;
        let max_error = board.design.max_error;
        if textbox.knockout {
            todo!("PlotText of a knockout text box needs PCB_TEXTBOX::TransformTextToPolySet");
        }
        let mut text = Text { base: textbox.text.clone(), layer: textbox.layer, knockout: false, locked: textbox.locked, uuid: textbox.uuid };
        text.base.pos = textbox_draw_pos(textbox, max_error);
        text.base.multiline = true;
        let shown = textbox_shown_text(textbox, board, footprint.map(|index| &board.footprints[index]), &text, max_error);
        self.plot_shown_text(&text, &shown, textbox.text.angle, false, textbox.layer, false, false);
    }
}

/// `PCB_TEXTBOX::GetShownText( true )`: the resolved text, broken into lines that fit the box between its margins.
fn textbox_shown_text(textbox: &TextBox, board: &crate::pcb::board::Board, footprint: Option<&Footprint>, text: &Text, max_error: i32) -> String {
    let eda = &textbox.text;
    let shown = shown_text(board, footprint, text, 0);
    let corners = corners_in_sequence(&textbox.shape, eda.angle, max_error);
    let mut col_width = (corners[1] - corners[0]).euclidean_norm();
    if eda.angle == ANGLE_0 || eda.angle == ANGLE_180 {
        col_width -= textbox.margin_left + textbox.margin_right;
    } else {
        col_width -= textbox.margin_top + textbox.margin_bottom;
    }
    draw_font(eda).linebreak_text(&shown, col_width, eda.size, eda.stroke_width, eda.bold, eda.italic)
}
