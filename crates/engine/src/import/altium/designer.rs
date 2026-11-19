// Port of KiCad 10.0.8 pcbnew/pcb_io/altium/pcb_io_altium_designer.cpp (LoadBoard, loadAltiumLibrary, FootprintEnumerate,
// FootprintLoad).

use std::collections::BTreeMap;
use std::path::Path;

use crate::import::common::render_cache::fill_render_caches;
use crate::import::common::wx_log::WxLog;
use crate::pcb::board::Board;
use crate::pcb::export::Reporter;

use crate::pcb::footprint::Footprint;

use super::binary_parser::{format_path, latin1_cstr, AltiumBinaryParser};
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

/// `PCB_IO_ALTIUM_DESIGNER::CanReadLibrary`: a `.PcbLib` or `.IntLib` file with the compound file header.
pub fn can_read_library(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ["pcblib", "intlib"].iter().any(|known| ext.eq_ignore_ascii_case(known))) && check_file_header(path)
}

/// `PCB_IO_ALTIUM_DESIGNER::loadAltiumLibrary`: a `.PcbLib` is one compound file, an `.IntLib` holds one packed
/// compound file per stream of its `PCBLib` directory.
fn load_altium_library(path: &Path) -> Result<Vec<AltiumPcbCompoundFile>, AltiumError> {
    let lower = path.to_string_lossy().to_lowercase();
    let mut files = Vec::new();
    if lower.ends_with(".pcblib") {
        files.push(AltiumPcbCompoundFile::open(path)?);
    } else if lower.ends_with(".intlib") {
        let library = AltiumPcbCompoundFile::open(path)?;
        for entry in library.file.enum_dir("PCBLib")?.values() {
            if let Some(decoded) = library.file.decode_int_lib_stream(entry)? {
                files.push(AltiumPcbCompoundFile::new(decoded));
            }
        }
    }
    Ok(files)
}

/// `PCB_IO_ALTIUM_DESIGNER::FootprintEnumerate`.
pub fn footprint_enumerate(path: &Path) -> Result<Vec<String>, AltiumError> {
    let mut names = Vec::new();
    for library_file in &mut load_altium_library(path)? {
        let mut pattern_map = library_file.list_lib_footprints()?;
        let stream_name = ["Library", "Data"];
        let Some(library_data) = library_file.file.find_stream(&stream_name)? else {
            return Err(AltiumError(format!("File not found: '{}'.", format_path(&stream_name))));
        };
        let mut parser = AltiumBinaryParser::from_stream(&library_file.file, &library_data)?;
        let _properties = parser.read_properties();
        let mut number_of_footprints = parser.read_u32() as usize;
        let mut footprint_list_not_truncated = true;
        if pattern_map.len() < number_of_footprints {
            number_of_footprints = pattern_map.len();
            footprint_list_not_truncated = false;
        }
        for _ in 0..number_of_footprints {
            parser.read_and_set_subrecord_length();
            let pattern = latin1_cstr(&parser.read_char_buffer());
            match pattern_map.get(&pattern) {
                Some((_, unicode_name)) => names.push(unicode_name.clone()),
                None => return Err(AltiumError(format!("Component name not found: '{pattern}'"))),
            }
            parser.skip_subrecord();
        }
        if parser.has_parsing_error() {
            return Err(AltiumError(format!("{} stream was not parsed correctly", format_path(&stream_name))));
        }
        if footprint_list_not_truncated && parser.get_remaining_bytes() != 0 {
            return Err(AltiumError(format!("{} stream is not fully parsed", format_path(&stream_name))));
        }
        pattern_map.clear();
    }
    Ok(names)
}

/// `PCB_IO_ALTIUM_DESIGNER::FootprintLoad`. The messages of the `WXLOG_REPORTER` go to `log`.
pub fn footprint_load(path: &Path, footprint_name: &str, log: &mut WxLog) -> Result<Option<Footprint>, AltiumError> {
    for library_file in &mut load_altium_library(path)? {
        library_file.cache_lib_models()?;
        if library_file.find_lib_footprint_dir_name(footprint_name)?.is_none() {
            continue;
        }
        let mut board = Board::default();
        let mut pcb = AltiumPcb::new(&mut board, false, &path.to_string_lossy(), footprint_name);
        let result = pcb.parse_footprint(library_file, footprint_name);
        for (severity, message) in &pcb.reporter.messages {
            log.report(message, *severity);
        }
        return result.map(Some);
    }
    Err(AltiumError(format!("Footprint '{footprint_name}' not found in '{}'.", path.display())))
}
