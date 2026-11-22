use std::path::{Path, PathBuf};

use kelvin_engine::jobs::{ExportPcbDrill, ExportPcbGerbers, Job};
use kelvin_engine::pcb::export::jobs::run as run_export;
use kelvin_engine::pcb::plot::jobs::run as run_plot;

use crate::shell::State;

fn plot(board: &Path, directory: &Path) -> Vec<PathBuf> {
    let (board, output) = (board.to_string_lossy().into_owned(), directory.to_string_lossy().into_owned());
    let mut gerbers = ExportPcbGerbers::default();
    gerbers.plot.filename = board.clone();
    gerbers.base.set_configured_output_path(&output);
    run_plot(&Job::ExportPcbGerbers(gerbers));
    let mut drill = ExportPcbDrill::default();
    drill.filename = board;
    drill.base.set_configured_output_path(&output);
    run_export(&Job::ExportPcbDrill(drill));
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| !extension.eq_ignore_ascii_case("gbrjob")))
        .collect();
    files.sort();
    files
}

pub struct ScratchDirectory(pub PathBuf);

impl Drop for ScratchDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl State {
    pub fn open_plotted_board_in_gerber_viewer(&mut self, project: &Path) {
        let directory = std::env::temp_dir().join(format!("kelvin-gerber-scene-{}", std::process::id()));
        self.gerbview.scratch = None;
        let _ = std::fs::remove_dir_all(&directory);
        let files = plot(&project.with_extension("kicad_pcb"), &directory);
        self.gerbview.scratch = Some(ScratchDirectory(directory));
        self.queue_gerbers(files);
        if rune::is_headless() {
            self.gerbview.scratch = None;
        }
    }
}
