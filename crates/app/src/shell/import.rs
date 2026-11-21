// Port of KiCad 10.0.8 eeschema/files-io.cpp (SCH_EDIT_FRAME::OnImportProject, importFile): File > Import > Non-KiCad Schematic as the form of the schematic import into the open project.

use std::path::Path;

use kelvin_engine::core::{ArgDef, ArgKind, Engine, project_op};
use kelvin_engine::import::pads::sch_io::can_read_schematic_file as pads_can_read;
use kelvin_engine::import::schematic_format::{SchematicFileType, guess_schematic_file_type};
use serde_json::{Value, json};

use super::palette::form::{ExportSpec, Form, JobSpec, always, no_preview, Runner};
use super::{State, View};

const ARGS: [ArgDef; 1] = [ArgDef::new("show_import_issues", ArgKind::Bool, "Shows the messages of the loader when the import is done.").default("true")];

const JOB: JobSpec = JobSpec {
    title: "Import Non-KiCad Schematic",
    name: "project.import_schematic",
    args: &ARGS,
    output: "Schematic to import",
    output_note: "",
    default_output: |_| Some(String::new()),
    notice,
    run: Runner::Now(run),
    opens: true,
    report: "Report",
    options: |_| Vec::new(),
    file: true,
    verb: "Import",
    placeholder: "Path of the schematic file",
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
    about: "Reads an Altium, CADSTAR, Eagle or PADS Logic schematic into the open project. The format comes from the file.",
    labels: &[("show_import_issues", "Show import issues")],
    choices: &[],
};

fn notice(engine: &Engine) -> Option<String> {
    let schematic = engine.design().schematic.as_ref()?;
    let root = schematic.screens.first()?;
    (!root.screen.items.is_empty()).then(|| "This operation replaces the contents of the current schematic, which will be permanently lost.".to_owned())
}

fn run(engine: &Engine, args: &Value, source: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let project = engine.project.as_ref().ok_or("Open a project first.")?.path.clone();
    let source = std::path::absolute(source).map_err(|error| error.to_string())?;
    if !source.is_file() {
        return Err(format!("No loader can read the specified file: '{}'.", source.display()));
    }
    if std::fs::File::open(&source).is_err() {
        return Err(format!("Insufficient permissions to read file '{}'.", source.display()));
    }
    let guessed = guess_schematic_file_type(&source).ok_or_else(|| format!("No loader can read the specified file: '{}'.", source.display()))?;
    let kind = if guessed == SchematicFileType::Ltspice && pads_can_read(&source) { SchematicFileType::Pads } else { guessed };
    match kind {
        SchematicFileType::Altium | SchematicFileType::CadstarArchive | SchematicFileType::Eagle | SchematicFileType::Pads => {}
        SchematicFileType::Kicad | SchematicFileType::Legacy => return Err("This is a KiCad schematic. Open it from the project tree; the import reads the schematics of other tools.".to_owned()),
        SchematicFileType::Easyeda | SchematicFileType::EasyedaPro | SchematicFileType::Geda | SchematicFileType::Ltspice => {
            return Err(format!("Kelvin has no loader for {} schematics yet.", kind.title()));
        }
    }
    let result = project_op("project.import_schematic", &json!({ "project": project, "format": kind.name(), "input": source })).map_err(|error| error.to_string())?;
    let shown = args["show_import_issues"].as_bool().unwrap_or(true);
    let log = if shown { result["log"].as_array().into_iter().flatten().filter_map(|line| line.as_str().map(str::to_owned)).collect() } else { Vec::new() };
    Ok((vec![project.to_string_lossy().into_owned()], log))
}

impl State {
    pub(super) fn import_non_kicad_schematic(&mut self) {
        if self.ui.view != View::Schematic {
            self.toast("Import", "Import works in the schematic editor.", false);
            return;
        }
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
        s.set_view(View::Schematic);
        s.import_non_kicad_schematic();
    }

    fn enter_path(s: &mut State, path: &str) {
        open(s);
        if let Some(export) = s.palette.form.as_mut().and_then(|f| f.export.as_mut()) {
            export.path = TextEdit::new(path);
        }
        form::check(s);
        form::enter(s);
    }

    pub fn refused(s: &mut State) {
        enter_path(s, "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    }

    pub fn report(s: &mut State) {
        enter_path(s, "D:/kelvin/ref/kicad/qa/data/eeschema/plugins/altium/issue22943/1_cover.SchDoc");
    }

    pub fn done(s: &mut State) {
        report(s);
        form::close(s);
    }

    pub fn unsupported(s: &mut State) {
        enter_path(s, "D:/kelvin/ref/kicad/qa/data/eeschema/io/geda/bezier_test.sch");
    }
}
