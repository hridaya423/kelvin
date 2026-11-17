// Port of KiCad 10.0.8 pcbnew/pcbnew_jobs_handler.cpp (the fabrication export jobs), common/jobs/job.cpp
// (GetFullOutputPath) and common/paths.cpp (EnsurePathExists).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::jobs::{
    DrillFormat, DrillOrigin, DrillUnits, ExportPcbDrill, ExportPcbGencad, ExportPcbIpc2581, ExportPcbIpcd356, ExportPcbOdb, ExportPcbPos, ExportPcbStats, Job,
    OdbCompression, StatsFormat, StatsUnits, JobBase, PosFormat, PosSide, PosUnits, ZerosFormat,
};
use crate::pcb::board::Board;
use crate::pcb::connectivity::build_connectivity;
use crate::project::project_file::ProjectFile;

use super::gendrill_excellon_writer::ExcellonWriter;
use super::gendrill_gerber_writer::GerberWriter;
use super::gendrill_writer_base::ZerosFmt;
use super::board_statistics_report::{board_statistics, BoardStatisticsOptions, Units};
use super::export_d356::Ipc356dWriter;
use super::export_gencad_writer::{write_gencad, GencadOptions};
use super::ipc2581::{write_ipc2581, Ipc2581Options};
use super::odb::write_odb;
use super::place_file_exporter::PlaceFileExporter;
use super::{archive, BoardFile, DateTime, Reporter, Severity};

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
        Job::ExportPcbPos(job) if job.format != PosFormat::Gerber => job_export_pos(job, &mut reporter),
        Job::ExportPcbIpcd356(job) => job_export_ipcd356(job, &mut reporter),
        Job::ExportPcbStats(job) => job_export_stats(job, &mut reporter),
        Job::ExportPcbGencad(job) => job_export_gencad(job, &mut reporter),
        Job::ExportPcbIpc2581(job) => job_export_ipc2581(job, &mut reporter),
        Job::ExportPcbOdb(job) => job_export_odb(job, &mut reporter),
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
        Ok(mut board) => {
            board.project_text_vars = project_text_vars(file);
            load_project_design_settings(&mut board, file);
            Some((board, BoardFile::new(&absolute(file))))
        }
        Err(error) => {
            reporter.report(format!("Failed to load board: {error}\n"), Severity::Error);
            None
        }
    }
}

/// `BOARD::SetProject`: unless the board file holds legacy design settings, the `.kicad_pro` gives them. Of these,
/// the exporters use only `rules.max_error` (`PARAM_SCALED`: a value outside 0.0001 mm to 1 mm takes the default).
fn load_project_design_settings(board: &mut Board, board_path: &Path) {
    if board.legacy_design_settings_loaded {
        return;
    }
    let Ok(text) = fs::read_to_string(board_path.with_extension("kicad_pro")) else { return };
    let Ok(project) = ProjectFile::parse(&text) else { return };
    let default = crate::pcb::shape::ARC_HIGH_DEF;
    let max_error = project.board_design_settings().rules.max_error.map_or(default, |mm| crate::geom::util::ki_round(mm * 1e6));
    board.design.max_error = if (100..=1_000_000).contains(&max_error) { max_error } else { default };
}

/// The text variables of the project that `SETTINGS_MANAGER::LoadProject` opens for the board: its `.kicad_pro`, else
/// a legacy `.pro` through `PROJECT_FILE::MigrateFromLegacy`.
fn project_text_vars(board_path: &Path) -> BTreeMap<String, String> {
    if let Ok(text) = fs::read_to_string(board_path.with_extension("kicad_pro")) {
        return ProjectFile::parse(&text).map(|file| file.text_variables()).unwrap_or_default();
    }
    fs::read_to_string(board_path.with_extension("pro")).map(|text| legacy_text_vars(&text)).unwrap_or_default()
}

fn legacy_text_vars(text: &str) -> BTreeMap<String, String> {
    let mut entries = BTreeMap::new();
    let mut in_section = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_section = line == "[text_variables]";
        } else if let Some((key, value)) = line.split_once('=').filter(|_| in_section) {
            entries.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    let mut vars = BTreeMap::new();
    for index in 1.. {
        let Some(entry) = entries.get(&index.to_string()) else { break };
        if let [name, value] = entry.split(':').collect::<Vec<_>>()[..] {
            vars.insert(name.to_string(), value.to_string());
        }
    }
    vars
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

/// The default output path of a single-file job: the board's name with `ext`, relative to the working directory.
fn output_file_path(base: &JobBase, board_file: &BoardFile, ext: &str) -> PathBuf {
    let mut base = base.clone();
    if base.output_path.is_empty() {
        base.working_output_path = format!("{}.{ext}", board_file.name());
    }
    full_output_path(&base)
}

fn job_export_ipcd356(job: &ExportPcbIpcd356, reporter: &mut Reporter) -> i32 {
    let Some((board, board_file)) = get_board(&job.filename, reporter) else { return ERR_INVALID_INPUT_FILE };
    let out_path = output_file_path(&job.base, &board_file, "d356");
    if !ensure_path_exists(&out_path, true) {
        reporter.report("Failed to create output directory\n", Severity::Error);
        return ERR_INVALID_OUTPUT_CONFLICT;
    }
    if Ipc356dWriter::new(&board, board_file).write(&out_path) {
        reporter.report("Successfully created IPC-D-356 file\n", Severity::Info);
        OK
    } else {
        reporter.report("Failed to create IPC-D-356 file\n", Severity::Error);
        ERR_INVALID_OUTPUT_CONFLICT
    }
}

fn job_export_gencad(job: &ExportPcbGencad, reporter: &mut Reporter) -> i32 {
    let Some((mut board, board_file)) = get_board(&job.filename, reporter) else { return ERR_INVALID_INPUT_FILE };
    let connectivity = build_connectivity(&mut board);
    let options = GencadOptions {
        flip_bottom_pads: job.flip_bottom_pads,
        use_unique_pins: job.use_unique_pins,
        use_individual_shapes: job.use_individual_shapes,
        store_origin_coords: job.store_origin_coords,
        offset: if job.use_drill_origin { board.design.aux_origin } else { Default::default() },
    };
    let out_path = output_file_path(&job.base, &board_file, "cad");
    if !ensure_path_exists(&out_path, true) {
        reporter.report("Failed to create output directory\n", Severity::Error);
        return ERR_INVALID_OUTPUT_CONFLICT;
    }
    if fs::write(&out_path, write_gencad(&mut board, &connectivity, &board_file, &options)).is_err() {
        reporter.report(format!("Failed to create file '{}'.\n", out_path.to_string_lossy()), Severity::Error);
        return ERR_UNKNOWN;
    }
    reporter.report("Successfully created genCAD file\n", Severity::Info);
    OK
}

/// The BOM revision that `DIALOG_EXPORT_2581::GenerateFile` passes: the job's, else the project's IPC-2581 BOM
/// revision, else its schematic revision.
fn ipc2581_bom_rev(job: &ExportPcbIpc2581, board_file: &BoardFile) -> String {
    if !job.bom_rev.is_empty() {
        return job.bom_rev.clone();
    }
    let project = fs::read_to_string(board_file.path.with_extension("kicad_pro")).ok().and_then(|text| ProjectFile::parse(&text).ok());
    let setting = |key: &str| {
        project.as_ref().and_then(|p| p.get(&format!("board.ipc2581.{key}"))).and_then(|v| v.as_str()).unwrap_or_default().to_string()
    };
    let bom_rev = setting("bom_rev");
    if bom_rev.is_empty() { setting("sch_revision") } else { bom_rev }
}

/// `JobExportIpc2581` with `DIALOG_EXPORT_2581::GenerateFile`.
fn job_export_ipc2581(job: &ExportPcbIpc2581, reporter: &mut Reporter) -> i32 {
    let Some((mut board, board_file)) = get_board(&job.filename, reporter) else { return ERR_INVALID_INPUT_FILE };
    let connectivity = build_connectivity(&mut board);
    let out_path = output_file_path(&job.base, &board_file, if job.compress { "zip" } else { "xml" });
    if !ensure_path_exists(&out_path, true) {
        reporter.report("Failed to create output directory\n", Severity::Error);
        return ERR_INVALID_OUTPUT_CONFLICT;
    }
    let options = Ipc2581Options {
        units: job.units,
        precision: job.precision,
        version: job.version,
        oem_ref: job.col_internal_id.clone(),
        mpn: job.col_mfg_pn.clone(),
        mfg: job.col_mfg.clone(),
        dist: job.col_dist.clone(),
        distpn: job.col_dist_pn.clone(),
        bom_rev: ipc2581_bom_rev(job, &board_file),
    };
    let now = DateTime::now();
    let (xml, messages) = write_ipc2581(&board, &connectivity, &board_file.name(), &options, &now);
    reporter.messages.extend(messages.messages);
    let bytes = if job.compress {
        let entry = out_path.with_extension("xml");
        let entry_name = entry.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        archive::zip(&[(&entry_name, xml.as_bytes())], &now)
    } else {
        xml.into_bytes()
    };
    if fs::write(&out_path, bytes).is_err() {
        reporter.report(
            format!(
                "Error generating IPC-2581 file '{}'.\nFailed to rename temporary file '{}.",
                out_path.to_string_lossy(),
                out_path.to_string_lossy()
            ),
            Severity::Error,
        );
        return ERR_UNKNOWN;
    }
    OK
}

/// `JobExportOdb` with `DIALOG_EXPORT_ODBPP::GenerateODBPPFiles`. The zones are not refilled before the export:
/// no zone filler is ported.
fn job_export_odb(job: &ExportPcbOdb, reporter: &mut Reporter) -> i32 {
    let Some((mut board, board_file)) = get_board(&job.filename, reporter) else { return ERR_INVALID_INPUT_FILE };
    let connectivity = build_connectivity(&mut board);
    let mut base = job.base.clone();
    if base.output_path.is_empty() {
        base.working_output_path = match job.compression_mode {
            OdbCompression::None => "odb".into(),
            OdbCompression::Zip => format!("{}-odb.zip", board_file.name()),
            OdbCompression::Tgz => format!("{}-odb.tgz", board_file.name()),
        };
    }
    let out_path = full_output_path(&base);
    let single_file = job.compression_mode != OdbCompression::None;
    if !ensure_path_exists(&out_path, single_file) {
        reporter.report(format!("Cannot create output directory '{}'.", out_path.to_string_lossy()), Severity::Error);
        return ERR_UNKNOWN;
    }
    let now = DateTime::now();
    let (tree, messages) = write_odb(&board, &connectivity, job.units, job.precision, &job.variant, &now);
    reporter.messages.extend(messages.messages);
    let entries = tree.walk_order();
    let written = match job.compression_mode {
        OdbCompression::None => entries.iter().all(|(path, data)| match data {
            None => fs::create_dir_all(out_path.join(path)).is_ok(),
            Some(data) => fs::write(out_path.join(path), data).is_ok(),
        }),
        OdbCompression::Zip => {
            let list: Vec<(&str, &[u8])> = entries.iter().map(|(path, data)| (path.as_str(), data.unwrap_or_default())).collect();
            fs::write(&out_path, archive::zip(&list, &now)).is_ok()
        }
        OdbCompression::Tgz => {
            let names: Vec<String> = entries.iter().map(|(path, _)| format!("odb/{path}")).collect();
            let list: Vec<(&str, &[u8])> = names.iter().zip(&entries).map(|(name, (_, data))| (name.as_str(), data.unwrap_or_default())).collect();
            let mtime = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
            fs::write(&out_path, archive::tgz(&list, mtime)).is_ok()
        }
    };
    if !written {
        reporter.report(format!("Error generating ODBPP files '{}'.", out_path.to_string_lossy()), Severity::Error);
    }
    if reporter.messages.iter().any(|(severity, _)| *severity == Severity::Error) {
        return ERR_UNKNOWN;
    }
    OK
}

/// The clearance of the `Default` net class in the project file next to the board, else `NETCLASS`'s default.
fn default_netclass_clearance(board_file: &BoardFile) -> i32 {
    let project = board_file.path.with_extension("kicad_pro");
    let clearance = fs::read_to_string(project)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|json| {
            json["net_settings"]["classes"]
                .as_array()?
                .iter()
                .find(|class| class["name"] == "Default")
                .and_then(|class| class["clearance"].as_f64())
        })
        .unwrap_or(0.2);
    crate::pcb::units::mm_to_iu(clearance)
}

fn job_export_stats(job: &ExportPcbStats, reporter: &mut Reporter) -> i32 {
    let Some((board, board_file)) = get_board(&job.filename, reporter) else { return ERR_INVALID_INPUT_FILE };
    let options = BoardStatisticsOptions {
        exclude_footprints_without_pads: job.exclude_footprints_without_pads,
        subtract_holes_from_board_area: job.subtract_holes_from_board_area,
        subtract_holes_from_copper_areas: job.subtract_holes_from_copper_areas,
    };
    let units = if job.units == StatsUnits::Mm { Units::Mm } else { Units::Inch };
    let json = job.format == StatsFormat::Json;
    let name = board_file.name();
    let report = board_statistics(&board, &options, default_netclass_clearance(&board_file), units, json, &name, &name);
    let mut base = job.base.clone();
    if base.output_path.is_empty() && base.working_output_path.is_empty() {
        base.working_output_path = format!("{name}_statistics.{}", if json { "json" } else { "rpt" });
    }
    let out_path = full_output_path(&base);
    if !ensure_path_exists(&out_path, true) {
        reporter.report("Failed to create output directory\n", Severity::Error);
        return ERR_INVALID_OUTPUT_CONFLICT;
    }
    if fs::write(&out_path, report).is_err() {
        reporter.report(format!("Failed to create file '{}'.\n", native(&out_path)), Severity::Error);
        return ERR_INVALID_OUTPUT_CONFLICT;
    }
    reporter.report(format!("Wrote board statistics to '{}'.\n", native(&out_path)), Severity::Action);
    OK
}

/// `wxFileName::GetFullPath` on Windows: native separators.
fn native(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) { text.replace('/', "\\") } else { text.into_owned() }
}

fn with_name(path: &Path, name: &str) -> PathBuf {
    let file = match path.extension() {
        Some(ext) => format!("{name}.{}", ext.to_string_lossy()),
        None => name.to_string(),
    };
    path.with_file_name(file)
}

fn job_export_pos(job: &ExportPcbPos, reporter: &mut Reporter) -> i32 {
    let Some((board, board_file)) = get_board(&job.filename, reporter) else { return ERR_INVALID_INPUT_FILE };
    let ext = match job.format {
        PosFormat::Ascii => "pos",
        PosFormat::Csv => "csv",
        PosFormat::Gerber => "gbr",
    };
    let out_path = output_file_path(&job.base, &board_file, ext);
    if !ensure_path_exists(&out_path, true) {
        reporter.report("Failed to create output directory\n", Severity::Error);
        return ERR_INVALID_OUTPUT_CONFLICT;
    }
    let base_name = out_path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let csv = job.format == PosFormat::Csv;
    let export_place_file = |front: bool, back: bool, path: &Path| -> bool {
        let mut exporter = PlaceFileExporter::new(
            &board,
            job.units == PosUnits::Mm,
            job.smd_only,
            job.exclude_footprints_with_th,
            job.exclude_dnp,
            job.exclude_bom,
            front,
            back,
            csv,
            job.use_drill_place_file_origin,
            job.negate_bottom_x,
        );
        exporter.set_variant(&job.variant);
        fs::write(path, exporter.gen_position_data()).is_ok()
    };
    if job.side == PosSide::Both && !job.single_file {
        for (front, back, label) in [(true, false, "front"), (false, true, "back")] {
            let mut name = PlaceFileExporter::decorate_filename(&base_name, front, back);
            if csv && !job.naked_filename {
                name.push_str("-pos");
            }
            let path = with_name(&out_path, &name);
            if !export_place_file(front, back, &path) {
                return ERR_INVALID_OUTPUT_CONFLICT;
            }
            reporter.report(format!("Wrote {label} position data to '{}'.\n", native(&path)), Severity::Action);
        }
    } else {
        let front = matches!(job.side, PosSide::Front | PosSide::Both);
        let back = matches!(job.side, PosSide::Back | PosSide::Both);
        let mut path = out_path.clone();
        if !job.naked_filename {
            let mut name = PlaceFileExporter::decorate_filename(&base_name, front, back);
            if csv {
                name.push_str("-pos");
            }
            path = with_name(&out_path, &name);
        }
        if !export_place_file(front, back, &path) {
            return ERR_INVALID_OUTPUT_CONFLICT;
        }
        reporter.report(format!("Wrote position data to '{}'.\n", native(&path)), Severity::Action);
    }
    OK
}
