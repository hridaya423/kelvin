// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_export_2581.cpp (DIALOG_EXPORT_2581) and pcbnew/dialogs/dialog_export_odbpp.cpp (DIALOG_EXPORT_ODBPP) and pcbnew/dialogs/dialog_export_step.cpp (DIALOG_EXPORT_STEP): Export IPC-2581, Export ODB++ and Export 3D Model as the argument forms of their jobs.

use std::path::Path;

use kelvin_engine::core::{ArgDef, ArgKind, Engine};
use kelvin_engine::jobs::{ExportPcb3d, ExportPcbIpc2581, ExportPcbOdb, Job};
use kelvin_engine::pcb::export::jobs::run as run_export_job;
use serde_json::{Value, json};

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
};

const IPC: ExportSpec = ExportSpec {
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
};

const ODB: ExportSpec = ExportSpec {
    shown: always,
    job: Some(&ODB_JOB),
    query: "",
    files: &[],
    initial: &[],
    about: "Writes the board as an ODB++ data package for a fab that takes ODB++.",
    labels: &[("units", "Units"), ("precision", "Precision"), ("compression", "Output compression"), ("check_zones", "Check zone fills before the export")],
    choices: &[("units", &["Millimeters", "Inches"]), ("compression", &["Zip", "Tar gzip", "None"])],
};

const MODEL_ARGS: [ArgDef; 20] = [
    ArgDef::new("format", ArgKind::Text, "").values(&["step", "stpz", "brep", "xao", "glb", "ply", "stl", "u3d", "pdf"]).default("\"step\""),
    ArgDef::new("origin", ArgKind::Text, "The point of the board that becomes the origin of the model").values(&["board", "grid", "drill", "user"]).default("\"board\""),
    ArgDef::new("user_origin.x", ArgKind::Number, "In millimeters").default("0"),
    ArgDef::new("user_origin.y", ArgKind::Number, "In millimeters").default("0"),
    ArgDef::new("board_only", ArgKind::Bool, "Leaves out all the components").default("false"),
    ArgDef::new("include_unspecified", ArgKind::Bool, "").default("true"),
    ArgDef::new("include_dnp", ArgKind::Bool, "").default("true"),
    ArgDef::new("subst_models", ArgKind::Bool, "Takes a STEP model for a footprint that has only a VRML model").default("true"),
    ArgDef::new("export_board_body", ArgKind::Bool, "").default("true"),
    ArgDef::new("export_components", ArgKind::Bool, "").default("true"),
    ArgDef::new("export_tracks", ArgKind::Bool, "").default("false"),
    ArgDef::new("export_pads", ArgKind::Bool, "").default("false"),
    ArgDef::new("export_zones", ArgKind::Bool, "").default("false"),
    ArgDef::new("export_inner_copper", ArgKind::Bool, "").default("false"),
    ArgDef::new("export_silkscreen", ArgKind::Bool, "").default("false"),
    ArgDef::new("export_soldermask", ArgKind::Bool, "").default("false"),
    ArgDef::new("fuse_shapes", ArgKind::Bool, "Fuses the copper shapes of one net into one solid").default("false"),
    ArgDef::new("fill_all_vias", ArgKind::Bool, "").default("false"),
    ArgDef::new("net_filter", ArgKind::Text, "Nets to export, with * as a wildcard"),
    ArgDef::new("component_filter", ArgKind::Text, "References of the components to export, separated by commas"),
];

const MODEL_JOB: JobSpec = JobSpec {
    title: "Export 3D Model",
    name: "pcb.export_3d",
    args: &MODEL_ARGS,
    output: "Output folder",
    output_note: "Absolute, or relative to the board file. Created when it does not exist.",
    default_output: super::fab_board::output_directory,
    notice,
    run: Runner::Worker(run_model),
    opens: false,
    report: "",
    file: false,
    options: super::fab_board::no_options,
    verb: "Export",
    placeholder: "Path of the folder to write",
    preview: model_preview,
};

const MODEL: ExportSpec = ExportSpec {
    shown: model_shown,
    job: Some(&MODEL_JOB),
    query: "",
    files: &[],
    initial: &[],
    about: "Writes the board with its components as a 3D model that a mechanical CAD program opens.",
    labels: &[
        ("format", "Format"),
        ("origin", "Origin"),
        ("user_origin.x", "Origin X (mm)"),
        ("user_origin.y", "Origin Y (mm)"),
        ("board_only", "Export board without components"),
        ("include_unspecified", "Include 'Unspecified' components"),
        ("include_dnp", "Include 'Do not populate' components"),
        ("subst_models", "Substitute models with similar names"),
        ("export_board_body", "Export board body"),
        ("export_components", "Export components"),
        ("export_tracks", "Export tracks and vias"),
        ("export_pads", "Export pads"),
        ("export_zones", "Export zones"),
        ("export_inner_copper", "Export inner copper layers"),
        ("export_silkscreen", "Export silkscreen"),
        ("export_soldermask", "Export solder mask"),
        ("fuse_shapes", "Fuse shapes"),
        ("fill_all_vias", "Fill all vias"),
        ("net_filter", "Net filter"),
        ("component_filter", "Component filter"),
    ],
    choices: &[
        ("format", &["STEP", "STEP, zipped", "BREP", "XAO", "GLB", "PLY", "STL", "U3D", "3D PDF"]),
        ("origin", &["Board center", "Grid origin", "Drill/place file origin", "User defined"]),
    ],
};

fn model_shown(values: &Value, name: &str) -> bool {
    match name {
        "user_origin.x" | "user_origin.y" => values["origin"].as_str() == Some("user"),
        "include_unspecified" | "include_dnp" | "subst_models" | "export_components" | "component_filter" => values["board_only"].as_bool() != Some(true),
        _ => true,
    }
}

fn model_name(stem: &str, args: &Value) -> String {
    let extension = match args["format"].as_str().unwrap_or("step") {
        "stpz" => "stpz",
        "brep" => "brep",
        "xao" => "xao",
        "glb" => "glb",
        "ply" => "ply",
        "stl" => "stl",
        "u3d" => "u3d",
        "pdf" => "pdf",
        _ => "step",
    };
    format!("{stem}.{extension}")
}

fn model_preview(engine: &Engine, args: &Value) -> Vec<String> {
    let Some(stem) = board_of(engine).and_then(|path| path.file_stem()).map(|stem| stem.to_string_lossy().into_owned()) else { return Vec::new() };
    vec![model_name(&stem, args)]
}

fn run_model(engine: &Engine, args: &Value, directory: &Path) -> Result<Task, String> {
    let board = board_of(engine).ok_or("The project has no board.")?;
    let stem = board.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let file = directory.join(model_name(&stem, args));
    let mut settings = args.clone();
    let origin = args["origin"].as_str().unwrap_or("board");
    settings["use_pcb_center_origin"] = json!(origin == "board");
    settings["use_grid_origin"] = json!(origin == "grid");
    settings["use_drill_origin"] = json!(origin == "drill");
    settings["use_defined_origin"] = json!(origin == "user");
    settings["has_user_origin"] = json!(origin == "user");
    settings["overwrite"] = json!(true);
    let mut job = ExportPcb3d::default();
    job.read_params(&settings).map_err(|error| error.to_string())?;
    job.filename = board.to_string_lossy().into_owned();
    job.base.output_path = file.to_string_lossy().into_owned();
    let directory = directory.to_path_buf();
    Ok(Box::new(move || {
        let started = job_run::started();
        let outcome = run_export_job(&Job::ExportPcb3d(job)).ok_or("The 3D export is not run here.")?;
        job_run::finish(outcome, &directory, started, Some(&file))
    }))
}

fn board_of(engine: &Engine) -> Option<&Path> {
    engine.design().board.as_ref().map(|(path, _)| path.as_path())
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
        Action::Export3dModel => Some(&MODEL),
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

    pub fn model(s: &mut State) {
        s.set_view(View::Board);
        s.board_files(Action::Export3dModel);
    }
}
