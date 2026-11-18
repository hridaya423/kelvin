// Port of KiCad 10.0.8 pcbnew/plot_brditems_plotter.cpp (the PCB_TABLE_T cases of PlotBoardGraphicItem and
// PlotFootprintGraphicItems, PlotTableBorders) with pcbnew/pcb_table.cpp (DrawBorders).

use crate::geom::shape::Shape as GeomShape;
use crate::geom::shape_segment::ShapeSegment;
use crate::geom::V2;
use crate::pcb::shape::{LineStyle, Stroke};
use crate::pcb::table::Table;
use crate::plot::gerber_metadata::{GbrMetadata, GBR_NETINFO_CMP};
use crate::plot::plotter::PlotTextMode;

use super::brditems::{metadata, BrdItemsPlotter};
use super::brditems_textbox::corners_in_sequence;
use super::stroke::stroke;

/// `PCB_TABLE::DrawBorders`.
fn draw_borders(table: &Table, max_error: i32, callback: &mut dyn FnMut(V2, V2, &Stroke)) {
    let col_count = table.col_count as usize;
    let row_count = table.row_count();
    let cell = |row: usize, col: usize| &table.cells[row * col_count + col];
    let corners = |row: usize, col: usize| {
        let textbox = &cell(row, col).textbox;
        corners_in_sequence(&textbox.shape, textbox.text.angle, max_error)
    };
    let top_left = corners(0, 0);
    let bottom_left = corners(row_count - 1, 0);
    let top_right = corners(0, col_count - 1);
    let bottom_right = corners(row_count - 1, col_count - 1);
    for col in 0..col_count - 1 {
        for row in 0..row_count {
            let stroke = if row == 0 && table.stroke_header_separator {
                &table.border_stroke
            } else if table.stroke_columns {
                &table.separators_stroke
            } else {
                continue;
            };
            let span = cell(row, col).col_span;
            if span == 0 || col as i32 + span == col_count as i32 {
                continue;
            }
            let cell_corners = corners(row, col);
            callback(cell_corners[1], cell_corners[2], stroke);
        }
    }
    for row in 0..row_count - 1 {
        let stroke = if row == 0 && table.stroke_header_separator {
            &table.border_stroke
        } else if table.stroke_rows {
            &table.separators_stroke
        } else {
            continue;
        };
        for col in 0..col_count {
            let span = cell(row, col).row_span;
            if span == 0 || row as i32 + span == row_count as i32 {
                continue;
            }
            let cell_corners = corners(row, col);
            callback(cell_corners[2], cell_corners[3], stroke);
        }
    }
    if table.stroke_external && table.border_stroke.width >= 0 {
        callback(top_left[0], top_right[1], &table.border_stroke);
        callback(top_right[1], bottom_right[2], &table.border_stroke);
        callback(bottom_right[2], bottom_left[3], &table.border_stroke);
        callback(bottom_left[3], top_left[0], &table.border_stroke);
    }
}

impl BrdItemsPlotter<'_> {
    /// The `PCB_TABLE_T` case: the text of each cell, then the borders.
    pub fn plot_table(&mut self, table: &Table, footprint: Option<usize>) {
        self.out.p().set_text_mode(PlotTextMode::Stroke);
        for cell in &table.cells {
            self.plot_textbox_text(&cell.textbox, footprint);
        }
        self.plot_table_borders(table, footprint);
        self.out.p().set_text_mode(self.opts.text_mode);
    }

    /// `PlotTableBorders`.
    fn plot_table_borders(&mut self, table: &Table, footprint: Option<usize>) {
        if !self.layer_mask.contains(table.layer) {
            return;
        }
        let board = self.board;
        let mut gbr_metadata = GbrMetadata::default();
        if let Some(index) = footprint {
            gbr_metadata.set_cmp_reference(board.footprints[index].reference());
            gbr_metadata.set_net_attrib_type(GBR_NETINFO_CMP);
        }
        let md = metadata(self.format, &gbr_metadata);
        let settings = self.out.p().render_settings().clone();
        let out = &mut *self.out;
        draw_borders(table, board.design.max_error, &mut |a, b, line| {
            let width = line.width;
            if matches!(line.style, LineStyle::Default | LineStyle::Solid) {
                out.p().thick_segment(a, b, width, md);
            } else {
                let segment = GeomShape::Segment(ShapeSegment::new(a, b, 0));
                stroke(&segment, line.style, width, &settings, &mut |p, q| out.p().thick_segment(p, q, width, md));
            }
        });
    }
}
