// Port of the files that KiCad 10.0.8 common/settings/settings_manager.cpp (LoadProject, RegisterSettings) leaves
// beside a project that a job loaded.

use std::fs;
use std::path::Path;

use crate::pcb::export::jobs::absolute;

use super::Job;

const DEFAULT_LOCAL_SETTINGS: &str = include_str!("default.kicad_prl");

/// The board or schematic file that a job loads, which opens the project of that name.
pub fn input_file(job: &Job) -> Option<&str> {
    match job {
        Job::PcbDrc(job) => Some(&job.rc.filename),
        Job::SchErc(job) => Some(&job.rc.filename),
        Job::PcbRender(job) => Some(&job.filename),
        Job::PcbUpgrade(job) => Some(&job.filename),
        Job::SchUpgrade(job) => Some(&job.filename),
        Job::ExportPcbGerbers(job) => Some(&job.plot.filename),
        Job::ExportPcbDxf(job) => Some(&job.plot.filename),
        Job::ExportPcbPdf(job) => Some(&job.plot.filename),
        Job::ExportPcbPs(job) => Some(&job.plot.filename),
        Job::ExportPcbSvg(job) => Some(&job.plot.filename),
        Job::ExportPcbHpgl(job) => Some(&job.plot.filename),
        Job::ExportPcbDrill(job) => Some(&job.filename),
        Job::ExportPcb3d(job) => Some(&job.filename),
        Job::ExportPcbGencad(job) => Some(&job.filename),
        Job::ExportPcbIpc2581(job) => Some(&job.filename),
        Job::ExportPcbIpcd356(job) => Some(&job.filename),
        Job::ExportPcbOdb(job) => Some(&job.filename),
        Job::ExportPcbPos(job) => Some(&job.filename),
        Job::ExportPcbStats(job) => Some(&job.filename),
        Job::ExportSchPlot(job) => Some(&job.plot.filename),
        Job::ExportSchBom(job) => Some(&job.filename),
        Job::ExportSchNetlist(job) => Some(&job.filename),
        Job::ExportSchPythonBom(job) => Some(&job.filename),
        _ => None,
    }
}

/// What opening the project of `input` leaves on disk: when the `.kicad_pro` exists and the `.kicad_prl` does not, the
/// manager registers the local settings and saves their defaults.
pub fn open_project(input: &str) {
    let project = absolute(Path::new(input)).with_extension("kicad_pro");
    let local_settings = project.with_extension("kicad_prl");
    if !project.is_file() || local_settings.exists() {
        return;
    }
    let name = project.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let _ = fs::write(local_settings, DEFAULT_LOCAL_SETTINGS.replace("{name}", &name));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_name_their_file() {
        let text = DEFAULT_LOCAL_SETTINGS.replace("{name}", "demo");
        assert!(text.contains("\"filename\": \"demo.kicad_prl\""));
        assert!(serde_json::from_str::<serde_json::Value>(&text).is_ok());
    }
}
