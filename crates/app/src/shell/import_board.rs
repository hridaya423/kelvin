// Port of KiCad 10.0.8 pcbnew/files.cpp (BOARD_EDITOR_CONTROL::OpenNonKicadBoard, AskLoadBoardFileName): File > Import > Non-KiCad Board File as the form of the board import into the open project.

use std::path::Path;

use kelvin_engine::core::{ArgDef, Engine, project_op};
use serde_json::{Value, json};

use super::palette::form::{ExportSpec, Form, JobSpec, Runner, always, no_preview};
use super::State;

const ARGS: [ArgDef; 0] = [];

const JOB: JobSpec = JobSpec {
    title: "Import Non-KiCad Board File",
    name: "project.import_board",
    args: &ARGS,
    output: "Board to import",
    output_note: "",
    default_output: |_| Some(String::new()),
    notice,
    run: Runner::Now(run),
    opens: true,
    report: "Report",
    options: |_| Vec::new(),
    file: true,
    verb: "Import",
    placeholder: "Path of the board file",
    preview: no_preview,
    suffix: |_| None,
    asks_before_replacing: None,
    extras: None,
};

const SPEC: ExportSpec = ExportSpec {
    shown: always,
    job: Some(&JOB),
    query: "",
    files: &[],
    initial: &[],
    about: "Replaces the board of the open project with a board that Allegro, Altium Designer, Altium Circuit Maker, Altium Circuit Studio, CADSTAR, EasyEDA Std, EasyEDA Pro, Eagle, Fabmaster, gEDA PCB, P-CAD, PADS or SolidWorks wrote. The format comes from the file.",
    labels: &[],
    choices: &[],
};

fn notice(engine: &Engine) -> Option<String> {
    let (_, board) = engine.design().board.as_ref()?;
    let used = !board.footprints.is_empty() || !board.tracks.is_empty() || !board.zones.is_empty() || !board.drawings.is_empty();
    used.then(|| "This operation replaces the contents of the current board, which will be permanently lost.".to_owned())
}

fn run(engine: &Engine, _: &Value, source: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let project = engine.project.as_ref().ok_or("Open a project first.")?.path.clone();
    let source = std::path::absolute(source).map_err(|error| error.to_string())?;
    let result = project_op("project.import_board", &json!({ "project": project, "input": source })).map_err(|error| error.to_string())?;
    let log = result["log"].as_array().into_iter().flatten().filter_map(|line| line.as_str().map(str::to_owned)).collect();
    Ok((vec![project.to_string_lossy().into_owned()], log))
}

impl State {
    pub(super) fn open_non_kicad_board(&mut self) {
        let Some(form) = Form::of_export(self, &SPEC) else {
            self.toast("Import", "Open a project first.", false);
            return;
        };
        self.ui.palette_open = true;
        self.palette.form = Some(form);
    }
}

pub mod scenes {
    use rune::TextEdit;

    use super::super::palette::form;
    use super::super::{State, View};

    pub fn open(s: &mut State) {
        s.set_view(View::Board);
        s.open_non_kicad_board();
    }

    pub fn eagle(s: &mut State) {
        open(s);
        if let Some(export) = s.palette.form.as_mut().and_then(|f| f.export.as_mut()) {
            export.path = TextEdit::new("D:/kelvin/ref/kicad/qa/data/pcbnew/plugins/eagle/eagle-import-testfile.brd");
        }
        form::check(s);
    }
}
