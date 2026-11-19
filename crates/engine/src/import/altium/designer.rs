// Port of KiCad 10.0.8 pcbnew/pcb_io/altium/pcb_io_altium_designer.cpp (LoadBoard).

use std::collections::BTreeMap;
use std::path::Path;

use crate::import::common::render_cache::fill_render_caches;
use crate::import::common::wx_log::WxLog;
use crate::pcb::board::Board;
use crate::pcb::export::Reporter;

use super::pcb::{AltiumPcb, AltiumPcbDir};
use super::pcb_compound_file::AltiumPcbCompoundFile;
use super::AltiumError;

/// The stream directories of an Altium Designer board.
pub fn designer_mapping() -> BTreeMap<AltiumPcbDir, &'static str> {
    BTreeMap::from([
        (AltiumPcbDir::FileHeader, "FileHeader"),
        (AltiumPcbDir::Arcs6, "Arcs6"),
        (AltiumPcbDir::Board6, "Board6"),
        (AltiumPcbDir::BoardRegions, "BoardRegions"),
        (AltiumPcbDir::Classes6, "Classes6"),
        (AltiumPcbDir::Components6, "Components6"),
        (AltiumPcbDir::ComponentBodies6, "ComponentBodies6"),
        (AltiumPcbDir::Dimensions6, "Dimensions6"),
        (AltiumPcbDir::ExtendPrimitiveInformation, "ExtendedPrimitiveInformation"),
        (AltiumPcbDir::Fills6, "Fills6"),
        (AltiumPcbDir::Models, "Models"),
        (AltiumPcbDir::Nets6, "Nets6"),
        (AltiumPcbDir::Pads6, "Pads6"),
        (AltiumPcbDir::Polygons6, "Polygons6"),
        (AltiumPcbDir::Regions6, "Regions6"),
        (AltiumPcbDir::Rules6, "Rules6"),
        (AltiumPcbDir::ShapeBasedRegions6, "ShapeBasedRegions6"),
        (AltiumPcbDir::SmartUnions, "SmartUnions"),
        (AltiumPcbDir::Texts6, "Texts6"),
        (AltiumPcbDir::Tracks6, "Tracks6"),
        (AltiumPcbDir::UnionNames, "UnionNames"),
        (AltiumPcbDir::Vias6, "Vias6"),
        (AltiumPcbDir::WideStrings6, "WideStrings6"),
    ])
}

/// `LoadBoard` of an Altium board plugin with no properties, as `kicad-cli pcb import` calls it: the plugins differ in
/// their stream directories, and in their reporter (`has_reporter` is false for a null `m_reporter`). The messages go
/// to `reporter` also when the load fails.
pub fn load_board_with(
    path: &Path,
    mapping: &BTreeMap<AltiumPcbDir, &str>,
    has_reporter: bool,
    reporter: &mut Reporter,
) -> Result<Board, AltiumError> {
    let mut board = Board::default();
    let mut file = AltiumPcbCompoundFile::open(path)?;
    let mut pcb = AltiumPcb::new(&mut board, true, "", "");
    pcb.has_reporter = has_reporter;
    let result = pcb.parse(&mut file, mapping);
    reporter.messages.append(&mut pcb.reporter.messages);
    result?;
    fill_render_caches(&mut board);
    Ok(board)
}

/// `PCB_IO_ALTIUM_DESIGNER::LoadBoard`.
pub fn load_board(path: &Path, reporter: &mut Reporter) -> Result<Board, AltiumError> {
    load_board_with(path, &designer_mapping(), true, reporter)
}

/// `IO_UTILS::fileHasBinaryHeader` with `IO_UTILS::COMPOUND_FILE_HEADER`.
fn check_file_header(path: &Path) -> bool {
    let mut header = [0u8; 8];
    std::fs::File::open(path).and_then(|mut file| std::io::Read::read_exact(&mut file, &mut header)).is_ok()
        && header == super::pcb_board::COMPOUND_FILE_HEADER
}

/// `CanReadBoard` of an Altium board plugin: its file extension, in any case, and the compound file header.
pub fn can_read_board_with(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case(extension)) && check_file_header(path)
}

/// `PCB_IO_ALTIUM_DESIGNER::CanReadBoard`.
pub fn can_read_board(path: &Path) -> bool {
    can_read_board_with(path, "PcbDoc")
}

/// `load_board_with` as `JobImport` calls it: a plugin with a reporter reports to `WXLOG_REPORTER`, and the error is
/// the `IO_ERROR` text.
pub fn load_board_for_job_with(
    path: &Path,
    log: &mut WxLog,
    mapping: &BTreeMap<AltiumPcbDir, &str>,
    has_reporter: bool,
) -> Result<Board, String> {
    let mut reporter = Reporter::default();
    let result = load_board_with(path, mapping, has_reporter, &mut reporter);
    for (severity, message) in &reporter.messages {
        log.report(message, *severity);
    }
    result.map_err(|error| error.0)
}

/// `PCB_IO_ALTIUM_DESIGNER::LoadBoard` as `JobImport` calls it.
pub fn load_board_for_job(path: &Path, log: &mut WxLog) -> Result<Board, String> {
    load_board_for_job_with(path, log, &designer_mapping(), true)
}
