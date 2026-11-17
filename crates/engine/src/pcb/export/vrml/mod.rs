// Port of KiCad 10.0.8 pcbnew/pcbnew_jobs_handler.cpp (JobExportStep for the VRML format).

pub mod exporter_vrml;
pub mod layer_contours;
pub mod libtess;
pub mod vrml_layer;

use std::fs;

use crate::jobs::{ExportPcb3d, VrmlUnits};
use crate::pcb::board::Board;
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::model3d::board_centre_mm;
use crate::project::project_file::ProjectFile;

use super::jobs::{ensure_path_exists, full_output_path, get_board, ERR_INVALID_INPUT_FILE, ERR_INVALID_OUTPUT_CONFLICT, ERR_UNKNOWN, OK};
use super::{ExportError, Reporter, Severity};
use exporter_vrml::{BoardScene, ExporterPcbVrml, VrmlOptions};

/// `EXPORTER_PCB_VRML::ExportVRML_File` on the board as `getBoard` loads it: `BOARD::SetProject` takes the maximum arc
/// error from the project. Without `origin_mm`, the origin is the centre of the board-edge box.
pub fn export_board_scene(
    board: &Board,
    project: Option<&ProjectFile>,
    mm_to_wrml_unit: f64,
    origin_mm: Option<(f64, f64)>,
    reporter: &mut Reporter,
) -> Result<BoardScene, ExportError> {
    let mut board = board.clone();
    board.design.max_error = BoardDesignSettings::load(project, &board).max_error;
    let (x_ref, y_ref) = origin_mm.unwrap_or_else(|| board_centre_mm(&board));
    let connectivity = ConnectivityData::build(&mut board);
    ExporterPcbVrml::new(&board, &connectivity).export(&VrmlOptions { mm_to_wrml_unit, x_ref, y_ref }, reporter)
}

/// `JobExportStep` with `FORMAT::VRML`, for a board without footprint 3D models.
pub fn job_export_vrml(job: &ExportPcb3d, reporter: &mut Reporter) -> i32 {
    let Some((board, board_file)) = get_board(&job.filename, reporter) else { return ERR_INVALID_INPUT_FILE };
    let mut base = job.base.clone();
    if base.output_path.is_empty() {
        base.working_output_path = format!("{}.wrl", board_file.name());
    }
    let out_path = full_output_path(&base);
    if !ensure_path_exists(&out_path, true) {
        reporter.report("Failed to create output directory\n", Severity::Error);
        return ERR_INVALID_OUTPUT_CONFLICT;
    }
    let scale = match job.vrml_units {
        VrmlUnits::Mm => 1.0,
        VrmlUnits::Meters => 0.001,
        VrmlUnits::Tenths => 10.0 / 25.4,
        VrmlUnits::Inch => 1.0 / 25.4,
    };
    let project = fs::read_to_string(board_file.path.with_extension("kicad_pro")).ok().and_then(|text| ProjectFile::parse(&text).ok());
    let origin = job.has_user_origin.then(|| (job.origin_x.0 / 1e6, job.origin_y.0 / 1e6));
    match export_board_scene(&board, project.as_ref(), scale, origin, reporter) {
        Ok(scene) => {
            let _ = fs::write(&out_path, scene.scene.write_vrml());
            reporter.report(format!("Successfully exported VRML to {}", out_path.to_string_lossy()), Severity::Info);
            OK
        }
        Err(error) => {
            reporter.report(error.message, Severity::Error);
            reporter.report("Error exporting VRML", Severity::Error);
            ERR_UNKNOWN
        }
    }
}
