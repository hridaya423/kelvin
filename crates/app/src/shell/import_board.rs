// Port of KiCad 10.0.8 pcbnew/files.cpp (BOARD_EDITOR_CONTROL::OpenNonKicadBoard, AskLoadBoardFileName): File > Import > Non-KiCad Board File as the form of the board import into the open project.

use std::path::{Path, PathBuf};

use kelvin_engine::core::{ArgDef, Engine, project_op};
use serde_json::{Value, json};

use super::palette::form::{ExportSpec, Form, JobSpec, Runner, always, no_preview};
use super::State;
use super::palette::ImportLayers;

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

fn run(engine: &Engine, values: &Value, source: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let project = engine.project.as_ref().ok_or("Open a project first.")?.path.clone();
    let source = std::path::absolute(source).map_err(|error| error.to_string())?;
    let mut args = json!({ "project": project, "input": source });
    for key in ["layer_mapping", "keep_kicad_layer_names"] {
        if let Some(value) = values.get(key) {
            args[key] = value.clone();
        }
    }
    let result = project_op("project.import_board", &args).map_err(|error| error.to_string())?;
    let log = result["log"].as_array().into_iter().flatten().filter_map(|line| line.as_str().map(str::to_owned)).collect();
    Ok((vec![project.to_string_lossy().into_owned()], log))
}

pub(super) fn wants_layer_dialog(s: &mut State) -> bool {
    let Some(export) = s.palette.form.as_ref().and_then(|form| form.export.as_ref()) else { return false };
    if export.spec.job.map(|job| job.name) != Some(JOB.name) || s.ui.advanced.import_skip_layer_mapping {
        return false;
    }
    let file = PathBuf::from(export.path.text.trim());
    if file.as_os_str().is_empty() || s.palette.import_layers.as_ref().is_some_and(|pending| pending.file == file && pending.chosen.is_some()) {
        return false;
    }
    let Some(engine) = s.engine.as_ref() else { return false };
    let Ok(input) = std::path::absolute(&file) else { return false };
    let Ok(listed) = engine.query("board.import_layers", &json!({ "input": input })) else { return false };
    let layers = listed["layers"].as_array().cloned().unwrap_or_default();
    if layers.is_empty() {
        return false;
    }
    s.palette.import_layers = Some(ImportLayers { file, layers, chosen: None });
    crate::dialogs::open(s, &crate::dialogs::pcb::IMPORTED_LAYERS);
    true
}

pub(super) fn add_layer_mapping(pending: &mut Option<ImportLayers>, file: &Path, args: &mut Value, saved_keep: bool) {
    args["keep_kicad_layer_names"] = Value::Bool(saved_keep);
    if !pending.as_ref().is_some_and(|pending| pending.file == file) {
        return;
    }
    let Some((mapping, keep)) = pending.take().and_then(|pending| pending.chosen) else { return };
    args["layer_mapping"] = mapping;
    args["keep_kicad_layer_names"] = Value::Bool(keep);
}

pub(super) fn layers_settled(s: &mut State, args: &Value) {
    let Some(pending) = s.palette.import_layers.as_mut() else { return };
    let keep = args["keep_kicad_layer_names"].as_bool().unwrap_or(false);
    pending.chosen = Some((args["layers"].clone(), keep));
    let file = pending.file.clone();
    s.ui.pcbnew.import_keep_kicad_layer_names = keep;
    crate::dialogs::save_app_settings(kelvin_engine::settings::pcbnew_settings::new_pcbnew_settings, &s.ui.pcbnew);
    s.palette.form = None;
    s.open_non_kicad_board();
    if let Some(export) = s.palette.form.as_mut().and_then(|form| form.export.as_mut()) {
        export.path = rune::TextEdit::new(file.to_string_lossy().as_ref());
    }
    super::palette::form::check(s);
    super::palette::form_export::run(s);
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

    pub fn layers(s: &mut State) {
        open(s);
        if let Some(export) = s.palette.form.as_mut().and_then(|f| f.export.as_mut()) {
            export.path = TextEdit::new(crate::test_ref::corpus("kicad/qa/data/pcbnew/plugins/altium/eDP_adapter_dvt1_source/eDP_adapter_dvt1.PcbDoc"));
        }
        form::check(s);
        form::apply(s);
    }

    pub fn eagle(s: &mut State) {
        open(s);
        if let Some(export) = s.palette.form.as_mut().and_then(|f| f.export.as_mut()) {
            export.path = TextEdit::new(crate::test_ref::corpus("kicad/qa/data/pcbnew/plugins/eagle/eagle-import-testfile.brd"));
        }
        form::check(s);
    }
}
