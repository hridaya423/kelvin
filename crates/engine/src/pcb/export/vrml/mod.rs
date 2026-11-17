// Port of KiCad 10.0.8 pcbnew/pcbnew_jobs_handler.cpp (JobExportStep for the VRML format).

pub mod exporter_vrml;
pub mod layer_contours;
pub mod libtess;
pub mod vrml_layer;

use std::fs;

use crate::jobs::{ExportPcb3d, VrmlUnits};
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::model3d::board_centre_mm;

use super::jobs::{ensure_path_exists, full_output_path, get_board, ERR_INVALID_INPUT_FILE, ERR_INVALID_OUTPUT_CONFLICT, ERR_UNKNOWN, OK};
use super::{Reporter, Severity};
use exporter_vrml::{ExporterPcbVrml, VrmlOptions};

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
    let (x_ref, y_ref) = if job.has_user_origin { (job.origin_x.0 / 1e6, job.origin_y.0 / 1e6) } else { board_centre_mm(&board) };
    let mut connected = board.clone();
    let connectivity = ConnectivityData::build(&mut connected);
    let exported = ExporterPcbVrml::new(&board, &connectivity).export(&VrmlOptions { mm_to_wrml_unit: scale, x_ref, y_ref }, reporter);
    match exported {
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
