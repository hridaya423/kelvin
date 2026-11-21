// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_export_step.cpp (DIALOG_EXPORT_STEP: onExportButton, StageBoardForExport, OnFmtChoiceOptionChanged) and pcbnew/dialogs/dialog_export_step_process.cpp (the log of the export): File > Export > STEP/GLB/BREP/XAO/PLY/STL as the argument form of the 3D export job.

use std::path::{Path, PathBuf};

use kelvin_engine::core::{ArgDef, ArgKind, DocId, Engine};
use kelvin_engine::jobs::{Export3dFormat, ExportPcb3d, Job, MillimetresInFile};
use kelvin_engine::pcb::export::Severity;
use kelvin_engine::pcb::export::jobs::run as run_job;
use kelvin_engine::pcb::footprint_bbox::{BoardVisibility, compute_bounding_box};
use serde_json::{Value, json};

use super::keymap::Action;
use super::palette::form::{ExportSpec, Form, JobOption, JobSpec, Runner, no_preview};
use super::State;

const FORMATS: [(&str, &str, Export3dFormat); 9] = [
    ("STEP", "step", Export3dFormat::Step),
    ("GLB (Binary glTF)", "glb", Export3dFormat::Glb),
    ("XAO", "xao", Export3dFormat::Xao),
    ("BREP (OCCT)", "brep", Export3dFormat::Brep),
    ("PLY (ASCII)", "ply", Export3dFormat::Ply),
    ("STL", "stl", Export3dFormat::Stl),
    ("STPZ", "stpz", Export3dFormat::Stpz),
    ("U3D", "u3d", Export3dFormat::U3d),
    ("PDF", "pdf", Export3dFormat::Pdf),
];

const ALL_COMPONENTS: &str = "All components";
const ONLY_SELECTED: &str = "Only selected";
const FILTERED: &str = "Components matching filter";
const ORIGINS: [&str; 4] = ["Drill/place file origin", "Grid origin", "User defined origin", "Board center origin"];
const GRID_ORIGIN: &str = ORIGINS[1];
const USER_ORIGIN: &str = ORIGINS[2];
const CENTER_ORIGIN: &str = ORIGINS[3];
const TOLERANCES: [(&str, f64); 3] = [("Tight (0.001 mm)", 0.001), ("Standard (0.01 mm)", 0.01), ("Loose (0.1 mm)", 0.1)];

const ARGS: [ArgDef; 25] = [
    ArgDef::new("format", ArgKind::Text, ""),
    ArgDef::new("variant", ArgKind::Text, ""),
    ArgDef::new("export_board_body", ArgKind::Bool, "").default("true"),
    ArgDef::new("cut_vias_in_body", ArgKind::Bool, "Cut via holes in board body even if conductor layers are not exported.").default("false"),
    ArgDef::new("export_silkscreen", ArgKind::Bool, "Export silkscreen graphics as a set of flat faces.").default("false"),
    ArgDef::new("export_soldermask", ArgKind::Bool, "Export solder mask layers as a set of flat faces.").default("false"),
    ArgDef::new("export_components", ArgKind::Bool, "").default("true"),
    ArgDef::new("component_mode", ArgKind::Text, ""),
    ArgDef::new("component_filter", ArgKind::Text, "A list of comma-selected reference designators to export (wildcards are supported)"),
    ArgDef::new("export_tracks", ArgKind::Bool, "Export tracks and vias on external conductor layers.").default("false"),
    ArgDef::new("export_pads", ArgKind::Bool, "").default("false"),
    ArgDef::new("export_zones", ArgKind::Bool, "Export zones on external conductor layers.").default("false"),
    ArgDef::new("export_inner_copper", ArgKind::Bool, "").default("false"),
    ArgDef::new("fuse_shapes", ArgKind::Bool, "Combine intersecting geometry into one shape.").default("false"),
    ArgDef::new("fill_all_vias", ArgKind::Bool, "Don't cut via holes in conductor layers.").default("false"),
    ArgDef::new("net_filter", ArgKind::Text, "Only copper items belonging to nets matching this filter will be exported."),
    ArgDef::new("origin", ArgKind::Text, ""),
    ArgDef::new("origin_x", ArgKind::Integer, "X position of the user defined origin, in nanometres."),
    ArgDef::new("origin_y", ArgKind::Integer, "Y position of the user defined origin, in nanometres."),
    ArgDef::new("no_dnp", ArgKind::Bool, "Do not show components marked 'Do not populate'").default("false"),
    ArgDef::new("no_unspecified", ArgKind::Bool, "Do not show components with Footprint Type 'Unspecified'").default("false"),
    ArgDef::new("subst_models", ArgKind::Bool, "Replace VRML models with STEP models of the same name").default("true"),
    ArgDef::new("overwrite", ArgKind::Bool, "").default("true"),
    ArgDef::new("optimize_step", ArgKind::Bool, "Disables writing parametric curves. Optimizes file size and write/read times, but may reduce compatibility with other software.").default("true"),
    ArgDef::new("tolerance", ArgKind::Text, "Tolerance sets the distance between two points that are considered joined when building the board outlines."),
];

const JOB: JobSpec = JobSpec {
    title: "Export 3D Model",
    name: "pcb.export_3d",
    args: &ARGS,
    output: "File",
    output_note: "",
    default_output,
    notice,
    run: Runner::Now(run),
    opens: false,
    report: "Export log",
    options,
    file: true,
    verb: "Export",
    placeholder: "Path of the file to write",
    suffix,
    preview: no_preview,
};

const SPEC: ExportSpec = ExportSpec {
    shown,
    job: Some(&JOB),
    query: "",
    files: &[],
    initial: &[],
    about: "Writes the board and its 3D models as a STEP, glTF, XAO, BREP, PLY, STL, STPZ, U3D or PDF file.",
    labels: &[
        ("format", "Format"),
        ("variant", "Variant"),
        ("export_board_body", "Export board body"),
        ("cut_vias_in_body", "Cut vias in board body"),
        ("export_silkscreen", "Export silkscreen"),
        ("export_soldermask", "Export solder mask"),
        ("export_components", "Export components"),
        ("component_mode", "Components"),
        ("component_filter", "Components matching filter"),
        ("export_tracks", "Export tracks and vias"),
        ("export_pads", "Export pads"),
        ("export_zones", "Export zones"),
        ("export_inner_copper", "Export inner conductor layers"),
        ("fuse_shapes", "Fuse shapes (time consuming)"),
        ("fill_all_vias", "Fill all vias"),
        ("net_filter", "Net filter (supports wildcards)"),
        ("origin", "Coordinates"),
        ("origin_x", "X position"),
        ("origin_y", "Y position"),
        ("no_dnp", "Ignore 'Do not populate' components"),
        ("no_unspecified", "Ignore 'Unspecified' components"),
        ("subst_models", "Substitute similarly named models"),
        ("overwrite", "Overwrite old file"),
        ("optimize_step", "Don't write P-curves to STEP file"),
        ("tolerance", "Board outline chaining tolerance"),
    ],
    choices: &[],
};

fn shown(values: &Value, name: &str) -> bool {
    let components = values["export_components"].as_bool().unwrap_or(true);
    match name {
        "component_mode" => components,
        "component_filter" => components && values["component_mode"] == FILTERED,
        "origin_x" | "origin_y" => values["origin"] == USER_ORIGIN,
        _ => true,
    }
}

fn format_of(args: &Value) -> (&'static str, Export3dFormat) {
    FORMATS.iter().find(|(label, ..)| args["format"] == *label).map_or((FORMATS[0].1, FORMATS[0].2), |(_, extension, format)| (*extension, *format))
}

fn suffix(values: &Value) -> Option<&'static str> {
    Some(format_of(values).0)
}

fn board_file(engine: &Engine) -> Option<PathBuf> {
    engine.design().board.as_ref()?;
    Some(engine.design().file(DocId::Board).to_path_buf())
}

fn default_output(engine: &Engine) -> Option<String> {
    Some(board_file(engine)?.with_extension("step").to_string_lossy().into_owned())
}

fn board_modified(engine: &Engine) -> bool {
    engine
        .query("summary", &json!({}))
        .ok()
        .is_some_and(|summary| summary["documents"].as_array().is_some_and(|documents| documents.iter().any(|d| d["kind"] == "board" && d["modified"].as_bool() == Some(true))))
}

fn notice(engine: &Engine) -> Option<String> {
    board_modified(engine).then(|| "The unsaved board is exported through a temporary copy next to the board file.".to_owned())
}

fn choice(arg: &'static str, values: &[&str], chosen: usize) -> JobOption {
    JobOption { arg, values: values.iter().map(|value| (*value).to_owned()).collect(), chosen: Some(chosen), follows: Vec::new(), ticked: None }
}

fn options(engine: &Engine) -> Vec<JobOption> {
    let formats: Vec<&str> = FORMATS.iter().map(|(label, ..)| *label).collect();
    let tolerances: Vec<&str> = TOLERANCES.iter().map(|(label, _)| *label).collect();
    let variants = engine.design().board.as_ref().map(|_| engine.design().pcb().get_variant_names_for_ui()).unwrap_or_default();
    vec![
        choice("format", &formats, 0),
        JobOption { arg: "variant", values: variants, chosen: Some(0), follows: Vec::new(), ticked: None },
        choice("component_mode", &[ALL_COMPONENTS, ONLY_SELECTED, FILTERED], 0),
        choice("origin", &ORIGINS, 0),
        choice("tolerance", &tolerances, 0),
    ]
}

fn components_filter(engine: &Engine, args: &Value) -> String {
    match args["component_mode"].as_str() {
        Some(ONLY_SELECTED) => {
            let selected: Vec<&str> = args["selection"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let references: Vec<&str> = engine.design().pcb().footprints.iter().filter(|footprint| selected.contains(&footprint.uuid.to_string().as_str())).map(|footprint| footprint.reference()).collect();
            references.join(",")
        }
        Some(FILTERED) => args["component_filter"].as_str().unwrap_or_default().to_owned(),
        _ => String::new(),
    }
}

fn stage(engine: &Engine, board: &Path) -> Result<(PathBuf, Vec<PathBuf>), String> {
    if board.as_os_str().is_empty() {
        return Err("Please save the board before exporting STEP.".to_owned());
    }
    if !board_modified(engine) {
        if !board.exists() {
            return Err("Board file not found on disk. Save the board before exporting STEP.".to_owned());
        }
        return Ok((board.to_path_buf(), Vec::new()));
    }
    let directory = board.parent().filter(|directory| directory.is_dir()).ok_or("The board directory no longer exists. Save the board to a valid location before exporting STEP.")?;
    let stem = board.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |elapsed| elapsed.subsec_nanos());
    let name = format!("{stem}-unsaved-export-{unique:08x}");
    let staged_board = directory.join(&name).with_extension("kicad_pcb");
    let staged_project = directory.join(&name).with_extension("kicad_pro");
    std::fs::write(&staged_board, engine.design().render(DocId::Board)).map_err(|_| "Failed to save the current board state for export.".to_owned())?;
    let mut temporary = vec![staged_board.clone()];
    let project = board.with_extension("kicad_pro");
    if project.exists() {
        if std::fs::copy(&project, &staged_project).is_err() {
            let _ = std::fs::remove_file(&staged_board);
            return Err("Failed to stage the project file for STEP export.".to_owned());
        }
        temporary.push(staged_project);
    }
    Ok((staged_board, temporary))
}

fn origin(engine: &Engine, job: &mut ExportPcb3d, args: &Value) {
    match args["origin"].as_str() {
        Some(USER_ORIGIN) => {
            job.use_defined_origin = true;
            job.has_user_origin = true;
            job.origin_x = MillimetresInFile(args["origin_x"].as_f64().unwrap_or(0.0));
            job.origin_y = MillimetresInFile(args["origin_y"].as_f64().unwrap_or(0.0));
        }
        Some(CENTER_ORIGIN) => {
            let center = compute_bounding_box(engine.design().pcb(), &BoardVisibility::default(), true, true).center();
            job.use_pcb_center_origin = true;
            job.has_user_origin = true;
            job.origin_x = MillimetresInFile(f64::from(center.x));
            job.origin_y = MillimetresInFile(f64::from(center.y));
        }
        Some(GRID_ORIGIN) => job.use_grid_origin = true,
        _ => job.use_drill_origin = true,
    }
}

fn run(engine: &Engine, args: &Value, file: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let board = board_file(engine).ok_or("The project has no board.")?;
    let flag = |name: &str| args[name].as_bool().unwrap_or(false);
    let tolerance = TOLERANCES.iter().find(|(label, _)| args["tolerance"] == *label).map_or(TOLERANCES[0].1, |(_, mm)| *mm);
    if file.exists() && !flag("overwrite") {
        return Err(format!("File '{}' already exists. Turn on Overwrite old file to replace it.", file.display()));
    }
    let (staged, temporary) = stage(engine, &board)?;
    let mut job = ExportPcb3d::default();
    job.filename = staged.to_string_lossy().into_owned();
    job.base.output_path = file.to_string_lossy().into_owned();
    job.format = format_of(args).1;
    job.variant = match args["variant"].as_str() {
        Some(name) if engine.design().pcb().get_variant_names_for_ui().first().is_none_or(|default| default != name) => name.to_owned(),
        _ => String::new(),
    };
    job.export_board_body = flag("export_board_body");
    job.cut_vias_in_body = flag("cut_vias_in_body");
    job.export_silkscreen = flag("export_silkscreen");
    job.export_soldermask = flag("export_soldermask");
    job.export_components = flag("export_components");
    job.component_filter = components_filter(engine, args);
    job.export_tracks_vias = flag("export_tracks");
    job.export_pads = flag("export_pads");
    job.export_zones = flag("export_zones");
    job.export_inner_copper = flag("export_inner_copper");
    job.fuse_shapes = flag("fuse_shapes");
    job.fill_all_vias = flag("fill_all_vias");
    job.net_filter = args["net_filter"].as_str().unwrap_or_default().to_owned();
    job.include_dnp = !flag("no_dnp");
    job.include_unspecified = !flag("no_unspecified");
    job.subst_models = flag("subst_models");
    job.overwrite = true;
    job.optimize_step = flag("optimize_step");
    job.board_outlines_chaining_epsilon = tolerance;
    origin(engine, &mut job, args);
    let outcome = run_job(&Job::ExportPcb3d(job));
    for path in &temporary {
        let _ = std::fs::remove_file(path);
    }
    let outcome = outcome.ok_or("The export job did not run.")?;
    let messages = |wanted: fn(Severity) -> bool| outcome.reporter.messages.iter().filter(|(severity, _)| wanted(*severity)).map(|(_, text)| text.trim().to_owned()).filter(|text| !text.is_empty()).collect::<Vec<_>>();
    if outcome.code != 0 {
        return Err(messages(|severity| severity == Severity::Error).join(" "));
    }
    Ok((vec![file.to_string_lossy().into_owned()], messages(|_| true)))
}

impl State {
    pub(super) fn export_3d_model(&mut self) {
        let Some(form) = Form::of_export(self, &SPEC) else {
            self.toast("Export 3D Model", "The project has no board.", false);
            return;
        };
        self.ui.palette_open = true;
        self.palette.form = Some(form);
    }
}

pub mod scenes {
    use super::super::{State, View};
    use super::Action;

    pub fn open(s: &mut State) {
        s.set_view(View::Board);
        s.run(Action::ExportStep);
    }
}
