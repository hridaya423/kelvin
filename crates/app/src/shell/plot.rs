// Port of KiCad 10.0.8 eeschema/dialogs/dialog_plot_schematic.cpp (DIALOG_PLOT_SCHEMATIC, plotSchematic) and eeschema/sch_plotter.cpp: File > Plot of the schematic view as the argument form of the plot job, whose parameters are the dialog's controls.

use std::path::{Path, PathBuf};

use kelvin_engine::core::{ArgDef, ArgKind, DocId, Engine};
use kelvin_engine::jobs::{ExportSchPlot, SchPlotFormat};
use kelvin_engine::project::{env_vars::stock_data_dir, user_settings_dir};
use kelvin_engine::sch::plot::job::run_export;
use kelvin_engine::settings::eeschema_settings::new_eeschema_settings;
use kelvin_engine::settings::settings_manager::SettingsManager;
use serde_json::{Value, json};

use super::palette::form::{ExportSpec, Form, JobOption, JobSpec};
use super::{State, View};

/// The schematic's units are 100 nm: the dialog's minimum line width is in mm and the job's in these.
const IU_PER_MM: f64 = 10_000.0;

const ARGS: [ArgDef; 12] = [
    ArgDef::new("format", ArgKind::Text, "").values(&["pdf", "svg", "dxf", "post"]).default("\"pdf\""),
    ArgDef::new("plot_all", ArgKind::Bool, "").default("true"),
    ArgDef::new("plot_drawing_sheet", ArgKind::Bool, "").default("true"),
    ArgDef::new("page_size", ArgKind::Text, "").values(&["auto", "A4", "A"]).default("\"auto\""),
    ArgDef::new("black_and_white", ArgKind::Bool, "").default("false"),
    ArgDef::new("use_background_color", ArgKind::Bool, "").default("true"),
    ArgDef::new("min_pen_width", ArgKind::Number, "").default("0.0847"),
    ArgDef::new("color_theme", ArgKind::Text, ""),
    ArgDef::new("variant_name", ArgKind::Text, "None chosen plots the default variant."),
    ArgDef::new("pdf_property_popups", ArgKind::Bool, "").default("true"),
    ArgDef::new("pdf_hierarchical_links", ArgKind::Bool, "").default("true"),
    ArgDef::new("pdf_metadata", ArgKind::Bool, "").default("true"),
];

const JOB: JobSpec = JobSpec {
    title: "Plot Schematic",
    name: "sch.plot",
    args: &ARGS,
    output: "Output directory",
    output_note: "A PDF takes the name of the project.",
    default_output: output_directory,
    notice,
    run,
    opens: false,
    file: false,
    options,
    verb: "Plot",
    placeholder: "Path of the directory to write",
};

const SPEC: ExportSpec = ExportSpec {
    shown: shown,
    job: Some(&JOB),
    query: "",
    files: &[],
    initial: &[],
    about: "Writes every sheet of the schematic as one PDF, or as one SVG, DXF or PostScript file for each sheet.",
    labels: &[
        ("format", "Output mode"),
        ("plot_all", "Plot all pages"),
        ("plot_drawing_sheet", "Plot drawing sheet"),
        ("page_size", "Page size"),
        ("black_and_white", "Black and white"),
        ("use_background_color", "Plot background color"),
        ("min_pen_width", "Minimum line width (mm)"),
        ("color_theme", "Color theme"),
        ("variant_name", "Design variant"),
        ("pdf_property_popups", "Generate property popups"),
        ("pdf_hierarchical_links", "Generate clickable links for hierarchical elements"),
        ("pdf_metadata", "Generate metadata from AUTHOR and SUBJECT variables"),
    ],
    choices: &[("format", &["PDF", "SVG", "DXF", "PostScript"]), ("page_size", &["Each sheet's size", "A4", "A"])],
};

/// The colour themes that are installed, with the theme of the schematic editor chosen, and the variants of the project.
fn options(engine: &Engine) -> Vec<JobOption> {
    let directory = user_settings_dir();
    let mut editor = new_eeschema_settings();
    let _ = editor.load_from_file(directory.as_deref());
    let current = editor.values.base.params.appearance_color_theme.clone();
    let mut manager = SettingsManager::new(directory.unwrap_or_default());
    manager.stock_colors_path = stock_data_dir().map(|dir| dir.join("colors"));
    manager.load_all_color_settings();
    let themes = manager.get_color_settings_list();
    let chosen = themes.iter().position(|theme| theme.filename == current);
    vec![
        JobOption { arg: "color_theme", values: themes.iter().map(|theme| theme.values.name().to_owned()).collect(), chosen },
        variants(engine, "variant_name"),
    ]
}

/// The variants of the project besides the default one, which no choice stands for.
pub(super) fn variants(engine: &Engine, arg: &'static str) -> JobOption {
    let values = engine.design().schematic.as_ref().map(|_| engine.design().schematic().variants.names.iter().cloned().collect()).unwrap_or_default();
    JobOption { arg, values, chosen: None }
}

/// The PDF options show for PDF only, as in KiCad's dialog.
fn shown(values: &Value, name: &str) -> bool {
    !name.starts_with("pdf_") || values["format"].as_str().unwrap_or("pdf") == "pdf"
}

fn root_file(engine: &Engine) -> Option<PathBuf> {
    engine.design().schematic.as_ref()?;
    Some(engine.design().file(DocId::Screen(0)).to_path_buf())
}

fn output_directory(engine: &Engine) -> Option<String> {
    Some(root_file(engine)?.parent()?.to_string_lossy().into_owned())
}

pub(super) fn unsaved(engine: &Engine) -> bool {
    engine.query("summary", &json!({})).ok().is_some_and(|summary| summary["documents"].as_array().is_some_and(|documents| documents.iter().any(|d| d["modified"].as_bool() == Some(true))))
}

/// The plot job reads the saved files; KiCad's dialog plots the schematic in memory.
fn notice(engine: &Engine) -> Option<String> {
    unsaved(engine).then(|| "Unsaved changes are not in the plot: save first.".to_owned())
}

fn run(engine: &Engine, args: &Value, directory: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let root = root_file(engine).ok_or("The project has no schematic.")?;
    let format = args["format"].as_str().unwrap_or("pdf");
    let plot_format = match format {
        "svg" => SchPlotFormat::Svg,
        "dxf" => SchPlotFormat::Dxf,
        "post" => SchPlotFormat::Post,
        _ => SchPlotFormat::Pdf,
    };
    let mut settings = args.clone();
    settings["min_pen_width"] = json!((args["min_pen_width"].as_f64().unwrap_or(0.0847) * IU_PER_MM).round() as i64);
    let mut job = ExportSchPlot::new(plot_format);
    job.plot.read_params(&settings).map_err(|error| error.to_string())?;
    job.plot.filename = root.to_string_lossy().into_owned();
    let variant = args["variant_name"].as_str().unwrap_or_default();
    job.plot.variant_names = if variant.is_empty() { Vec::new() } else { vec![variant.to_owned()] };
    if !job.plot.plot_all {
        job.plot.plot_pages = args["current_page"].as_str().map(|page| vec![page.to_owned()]).unwrap_or_default();
    }
    let output = if plot_format == SchPlotFormat::Pdf { directory.join(root.with_extension("pdf").file_name().unwrap_or_default()) } else { directory.to_path_buf() };
    job.base.output_path = output.to_string_lossy().into_owned();
    run_export(&job).map_err(|error| error.to_string())
}

impl State {
    /// File > Plot of the schematic view: the form of the plot job, with the project directory as the output.
    pub(super) fn plot(&mut self) {
        if self.ui.view != View::Schematic {
            self.toast("Plot", "Plot works on the schematic here; the board plot is not in the shell yet.", false);
            return;
        }
        let Some(form) = Form::of_export(self, &SPEC) else {
            self.toast("Plot", "The project has no schematic.", false);
            return;
        };
        self.ui.palette_open = true;
        self.palette.form = Some(form);
    }
}

pub mod scenes {
    use super::super::{State, View};

    pub fn open(s: &mut State) {
        s.set_view(View::Schematic);
        s.plot();
    }

    pub fn current(s: &mut State) {
        open(s);
        if let Some(form) = s.palette.form.as_mut() {
            form.toggle("plot_all", false);
            form.choose("format", "svg");
        }
        super::super::palette::form::check(s);
    }
}
