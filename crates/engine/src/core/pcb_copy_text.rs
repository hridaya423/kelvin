// Port of KiCad 10.0.8 pcbnew/tools/edit_tool.cpp (EDIT_TOOL::copyToClipboardAsText: the shown text of a text, a field, a dimension, a text box, a table cell or a table).

use crate::kiid::Kiid;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::table::Table;
use crate::pcb::text_vars::{field_shown_text, shown_text, table_cell_shown_text, textbox_shown_text};

use super::design::Design;
use super::pcb_clipboard::holds;

fn table_text(design: &Design, footprint: Option<&Footprint>, table: &Table) -> String {
    let board = design.pcb();
    let columns = usize::try_from(table.col_count).unwrap_or(0).max(1);
    let rows: Vec<String> = (0..table.row_count())
        .map(|row| (0..columns).filter_map(|column| table.cells.get(row * columns + column).map(|_| table_cell_shown_text(board, footprint, table, row * columns + column, 0))).collect::<Vec<_>>().join("\t"))
        .collect();
    rows.join("\n")
}

fn drawing_text(design: &Design, footprint: Option<&Footprint>, drawing: &Drawing, id: Kiid) -> Option<String> {
    let board = design.pcb();
    match drawing {
        Drawing::Text(text) if text.uuid == id => Some(shown_text(board, footprint, text, 0)),
        Drawing::Dimension(dimension) if dimension.text.uuid == id => Some(shown_text(board, footprint, &dimension.text, 0)),
        Drawing::TextBox(text_box) if text_box.uuid == id => Some(textbox_shown_text(board, footprint, text_box, 0)),
        Drawing::Table(table) if table.uuid == id => Some(table_text(design, footprint, table)),
        Drawing::Table(table) => table.cells.iter().position(|cell| cell.textbox.uuid == id).map(|index| table_cell_shown_text(board, footprint, table, index, 0)),
        _ => None,
    }
}

pub(super) fn board_text(design: &Design, id: Kiid) -> Option<String> {
    if design.board.is_none() {
        return None;
    }
    let board = design.pcb();
    if let Some(text) = board.drawings.iter().find_map(|drawing| drawing_text(design, None, drawing, id)) {
        return Some(text);
    }
    for footprint in &board.footprints {
        if let Some(field) = footprint.fields.iter().find(|field| field.text.uuid == id) {
            return Some(field_shown_text(board, footprint, field, 0));
        }
        if let Some(text) = footprint.drawings.iter().find_map(|drawing| drawing_text(design, Some(footprint), drawing, id)) {
            return Some(text);
        }
    }
    holds(design, id).then(String::new)
}
