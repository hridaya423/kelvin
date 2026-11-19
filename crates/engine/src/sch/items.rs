// Port of KiCad 10.0.8 eeschema/sch_junction.cpp, sch_no_connect.cpp, sch_bus_entry.cpp, sch_line.cpp,
// sch_rule_area.cpp, sch_bitmap.cpp with common/bitmap_base.cpp (PPI), sch_table.cpp, sch_group.cpp and bus_alias.cpp
// (persisted state), and wxWidgets base64 as KiCad uses it.

use std::collections::BTreeMap;

use crate::geom::V2;
use crate::kiid::Kiid;

use super::common::{Color, LibId, Stroke};
use super::format::{ki_round, mils_to_iu};
use super::shape::Shape;
use super::text::TextBox;

#[derive(Debug, Clone, PartialEq)]
pub struct Junction {
    pub position: V2,
    pub diameter: i32,
    pub color: Color,
    pub uuid: Kiid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoConnect {
    pub position: V2,
    pub uuid: Kiid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusEntry {
    pub position: V2,
    pub size: V2,
    pub stroke: Stroke,
    pub uuid: Kiid,
}

impl BusEntry {
    pub fn new() -> BusEntry {
        let size = mils_to_iu(100.0);
        BusEntry {
            position: V2::ZERO,
            size: V2::new(size, size),
            stroke: Stroke::new(0, super::common::LineStyle::Default),
            uuid: Kiid::random(),
        }
    }
}

impl Default for BusEntry {
    fn default() -> BusEntry {
        BusEntry::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineLayer {
    Wire,
    Bus,
    Notes,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub layer: LineLayer,
    pub start: V2,
    pub end: V2,
    pub stroke: Stroke,
    pub uuid: Kiid,
}

/// The rule area's identifier is its polyline's.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleArea {
    pub polyline: Shape,
    pub excluded_from_sim: bool,
    pub excluded_from_bom: bool,
    pub excluded_from_board: bool,
    pub dnp: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bitmap {
    pub position: V2,
    pub scale: f64,
    pub uuid: Kiid,
    /// The image file as stored; a save writes these bytes again.
    pub data: Vec<u8>,
    pub ppi: i32,
    /// `REFERENCE_IMAGE::m_transformOriginOffset`: the editor keeps it; no file stores it.
    pub transform_origin_offset: V2,
}

impl Bitmap {
    /// `REFERENCE_IMAGE::SetImageScale`: the scale changes by a ratio, as KiCad computes it.
    pub fn set_image_scale(&mut self, scale: f64) {
        if scale <= 0.0 {
            return;
        }
        let ratio = scale / self.scale;
        if ratio > 0.0 {
            self.scale *= ratio;
        }
    }
}

/// `BITMAP_BASE::updatePPI` after wxWidgets read a PNG `pHYs` chunk. Other image types keep 300 PPI.
pub fn png_ppi(data: &[u8]) -> i32 {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if !data.starts_with(&SIGNATURE) {
        return 300;
    }
    let mut at = SIGNATURE.len();
    while at + 8 <= data.len() {
        let length = u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as usize;
        let kind = &data[at + 4..at + 8];
        let body = at + 8;
        if kind == b"pHYs" && body + 9 <= data.len() {
            let per_unit = u32::from_be_bytes([data[body], data[body + 1], data[body + 2], data[body + 3]]);
            let per_metre = data[body + 8] == 1;
            let resolution = if per_metre { (per_unit / 100) as i32 } else { per_unit as i32 };
            if resolution <= 1 {
                return 300;
            }
            return if per_metre { ki_round(resolution as f64 * 2.54) } else { resolution };
        }
        if kind == b"IDAT" || kind == b"IEND" {
            break;
        }
        at = body + length + 4;
    }
    300
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub column_count: i32,
    pub column_widths: BTreeMap<i32, i32>,
    pub row_heights: BTreeMap<i32, i32>,
    pub cells: Vec<TextBox>,
    pub stroke_external: bool,
    pub stroke_header_separator: bool,
    pub border_stroke: Stroke,
    pub stroke_rows: bool,
    pub stroke_columns: bool,
    pub separators_stroke: Stroke,
    pub uuid: Kiid,
}

impl Table {
    pub fn new(line_width: i32) -> Table {
        Table {
            column_count: 0,
            column_widths: BTreeMap::new(),
            row_heights: BTreeMap::new(),
            cells: Vec::new(),
            stroke_external: true,
            stroke_header_separator: true,
            border_stroke: Stroke::new(line_width, super::common::LineStyle::Default),
            stroke_rows: true,
            stroke_columns: true,
            separators_stroke: Stroke::new(line_width, super::common::LineStyle::Default),
            uuid: Kiid::random(),
        }
    }

    pub fn row_count(&self) -> i32 {
        if self.column_count == 0 { 0 } else { self.cells.len() as i32 / self.column_count }
    }

    pub fn column_width(&self, column: i32) -> i32 {
        self.column_widths.get(&column).copied().unwrap_or(0)
    }

    pub fn row_height(&self, row: i32) -> i32 {
        self.row_heights.get(&row).copied().unwrap_or(0)
    }

    /// `SCH_TABLE::Normalize`: lay every cell out from the position of the first cell.
    pub fn normalize(&mut self) {
        let origin = self.cells.first().map_or(V2::new(0, 0), |cell| cell.start);
        let mut y = origin.y;
        for row in 0..self.row_count() {
            let mut x = origin.x;
            let row_height = self.row_height(row);
            for column in 0..self.column_count {
                let column_width = self.column_width(column);
                let index = (row * self.column_count + column) as usize;
                let Some(cell) = self.cells.get(index) else { continue };
                let angle = crate::geom::eda_angle::EdaAngle::degrees(cell.text.angle);
                let position = crate::geom::trigo::get_rotated_around(V2::new(x, y), origin, angle);
                let mut end = V2::new(x + column_width, y + row_height);
                if let Some((column_span, row_span)) = cell.span.filter(|(column_span, row_span)| *column_span > 1 || *row_span > 1) {
                    end.x += (column + 1..column + column_span).map(|c| self.column_width(c)).sum::<i32>();
                    end.y += (row + 1..row + row_span).map(|r| self.row_height(r)).sum::<i32>();
                }
                let end = crate::geom::trigo::get_rotated_around(end, origin, angle);
                let cell = &mut self.cells[index];
                cell.start = position;
                cell.end = end;
                x += column_width;
            }
            y += row_height;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    pub uuid: Kiid,
    pub design_block: Option<LibId>,
    /// The identifiers of the items in this group, resolved against the screen.
    pub members: Vec<Kiid>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusAlias {
    pub name: String,
    pub members: Vec<String>,
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(BASE64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `wxBase64Decode` in strict mode: `None` for a character outside the alphabet or misplaced padding.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (index, chunk) in bytes.chunks(4).enumerate() {
        let last = index + 1 == bytes.len() / 4;
        let padding = chunk.iter().rev().take_while(|&&c| c == b'=').count();
        if padding > 2 || (padding > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &c in &chunk[..4 - padding] {
            let value = BASE64.iter().position(|&b| b == c)? as u32;
            n = (n << 6) | value;
        }
        n <<= 6 * padding as u32;
        let decoded = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&decoded[..3 - padding]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips() {
        for data in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar"] {
            let text = base64_encode(data);
            assert_eq!(base64_decode(&text).as_deref(), Some(data));
        }
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_decode("Zm8"), None);
    }
}
