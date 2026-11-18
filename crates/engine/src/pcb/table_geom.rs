// Port of KiCad 10.0.8 pcbnew/pcb_table.cpp (DrawBorders) and pcbnew/pcb_tablecell.cpp (GetShownText, GetAddr).

use crate::geom::V2;

use super::board::Board;
use super::footprint::Footprint;
use super::shape::Stroke;
use super::table::Table;
use super::text_polygons::resolved_text;
use super::textbox_geom::{corners_in_sequence, wrapped_text};

/// `PCB_TABLECELL::GetShownText( true, aDepth )` of the cell at `index`.
pub fn cell_shown_text(board: &Board, footprint: Option<&Footprint>, table: &Table, index: usize, depth: i32) -> String {
    let columns = table.col_count.max(1) as usize;
    let (row, column) = (index / columns, index % columns);
    let textbox = &table.cells[index].textbox;
    let cell_resolver = |token: &mut String| -> bool {
        match token.as_str() {
            "ROW" => *token = (row + 1).to_string(),
            "COL" => *token = (column + 1).to_string(),
            "ADDR" => *token = format!("{}{}", char::from(b'A' + (column % 26) as u8), row + 1),
            _ => return false,
        }
        true
    };
    let resolved = resolved_text(board, footprint, textbox.layer, &textbox.text.text, depth, &cell_resolver);
    wrapped_text(board, textbox, &resolved, textbox.text.effective_pen_width())
}

/// `PCB_TABLE::DrawBorders`: each line with its stroke.
pub fn draw_borders(board: &Board, table: &Table) -> Vec<(V2, V2, Stroke)> {
    let (rows, cols) = (table.row_count(), table.col_count.max(0) as usize);
    let mut lines = Vec::new();
    if rows == 0 || cols == 0 {
        return lines;
    }
    let cell = |row: usize, col: usize| &table.cells[row * cols + col];
    let angle = cell(0, 0).textbox.text.angle;
    let corners = |row: usize, col: usize| corners_in_sequence(&cell(row, col).textbox.shape, board.design.max_error, angle);
    let (top_left, bottom_left, top_right, bottom_right) =
        (corners(0, 0), corners(rows - 1, 0), corners(0, cols - 1), corners(rows - 1, cols - 1));
    for col in 0..cols - 1 {
        for row in 0..rows {
            let stroke = if row == 0 && table.stroke_header_separator {
                table.border_stroke
            } else if table.stroke_columns {
                table.separators_stroke
            } else {
                continue;
            };
            let span = cell(row, col).col_span;
            if span == 0 || col as i32 + span == cols as i32 {
                continue;
            }
            let c = corners(row, col);
            lines.push((c[1], c[2], stroke));
        }
    }
    for row in 0..rows - 1 {
        let stroke = if row == 0 && table.stroke_header_separator {
            table.border_stroke
        } else if table.stroke_rows {
            table.separators_stroke
        } else {
            continue;
        };
        for col in 0..cols {
            let span = cell(row, col).row_span;
            if span == 0 || row as i32 + span == rows as i32 {
                continue;
            }
            let c = corners(row, col);
            lines.push((c[2], c[3], stroke));
        }
    }
    if table.stroke_external && table.border_stroke.width >= 0 {
        let stroke = table.border_stroke;
        lines.push((top_left[0], top_right[1], stroke));
        lines.push((top_right[1], bottom_right[2], stroke));
        lines.push((bottom_right[2], bottom_left[3], stroke));
        lines.push((bottom_left[3], top_left[0], stroke));
    }
    lines
}
