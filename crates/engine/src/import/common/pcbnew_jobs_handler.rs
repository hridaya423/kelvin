// Port of KiCad 10.0.8 pcbnew/pcbnew_jobs_handler.cpp (JobImport) and pcbnew/pcb_io/pcb_io_mgr.cpp
// (FindPluginTypeFromBoardPath, ShowType). Each importer adds one row to PLUGINS, in KiCad's registry order.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use crate::jobs::{ImportFormat, ImportReportFormat, Job, PcbImport};
use crate::pcb::board::Board;
use crate::pcb::export::jobs::{JobOutcome, ERR_INVALID_INPUT_FILE, ERR_UNKNOWN, OK};
use crate::pcb::export::{DateTime, Reporter, Severity};
use crate::pcb::track::BoardTrack;

use super::super::{eagle, kicad_legacy, pcad};

/// A `PCB_IO` plugin that reads a foreign board.
pub struct ImportPlugin {
    pub format: ImportFormat,
    pub name: &'static str,
    pub can_read_board: fn(&Path) -> bool,
    /// Loads the board; the second argument receives the messages that KiCad logs with `wxLogWarning`.
    pub load_board: fn(&Path, &mut Vec<String>) -> Result<Board, String>,
}

/// `PCB_IO_MGR::FILE_TYPE_NONE`, which `FindPluginTypeFromBoardPath` returns when no plugin reads the file. `JobImport`
/// tests for `PCB_FILE_UNKNOWN` instead, so the job reaches `FindPlugin` and reports the type by its number.
const FILE_TYPE_NONE: i32 = 18;

/// A plugin that the CLI's `--format` cannot name has the format `Auto`: only the detection of `auto` reaches it.
pub const PLUGINS: &[ImportPlugin] = &[
    ImportPlugin {
        format: ImportFormat::Auto,
        name: "Legacy",
        can_read_board: kicad_legacy::board::can_read_board,
        load_board: kicad_legacy::board::load_board_file,
    },
    ImportPlugin {
        format: ImportFormat::Eagle,
        name: "Eagle",
        can_read_board: eagle::pcb_io_eagle::can_read_board,
        load_board: |path, _| eagle::pcb_io_eagle::load_board(path),
    },
    ImportPlugin {
        format: ImportFormat::Pcad,
        name: "P-Cad",
        can_read_board: pcad::can_read_board,
        load_board: pcad::load_board_file,
    },
];

/// Runs a `pcb import` job whose format has a ported plugin. `None` for any other job.
pub fn run(job: &Job) -> Option<JobOutcome> {
    let Job::PcbImport(job) = job else { return None };
    if job.format != ImportFormat::Auto && !PLUGINS.iter().any(|p| p.format == job.format) {
        return None;
    }
    let mut reporter = Reporter::default();
    let code = job_import(job, &mut reporter);
    Some(JobOutcome { code, reporter })
}

fn native(path: &str) -> String {
    if cfg!(windows) { path.replace('/', "\\") } else { path.to_string() }
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A `wxLogWarning` line as kicad-cli prints it on stderr, which the reporter gives only to errors. The time is UTC.
fn log_warning(warning: &str) -> String {
    let now = DateTime::now();
    format!("{:02}:{:02}:{:02}: Warning: {warning}\n", now.hour, now.minute, now.second)
}

/// `PCBNEW_JOBS_HANDLER::JobImport`.
fn job_import(job: &PcbImport, reporter: &mut Reporter) -> i32 {
    let plugin = if job.format == ImportFormat::Auto {
        PLUGINS.iter().find(|p| (p.can_read_board)(Path::new(&job.input_file)))
    } else {
        PLUGINS.iter().find(|p| p.format == job.format)
    };
    if !Path::new(&job.input_file).is_file() {
        reporter.report(format!("Input file not found: '{}'\n", job.input_file), Severity::Error);
        return ERR_INVALID_INPUT_FILE;
    }
    let Some(plugin) = plugin else {
        reporter.report(format!("No plugin found for file type 'UNKNOWN ({FILE_TYPE_NONE})'\n"), Severity::Error);
        return ERR_UNKNOWN;
    };
    let output_path = if job.base.output_path.is_empty() {
        native(&Path::new(&job.input_file).with_extension("kicad_pcb").to_string_lossy())
    } else {
        job.base.output_path.clone()
    };
    reporter.report(format!("Importing '{}' using {} format...\n", job.input_file, plugin.name), Severity::Info);
    let mut warnings = Vec::new();
    let loaded = (plugin.load_board)(Path::new(&job.input_file), &mut warnings);
    for warning in &warnings {
        reporter.report(log_warning(warning), Severity::Error);
    }
    let board = match loaded {
        Ok(board) => board,
        Err(error) => {
            reporter.report(format!("Error during import: {error}\n"), Severity::Error);
            return ERR_UNKNOWN;
        }
    };
    if let Err(error) = fs::write(&output_path, crate::pcb::write_board(&board)) {
        reporter.report(format!("Error during import: {error}\n"), Severity::Error);
        return ERR_UNKNOWN;
    }
    reporter.report(format!("Successfully saved imported board to '{output_path}'\n"), Severity::Info);
    if job.report_format != ImportReportFormat::None {
        write_report(job, plugin.name, &output_path, &board, reporter);
    }
    OK
}

fn write_report(job: &PcbImport, format_name: &str, output_path: &str, board: &Board, reporter: &mut Reporter) {
    let footprints = board.footprints.len();
    let vias = board.tracks.iter().filter(|t| matches!(t, BoardTrack::Via(_))).count();
    let tracks = board.tracks.len() - vias;
    let zones = board.zones.len();
    let text = if job.report_format == ImportReportFormat::Json {
        let layers: BTreeMap<String, Value> = board
            .enabled_layers
            .seq()
            .into_iter()
            .map(|layer| (board.layer_name(layer), json!({ "kicad_layer": layer.name(), "method": "auto" })))
            .collect();
        let report = json!({
            "source_file": file_name(&job.input_file),
            "source_format": format_name,
            "output_file": file_name(output_path),
            "layer_mapping": layers,
            "statistics": { "footprints": footprints, "tracks": tracks, "vias": vias, "zones": zones },
            "warnings": [],
            "errors": [],
        });
        let dump = serde_json::to_string_pretty(&report).expect("a report serialises");
        if job.report_file.is_empty() { format!("{dump}\n") } else { dump }
    } else {
        format!(
            "Import Report\n=============\n\nSource file: {}\nSource format: {format_name}\nOutput file: {}\n\nStatistics:\n  Footprints: {footprints}\n  Tracks: {tracks}\n  Vias: {vias}\n  Zones: {zones}\n",
            file_name(&job.input_file),
            file_name(output_path)
        )
    };
    if job.report_file.is_empty() {
        reporter.report(text, Severity::Info);
    } else {
        let _ = fs::write(&job.report_file, text);
    }
}
