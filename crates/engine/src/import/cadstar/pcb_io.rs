// Port of KiCad 10.0.8 pcbnew/pcb_io/cadstar/pcb_io_cadstar_archive.cpp.

use std::path::Path;

use crate::import::common::render_cache::{fill_footprint_render_caches, fill_render_caches};
use crate::import::common::wx_log::WxLog;
use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;

use super::archive::{IoError, Log, Result, Severity};
use super::pcb_loader::{default_layer_mapping_callback, CadstarPcbArchiveLoader};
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

fn wx_log_lines(log: &Log, wx_log: &mut WxLog) {
    for message in &log.messages {
        match message.severity {
            Severity::Message => wx_log.message(&message.text),
            Severity::Warning => wx_log.warning(&message.text),
            Severity::Error => wx_log.error(&message.text),
        }
    }
}

/// `LoadBoard` without properties or project, as `kicad-cli pcb import` calls it. The writer of KiCad generates the
/// render caches of outline-font texts; the importer fills them here, because Kelvin's writer saves only a cache the
/// item holds.
pub fn load_board(path: &Path, wx_log: &mut WxLog) -> std::result::Result<Board, String> {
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
        fill_footprint_render_caches(&board, footprint);
    }
    Ok(footprints)
}
