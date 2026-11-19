// Port of KiCad 10.0.8 pcbnew/pcbnew_jobs_handler.cpp (JobUpgrade, JobExportFpUpgrade) and
// eeschema/eeschema_jobs_handler.cpp (JobUpgrade, JobSymUpgrade).

use std::fs;
use std::path::{Path, PathBuf};

use crate::kiid::Kiid;
use crate::pcb::board::SEXPR_BOARD_FILE_VERSION;
use crate::pcb::export::jobs::{ERR_INVALID_INPUT_FILE, ERR_INVALID_OUTPUT_CONFLICT, ERR_UNKNOWN, JobOutcome, OK, absolute, get_board};
use crate::pcb::export::{Reporter, Severity};
use crate::pcb::footprint::LibId;
use crate::sch;
use crate::sch::legacy_lib::LegacyLibCache;

use super::{FpUpgrade, Job, PcbUpgrade, SchUpgrade, SymUpgrade};

/// Runs an upgrade job. `None` for a job of another kind.
pub fn run(job: &Job) -> Option<JobOutcome> {
    let mut reporter = Reporter::default();
    let code = match job {
        Job::PcbUpgrade(job) => pcb_upgrade(job, &mut reporter),
        Job::SchUpgrade(job) => sch_upgrade(job, &mut reporter),
        Job::FpUpgrade(job) => fp_upgrade(job, &mut reporter),
        Job::SymUpgrade(job) => sym_upgrade(job, &mut reporter),
        _ => return None,
    };
    Some(JobOutcome { code, reporter })
}

/// A text file as the C runtime of the platform writes it with the mode `"wt"`.
pub fn text_mode(text: &str) -> String {
    if cfg!(windows) { text.replace('\n', "\r\n") } else { text.to_string() }
}

fn pcb_upgrade(job: &PcbUpgrade, reporter: &mut Reporter) -> i32 {
    let Some((mut board, board_file)) = get_board(&job.filename, reporter) else { return ERR_INVALID_INPUT_FILE };
    if job.force || board.file_format_version_at_load < SEXPR_BOARD_FILE_VERSION {
        crate::pcb::connectivity::build_connectivity(&mut board);
        let text = text_mode(&crate::pcb::write_board(&board));
        if let Err(error) = fs::write(&board_file.path, text) {
            reporter.report(format!("Error saving board file '{}'.\n{error}", job.filename), Severity::Error);
            return ERR_UNKNOWN;
        }
        reporter.report("Successfully saved board file using the latest format\n", Severity::Info);
    } else {
        reporter.report("Board file was not updated\n", Severity::Error);
    }
    OK
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The saved text of a schematic: `EESCHEMA_HELPERS::LoadSchematic` loads the file's project, every top-level sheet
/// when the project lists several and the file is one of them, else the file alone. The saved screen is a second,
/// fresh load of the file, which is in no sheet path, so it has no ordinal path and writes no embedded data.
/// The version is the one of the root screen.
fn upgraded_schematic(path: &Path) -> Result<(i32, String), String> {
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?.replace("\r\n", "\n");
    let pro = path.with_extension("kicad_pro");
    let dir = path.parent().ok_or("a file has a directory")?;
    let alone = vec![(path.to_path_buf(), Kiid::NIL)];
    let (name, files) = match fs::read_to_string(&pro) {
        Ok(project) => {
            let name = stem(path);
            let sheets = sch::project_top_level_sheets(&project, dir, &name);
            let named = sheets.iter().any(|sheet| dir.join(&sheet.file_name) == path);
            let files = if sheets.len() > 1 && named {
                sheets.iter().map(|sheet| (dir.join(&sheet.file_name), sheet.uuid)).filter(|(file, _)| file.exists()).collect()
            } else {
                alone
            };
            (name, files)
        }
        Err(_) => (String::new(), alone),
    };
    let schematic = sch::load_top_level_sheets(&files, &name).map_err(|error| error.to_string())?;
    let screen = sch::parse_schematic(&source).map_err(|error| error.to_string())?;
    let root_version = schematic.screens[schematic.top_levels[0].screen].screen.version;
    let index = schematic.screens.iter().position(|loaded| loaded.file == path).unwrap_or(0);
    let mut context = schematic.save_context(index);
    context.ordinal_path = None;
    context.embedded = None;
    context.root_page = screen.root_page.clone();
    Ok((root_version, sch::write_screen(&screen, &context)))
}

fn sch_upgrade(job: &SchUpgrade, reporter: &mut Reporter) -> i32 {
    let path = absolute(Path::new(&job.filename));
    let (version, text) = match upgraded_schematic(&path) {
        Ok(loaded) => loaded,
        Err(_) => {
            reporter.report("Failed to load schematic\n", Severity::Error);
            return ERR_INVALID_INPUT_FILE;
        }
    };
    if !job.force && version >= sch::SEXPR_SCHEMATIC_FILE_VERSION {
        reporter.report("Schematic file was not updated\n", Severity::Error);
        return OK;
    }
    if let Err(error) = fs::write(&path, text_mode(&text)) {
        reporter.report(format!("Error saving schematic file '{}'.\n{error}", path.to_string_lossy()), Severity::Error);
        return ERR_UNKNOWN;
    }
    reporter.report("Successfully saved schematic file using the latest format\n", Severity::Info);
    OK
}

/// `IO_BASE::CanReadLibrary` of the KiCad footprint plugin: a directory that holds a `.kicad_mod` file.
fn is_footprint_library(path: &Path) -> bool {
    footprint_files(path).is_some_and(|files| !files.is_empty())
}

/// The files of `*.kicad_mod` in a directory, in directory order.
fn footprint_files(directory: &Path) -> Option<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(directory)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("kicad_mod")))
        .collect();
    files.sort_by_key(|path| path.file_name().map(|name| name.to_string_lossy().to_lowercase()));
    Some(files)
}

fn fp_upgrade(job: &FpUpgrade, reporter: &mut Reporter) -> i32 {
    let library = Path::new(&job.library_path);
    let kicad_library = is_footprint_library(library);
    if !job.output_library_path.is_empty() {
        let output = Path::new(&job.output_library_path);
        if output.is_file() || output.is_dir() {
            reporter.report("Output path must not conflict with existing path\n", Severity::Error);
            return ERR_INVALID_OUTPUT_CONFLICT;
        }
    } else if !kicad_library {
        reporter.report("Output path must be specified to convert legacy and non-KiCad libraries\n", Severity::Error);
        return ERR_INVALID_OUTPUT_CONFLICT;
    }
    if !kicad_library {
        reporter.report("Unable to convert library\n", Severity::Error);
        return ERR_UNKNOWN;
    }
    let Some(footprints) = load_footprints(library) else {
        reporter.report("Unable to load library\n", Severity::Error);
        return ERR_UNKNOWN;
    };
    let should_save = job.force || footprints.iter().any(|(_, footprint)| footprint.file_format_version_at_load < SEXPR_BOARD_FILE_VERSION);
    if !should_save {
        reporter.report("Footprint library was not updated\n", Severity::Error);
        return OK;
    }
    let target = if job.output_library_path.is_empty() { library } else { Path::new(&job.output_library_path) };
    if save_footprints(&footprints, target).is_err() {
        reporter.report("Unable to save library\n", Severity::Error);
        return ERR_UNKNOWN;
    }
    OK
}

/// `FP_CACHE::Load`: every footprint of the library, or `None` when one cannot be read.
fn load_footprints(library: &Path) -> Option<Vec<(String, crate::pcb::footprint::Footprint)>> {
    let mut footprints = Vec::new();
    for file in footprint_files(library)? {
        let text = String::from_utf8(fs::read(&file).ok()?).ok()?;
        let mut footprint = crate::pcb::parse_footprint(&text).ok()?;
        let name = stem(&file);
        footprint.fpid = LibId { library: String::new(), item: name };
        let file_name = file.file_name()?.to_string_lossy().into_owned();
        footprints.push((file_name, footprint));
    }
    Some(footprints)
}

/// `FP_CACHE::Save`: the directory is made with `Mkdir`, one level.
fn save_footprints(footprints: &[(String, crate::pcb::footprint::Footprint)], directory: &Path) -> std::io::Result<()> {
    if !directory.is_dir() {
        fs::create_dir(directory)?;
    }
    for (file_name, footprint) in footprints {
        fs::write(directory.join(file_name), text_mode(&crate::pcb::write_footprint(footprint)))?;
    }
    Ok(())
}

enum SymbolLibraryKind {
    KicadSymbols,
    Legacy,
    Other,
}

/// `SCH_IO_MGR::GuessPluginTypeFromLibPath` for the plugins that Kelvin reads.
fn symbol_library_kind(path: &Path) -> SymbolLibraryKind {
    let extension = path.extension().map(|ext| ext.to_string_lossy().to_lowercase()).unwrap_or_default();
    if extension == "kicad_sym" {
        return SymbolLibraryKind::KicadSymbols;
    }
    let starts_with_prefix = || fs::read(path).is_ok_and(|bytes| bytes.trim_ascii_start().starts_with(b"EESchema"));
    if extension == "lib" && starts_with_prefix() { SymbolLibraryKind::Legacy } else { SymbolLibraryKind::Other }
}

fn sym_upgrade(job: &SymUpgrade, reporter: &mut Reporter) -> i32 {
    let library = absolute(Path::new(&job.library_path));
    let kind = symbol_library_kind(&library);
    let output = Path::new(&job.output_library_path);
    if !job.output_library_path.is_empty() {
        if output.is_file() {
            reporter.report("Output path must not conflict with existing path\n", Severity::Error);
            return ERR_INVALID_OUTPUT_CONFLICT;
        }
    } else if !matches!(kind, SymbolLibraryKind::KicadSymbols) {
        reporter.report("Output path must be specified to convert legacy and non-KiCad libraries\n", Severity::Error);
        return ERR_INVALID_OUTPUT_CONFLICT;
    }
    match kind {
        SymbolLibraryKind::KicadSymbols => {
            let loaded = fs::read(&library).ok().and_then(|bytes| String::from_utf8(bytes).ok()).and_then(|text| sch::parse_symbol_lib(&text).ok());
            let Some(symbols) = loaded else {
                reporter.report("Unable to load library\n", Severity::Error);
                return ERR_UNKNOWN;
            };
            if !(job.force || symbols.version < sch::SEXPR_SYMBOL_LIB_FILE_VERSION) {
                reporter.report("Symbol library was not updated\n", Severity::Error);
                return OK;
            }
            reporter.report("Saving symbol library in updated format\n", Severity::Action);
            let target = if job.output_library_path.is_empty() { library.as_path() } else { output };
            if fs::write(target, text_mode(&sch::write_symbol_lib(&symbols))).is_err() {
                reporter.report("Unable to save library\n", Severity::Error);
                return ERR_UNKNOWN;
            }
        }
        SymbolLibraryKind::Legacy => {
            let converted = LegacyLibCache::load(&library).map(|cache| sch::write_symbol_lib(&cache.convert()));
            match converted {
                Ok(text) if fs::write(output, text_mode(&text)).is_ok() => {}
                _ => {
                    reporter.report("Unable to convert library\n", Severity::Error);
                    return ERR_UNKNOWN;
                }
            }
        }
        SymbolLibraryKind::Other => {
            reporter.report("Unable to convert library\n", Severity::Error);
            return ERR_UNKNOWN;
        }
    }
    OK
}
