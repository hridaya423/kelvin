// Port of KiCad 10.0.8 eeschema/files-io.cpp (SCH_EDIT_FRAME::OnImportProject, importFile) and kicad/import_project.cpp (KICAD_MANAGER_FRAME::ImportNonKiCadProject): File > Import > Non-KiCad Schematic as the form of the project import, for the Eagle files that the engine reads.

use std::path::Path;

use kelvin_engine::core::{Engine, project_op};
use serde_json::{Value, json};

use super::palette::form::{ExportSpec, Form, JobSpec, always};
use super::plot::unsaved;
use super::{State, View};

const JOB: JobSpec = JobSpec {
    title: "Import Non-KiCad Schematic",
    name: "project.import",
    args: &[],
    output: "Schematic to import",
    output_note: "An Eagle .sch file; its .brd of the same name comes with it.",
    default_output: |_| Some(String::new()),
    notice,
    run,
    opens: true,
    options: |_| Vec::new(),
    file: true,
    verb: "Import",
    placeholder: "Path of the .sch file",
};

const SPEC: ExportSpec = ExportSpec {
    shown: always,
    job: Some(&JOB),
    query: "",
    files: &[],
    initial: &[],
    about: "Reads an Eagle schematic, and its board if there is one, into a new project beside the file, and opens the project.",
    labels: &[],
    choices: &[],
};

fn notice(engine: &Engine) -> Option<String> {
    unsaved(engine).then(|| "Unsaved changes of this project are lost when the new project opens.".to_owned())
}

fn run(_: &Engine, _: &Value, source: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    if source.extension().is_none_or(|extension| !extension.eq_ignore_ascii_case("sch")) || !source.is_file() {
        return Err("No loader can read the specified file. The import reads Eagle .sch files.".to_owned());
    }
    let args = json!({ "format": "eagle", "input": source, "path": source.with_extension("kicad_pro"), "create_folder": false });
    let result = project_op("project.import", &args).map_err(|error| error.to_string())?;
    let project = result["project"].as_str().unwrap_or_default().to_owned();
    let messages = result["log"].as_array().map_or(0, Vec::len);
    let notes = if messages == 0 { Vec::new() } else { vec![format!("The import wrote {messages} messages to its log.")] };
    Ok((vec![project], notes))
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

    pub fn refused(s: &mut State) {
        open(s);
        if let Some(export) = s.palette.form.as_mut().and_then(|f| f.export.as_mut()) {
            export.path = TextEdit::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        }
        form::check(s);
        form::enter(s);
    }
}
