// Port of KiCad 10.0.8 pcbnew/pcb_io/cadstar/pcb_io_cadstar_archive.cpp.

use std::path::Path;

use crate::font::glyph::Glyph;
use crate::font::{get_font, Metrics};
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::text::{RenderCache, Text};
use crate::pcb::text_polygons::{attributes, draw_rotation, shown_text};

use super::archive::{IoError, Log, Result, Severity};
use super::pcb_loader::{default_layer_mapping_callback, CadstarPcbArchiveLoader};
use super::pcb_loader_draw::model_chain;
use super::pcb_parser::CadstarPcbArchive;

pub const FORMAT_NAME: &str = "CADSTAR PCB Archive";

/// `IO_UTILS::fileStartsWithPrefix( aFileName, wxT( "(CADSTARPCB" ), true )`.
fn check_board_header(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line));
    let mut line = lines.next().unwrap_or_default().to_string();
    while line.is_empty() {
        match lines.next() {
            Some(next) => line = next.trim_start().to_string(),
            None => break,
        }
    }
    line.starts_with("(CADSTARPCB")
}

/// `CanReadBoard`: the extension `cpa` and the archive header.
pub fn can_read_board(path: &Path) -> bool {
    let extension_ok = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("cpa"));
    extension_ok && std::fs::read(path).is_ok_and(|bytes| check_board_header(&bytes))
}

/// The lines that wxLog prints for the messages, without the time stamp that wxLog puts first.
fn wx_log_lines(log: &Log, wx_log: &mut Vec<String>) {
    for message in &log.messages {
        let prefix = match message.severity {
            Severity::Message => "",
            Severity::Warning => "Warning: ",
            Severity::Error => "Error: ",
        };
        wx_log.push(format!("{prefix}{}", message.text));
    }
}

/// `LoadBoard` without properties or project, as `kicad-cli pcb import` calls it. The messages KiCad logs on the
/// way go to `wx_log`. The writer of KiCad generates the render caches of outline-font texts; the importer fills
/// them here, because Kelvin's writer saves only a cache the item holds.
pub fn load_board(path: &Path, wx_log: &mut Vec<String>) -> std::result::Result<Board, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Failed to open file '{}': {e}", path.display()))?;
    let archive = CadstarPcbArchive::parse(&bytes, false).map_err(|e| e.0)?;
    let mut loader = CadstarPcbArchiveLoader::new(archive, default_layer_mapping_callback, true);
    let loaded = loader.load();
    wx_log_lines(&loader.a.context.log, wx_log);
    loaded.map_err(|e| e.0)?;
    let mut board = std::mem::take(&mut loader.board);
    fill_render_caches(&mut board);
    Ok(board)
}

/// `ensureLoadedLibrary` and `FootprintLoad`: the footprints of a library archive, by name.
pub fn load_library(path: &Path) -> Result<Vec<Footprint>> {
    let bytes = std::fs::read(path).map_err(|e| IoError(format!("Failed to open file '{}': {e}", path.display())))?;
    let archive = CadstarPcbArchive::parse(&bytes, true)?;
    let mut loader = CadstarPcbArchiveLoader::new(archive, default_layer_mapping_callback, false);
    let mut footprints = loader.load_library()?;
    footprints.sort_by(|a, b| a.fpid.item.cmp(&b.fpid.item));
    footprints.dedup_by(|a, b| a.fpid.item == b.fpid.item);
    let board = std::mem::take(&mut loader.board);
    for footprint in &mut footprints {
        fill_footprint_caches(&board, footprint);
    }
    Ok(footprints)
}

/// `EDA_TEXT::GetRenderCache` as `formatRenderCache` draws it: each outline of a glyph, the glyphs with holes
/// fractured first.
fn render_cache(board: &Board, footprint: Option<&Footprint>, text: &Text) -> Option<RenderCache> {
    if !text.base.is_outline_font() {
        return None;
    }
    let shown = shown_text(board, footprint, text, 0);
    let rotation = draw_rotation(&text.base, footprint.is_some());
    let font = get_font(&text.base.font_name, text.base.bold, text.base.italic, &[]);
    let mut glyphs = Vec::new();
    for glyph in font.get_lines_as_glyphs(&shown, text.base.pos, &attributes(&text.base, rotation), &Metrics::DEFAULT) {
        let Glyph::Outline(outline) = glyph else { continue };
        let mut poly = ShapePolySet::new();
        for polygon in &outline.polygons {
            poly.add_outline(&ShapeLineChain::from_points(&polygon.outline, true));
            for hole in &polygon.holes {
                poly.add_hole(&ShapeLineChain::from_points(hole, true), -1);
            }
        }
        if poly.has_holes() {
            poly.fracture(true);
        }
        glyphs.push((0..poly.outline_count()).map(|i| vec![model_chain(poly.coutline(i))]).collect());
    }
    Some(RenderCache { text: shown, angle: rotation, glyphs })
}

fn fill_footprint_caches(board: &Board, footprint: &mut Footprint) {
    for index in 0..footprint.fields.len() {
        let cache = render_cache(board, Some(footprint), &footprint.fields[index].text);
        footprint.fields[index].text.base.render_cache = cache;
    }
    for index in 0..footprint.drawings.len() {
        if let Drawing::Text(text) = &footprint.drawings[index] {
            let cache = render_cache(board, Some(footprint), text);
            if let Drawing::Text(text) = &mut footprint.drawings[index] {
                text.base.render_cache = cache;
            }
        }
    }
}

fn fill_render_caches(board: &mut Board) {
    for index in 0..board.drawings.len() {
        let cache = match &board.drawings[index] {
            Drawing::Text(text) => render_cache(board, None, text),
            Drawing::Dimension(dimension) => render_cache(board, None, &dimension.text),
            _ => continue,
        };
        match &mut board.drawings[index] {
            Drawing::Text(text) => text.base.render_cache = cache,
            Drawing::Dimension(dimension) => dimension.text.base.render_cache = cache,
            _ => {}
        }
    }
    let mut footprints = std::mem::take(&mut board.footprints);
    for footprint in &mut footprints {
        fill_footprint_caches(board, footprint);
    }
    board.footprints = footprints;
}
