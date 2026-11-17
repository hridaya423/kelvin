// Port of KiCad 10.0.8 pcbnew/pcbnew_jobs_handler.cpp (the fabrication export jobs), common/jobs/job.cpp
// (GetFullOutputPath) and common/paths.cpp (EnsurePathExists).

use std::fs;
use std::path::{Path, PathBuf};

use crate::jobs::{DrillFormat, DrillOrigin, DrillUnits, ExportPcbDrill, Job, JobBase, ZerosFormat};
use crate::pcb::board::Board;

use super::gendrill_excellon_writer::ExcellonWriter;
use super::gendrill_gerber_writer::GerberWriter;
use super::gendrill_writer_base::ZerosFmt;
use super::{BoardFile, Reporter, Severity};

pub const OK: i32 = 0;
pub const ERR_UNKNOWN: i32 = 2;
pub const ERR_INVALID_INPUT_FILE: i32 = 3;
pub const ERR_INVALID_OUTPUT_CONFLICT: i32 = 4;

pub struct JobOutcome {
    pub code: i32,
    pub reporter: Reporter,
}

/// Runs a fabrication export job. `None` for a job that another module handles.
pub fn run(job: &Job) -> Option<JobOutcome> {
    let mut reporter = Reporter::default();
    let code = match job {
        Job::ExportPcbDrill(job) => job_export_drill(job, &mut reporter),
        _ => return None,
    };
    Some(JobOutcome { code, reporter })
}

/// `getBoard`.
fn get_board(path: &str, reporter: &mut Reporter) -> Option<(Board, BoardFile)> {
    let file = Path::new(path);
    let loaded = fs::read(file)
        .map_err(|error| error.to_string())
        .and_then(|bytes| String::from_utf8(bytes).map_err(|error| error.to_string()))
        .and_then(|text| crate::pcb::parse_board(&text).map_err(|error| error.to_string()));
    match loaded {
        Ok(board) => Some((board, BoardFile::new(&absolute(file)))),
        Err(error) => {
            reporter.report(format!("Failed to load board: {error}\n"), Severity::Error);
            None
        }
    }
}

fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir().map_or_else(|_| path.to_path_buf(), |dir| dir.join(path))
}

/// `JOB::GetFullOutputPath` without path variable expansion, which needs the project.
fn full_output_path(base: &JobBase) -> PathBuf {
    let path = if base.working_output_path.is_empty() { &base.output_path } else { &base.working_output_path };
    PathBuf::from(path.replace('\\', "/"))
}

/// `PATHS::EnsurePathExists`: for a file path, its directory.
fn ensure_path_exists(path: &Path, path_to_file: bool) -> bool {
    let dir = if path_to_file { path.parent().unwrap_or(Path::new("")) } else { path };
    dir.as_os_str().is_empty() || fs::create_dir_all(dir).is_ok()
}

fn job_export_drill(job: &ExportPcbDrill, reporter: &mut Reporter) -> i32 {
    let Some((board, board_file)) = get_board(&job.filename, reporter) else { return ERR_INVALID_INPUT_FILE };
    let out_path = full_output_path(&job.base);
    if !ensure_path_exists(&out_path, false) {
        reporter.report("Failed to create output directory\n", Severity::Error);
        return ERR_INVALID_OUTPUT_CONFLICT;
    }
    let offset = match job.drill_origin {
        DrillOrigin::Abs => Default::default(),
        DrillOrigin::Plot => board.design.aux_origin,
    };
    let report_path = if job.generate_report && job.report_path.is_empty() {
        let text = out_path.to_string_lossy();
        let dir = if text.ends_with('/') || text.ends_with('\\') { out_path.as_path() } else { out_path.parent().unwrap_or(Path::new("")) };
        dir.join(format!("{}-drill.rpt", board_file.name()))
    } else {
        PathBuf::from(job.report_path.replace('\\', "/"))
    };
    match job.format {
        DrillFormat::Excellon => {
            let zero_format = match job.zero_format {
                ZerosFormat::KeepZeros => ZerosFmt::KeepZeros,
                ZerosFormat::SuppressLeading => ZerosFmt::SuppressLeading,
                ZerosFormat::SuppressTrailing => ZerosFmt::SuppressTrailing,
                ZerosFormat::Decimal => ZerosFmt::DecimalFormat,
            };
            let metric = job.drill_units == DrillUnits::Mm;
            let (lhs, rhs) = if metric { (3, 3) } else { (2, 4) };
            let mut writer = ExcellonWriter::new(&board, board_file);
            writer.set_format(metric, zero_format, lhs, rhs);
            writer.set_options(job.excellon_mirror_y, job.excellon_minimal_header, offset, job.excellon_combine_pth_npth);
            writer.set_route_mode_for_oval_holes(job.excellon_oval_drill_route);
            if !writer.create_drill_files(&out_path, reporter) {
                return ERR_INVALID_OUTPUT_CONFLICT;
            }
            if job.generate_report && !writer.gen_drill_report_file(&report_path, reporter) {
                return ERR_INVALID_OUTPUT_CONFLICT;
            }
        }
        DrillFormat::Gerber => {
            let mut writer = GerberWriter::new(&board, board_file);
            writer.set_format(job.gerber_precision);
            writer.set_options(offset);
            if !writer.create_drill_files(&out_path, job.generate_tenting, reporter) {
                return ERR_INVALID_OUTPUT_CONFLICT;
            }
            if job.generate_report && !writer.gen_drill_report_file(&report_path, reporter) {
                return ERR_INVALID_OUTPUT_CONFLICT;
            }
        }
    }
    OK
}
