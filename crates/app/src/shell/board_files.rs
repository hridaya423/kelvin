// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_export_2581.cpp (DIALOG_EXPORT_2581) and pcbnew/dialogs/dialog_export_odbpp.cpp (DIALOG_EXPORT_ODBPP) and pcbnew/dialogs/dialog_export_step.cpp (DIALOG_EXPORT_STEP): Export IPC-2581, Export ODB++ and Export 3D Model as the argument forms of their jobs.

use std::path::Path;

use kelvin_engine::core::{ArgDef, ArgKind, Engine};
use kelvin_engine::jobs::{ExportPcbIpc2581, ExportPcbOdb, Job};
use kelvin_engine::pcb::export::jobs::run as run_export_job;
use serde_json::Value;

use super::job_run;
use super::keymap::Action;
use super::palette::form::{ExportSpec, Form, JobSpec, always, no_preview, Runner, Task};
use super::State;

const IPC_ARGS: [ArgDef; 10] = [
    ArgDef::new("units", ArgKind::Text, "").values(&["mm", "in"]).default("\"mm\""),
    ArgDef::new("version", ArgKind::Text, "").values(&["C", "B"]).default("\"C\""),
    ArgDef::new("precision", ArgKind::Integer, "Digits after the decimal point").default("6"),
    ArgDef::new("compress", ArgKind::Bool, "Writes a zip archive that holds the XML file").default("false"),
    ArgDef::new("field_bom_map.internal_id", ArgKind::Text, "The symbol field that holds your internal part number"),
    ArgDef::new("field_bom_map.mfg_pn", ArgKind::Text, "The symbol field that holds the manufacturer part number"),
    ArgDef::new("field_bom_map.mfg", ArgKind::Text, "The symbol field that holds the manufacturer"),
    ArgDef::new("field_bom_map.dist_pn", ArgKind::Text, "The symbol field that holds the distributor part number"),
    ArgDef::new("field_bom_map.dist", ArgKind::Text, "The symbol field that holds the distributor"),
    ArgDef::new("bom_rev", ArgKind::Text, "The revision of the bill of materials in the file"),
];

const IPC_JOB: JobSpec = JobSpec {
    title: "Export IPC-2581",
    name: "pcb.export_ipc2581",
    args: &IPC_ARGS,
    output: "Output file",
    output_note: "",
    default_output: ipc_file,
    notice,
    run: Runner::Worker(run_ipc),
    opens: false,
    report: "",
    file: true,
    options: super::fab_board::no_options,
    verb: "Export",
    placeholder: "Path of the file to write",
    preview: no_preview,
    suffix: ipc_suffix,
    asks_before_replacing: None,
    extras: None,
};

pub(super) const IPC: ExportSpec = ExportSpec {
    shown: always,
    job: Some(&IPC_JOB),
    query: "",
    files: &[],
    initial: &[],
    about: "Writes the board as one IPC-2581 file for a fab that takes a single data package.",
    labels: &[
        ("units", "Units"),
        ("version", "Standard version"),
        ("precision", "Precision"),
        ("compress", "Compress the output"),
        ("field_bom_map.internal_id", "Internal ID field"),
        ("field_bom_map.mfg_pn", "Manufacturer part number field"),
        ("field_bom_map.mfg", "Manufacturer field"),
        ("field_bom_map.dist_pn", "Distributor part number field"),
        ("field_bom_map.dist", "Distributor field"),
        ("bom_rev", "BOM revision"),
    ],
    choices: &[("units", &["Millimeters", "Inches"]), ("version", &["C", "B"])],
};

const ODB_ARGS: [ArgDef; 4] = [
    ArgDef::new("units", ArgKind::Text, "").values(&["mm", "in"]).default("\"mm\""),
    ArgDef::new("precision", ArgKind::Integer, "Digits after the decimal point").default("4"),
    ArgDef::new("compression", ArgKind::Text, "").values(&["zip", "tgz", "none"]).default("\"zip\""),
    ArgDef::new("check_zones", ArgKind::Bool, "Fills the zones again before the export").default("false"),
];

const ODB_JOB: JobSpec = JobSpec {
    title: "Export ODB++",
    name: "pcb.export_odb",
    args: &ODB_ARGS,
    output: "Output",
    output_note: "A file for zip and tgz; a folder for none.",
    default_output: odb_output,
    notice,
    run: Runner::Worker(run_odb),
    opens: false,
    report: "",
    file: true,
    options: super::fab_board::no_options,
    verb: "Export",
    placeholder: "Path of the file or folder to write",
    preview: no_preview,
    suffix: |_| None,
    asks_before_replacing: None,
    extras: None,
};

pub(super) const ODB: ExportSpec = ExportSpec {
    shown: always,
    job: Some(&ODB_JOB),
    query: "",
    files: &[],
    initial: &[],
    about: "Writes the board as an ODB++ data package for a fab that takes ODB++.",
    labels: &[("units", "Units"), ("precision", "Precision"), ("compression", "Output compression"), ("check_zones", "Check zone fills before the export")],
    choices: &[("units", &["Millimeters", "Inches"]), ("compression", &["ZIP", "TGZ", "None"])],
};

fn board_of(engine: &Engine) -> Option<&Path> {
    engine.design().board.as_ref().map(|(path, _)| path.as_path())
}

fn ipc_suffix(values: &Value) -> Option<&'static str> {
    Some(if values["compress"].as_bool() == Some(true) { "zip" } else { "xml" })
}

fn ipc_file(engine: &Engine) -> Option<String> {
    Some(board_of(engine)?.with_extension("xml").to_string_lossy().into_owned())
}

fn odb_output(engine: &Engine) -> Option<String> {
    let board = board_of(engine)?;
    let stem = board.file_stem()?.to_string_lossy().into_owned();
    Some(board.with_file_name(format!("{stem}-odb.zip")).to_string_lossy().into_owned())
}

fn notice(engine: &Engine) -> Option<String> {
    super::plot::unsaved(engine).then(|| "Unsaved changes are not in the file: save first.".to_owned())
}

fn run_ipc(engine: &Engine, args: &Value, file: &Path) -> Result<Task, String> {
    let board = board_of(engine).ok_or("The project has no board.")?;
    let mut job = ExportPcbIpc2581::default();
    job.read_params(args).map_err(|error| error.to_string())?;
    job.filename = board.to_string_lossy().into_owned();
    job.base.output_path = file.to_string_lossy().into_owned();
    let file = file.to_path_buf();
    Ok(Box::new(move || {
        let outcome = run_export_job(&Job::ExportPcbIpc2581(job)).ok_or("The IPC-2581 job is not run here.")?;
        job_run::finish(outcome, file.parent().unwrap_or(&file), job_run::started(), Some(&file))
    }))
}

fn run_odb(engine: &Engine, args: &Value, output: &Path) -> Result<Task, String> {
    let board = board_of(engine).ok_or("The project has no board.")?;
    let mut job = ExportPcbOdb::default();
    job.read_params(args).map_err(|error| error.to_string())?;
    job.filename = board.to_string_lossy().into_owned();
    job.base.output_path = output.to_string_lossy().into_owned();
    let output = output.to_path_buf();
    Ok(Box::new(move || {
        let outcome = run_export_job(&Job::ExportPcbOdb(job)).ok_or("The ODB++ job is not run here.")?;
        job_run::finish(outcome, output.parent().unwrap_or(&output), job_run::started(), Some(&output))
    }))
}

fn spec_of(action: Action) -> Option<&'static ExportSpec> {
    match action {
        Action::ExportIpc2581 => Some(&IPC),
        Action::ExportOdb => Some(&ODB),
        _ => None,
    }
}

impl State {
    pub(super) fn board_files(&mut self, action: Action) {
        let Some(spec) = spec_of(action) else { return };
        let Some(form) = Form::of_export(self, spec) else {
            self.toast(spec.job.map_or("Export", |job| job.title), "The project has no board.", false);
            return;
        };
        self.ui.palette_open = true;
        self.palette.form = Some(form);
    }
}

pub mod scenes {
    use super::super::{State, View};
    use super::Action;

    pub fn ipc2581(s: &mut State) {
        s.set_view(View::Board);
        s.board_files(Action::ExportIpc2581);
    }

    pub fn odb(s: &mut State) {
        s.set_view(View::Board);
        s.board_files(Action::ExportOdb);
    }
}
