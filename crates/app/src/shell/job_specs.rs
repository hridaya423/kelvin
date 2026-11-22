use super::palette::form::ExportSpec;
use super::{board_files, board_outputs, export_3d};

pub fn export_spec_of(job_type: &str) -> Option<&'static ExportSpec> {
    match job_type {
        "pcb_export_ipc2581" => Some(&board_files::IPC),
        "pcb_export_odb" => Some(&board_files::ODB),
        "pcb_export_gencad" => Some(&board_outputs::GENCAD),
        "pcb_export_3d" => Some(&export_3d::SPEC),
        _ => None,
    }
}
