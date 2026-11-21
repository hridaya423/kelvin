// Port of KiCad 10.0.8 eeschema/dialogs/dialog_plot_schematic.cpp (DIALOG_PLOT_SCHEMATIC, plotSchematic) and eeschema/sch_plotter.cpp: File > Plot of the schematic view as the argument form of the plot job, whose parameters are the dialog's controls.

use std::path::{Path, PathBuf};

use kelvin_engine::core::{ArgDef, ArgKind, DocId, Engine};
use kelvin_engine::jobs::{ExportSchPlot, SchPlotFormat};
use kelvin_engine::project::{env_vars::stock_data_dir, user_settings_dir};
use kelvin_engine::plot::dxf::DxfUnits;
use kelvin_engine::sch::plot::job::{run_export_in, run_export_with};
use kelvin_engine::settings::eeschema_settings::new_eeschema_settings;
use kelvin_engine::settings::settings_manager::SettingsManager;
use serde_json::{Value, json};

use super::palette::form::{ExportSpec, Form, JobOption, JobSpec, no_preview, Runner};
use super::{State, View};

const IU_PER_MM: f64 = 10_000.0;

const ARGS: [ArgDef; 14] = [
    ArgDef::new("format", ArgKind::Text, "").values(&["pdf", "svg", "dxf", "post"]).default("\"pdf\""),
    ArgDef::new("plot_all", ArgKind::Bool, "").default("true"),
    ArgDef::new("plot_drawing_sheet", ArgKind::Bool, "").default("true"),
    ArgDef::new("page_size", ArgKind::Text, "").values(&["auto", "A4", "A"]).default("\"auto\""),
    ArgDef::new("black_and_white", ArgKind::Bool, "").default("false"),
    ArgDef::new("use_background_color", ArgKind::Bool, "").default("true"),
    ArgDef::new("min_pen_width", ArgKind::Number, "").default("0.0847"),
    ArgDef::new("color_theme", ArgKind::Text, ""),
    ArgDef::new("variant_name", ArgKind::Text, "None chosen plots the default variant."),
    ArgDef::new("dxf_units", ArgKind::Text, "").values(&["inch", "mm"]).default("\"inch\""),
    ArgDef::new("pdf_property_popups", ArgKind::Bool, "").default("true"),
    ArgDef::new("pdf_hierarchical_links", ArgKind::Bool, "").default("true"),
    ArgDef::new("pdf_metadata", ArgKind::Bool, "").default("true"),
    ArgDef::new("pdf_open_after_plot", ArgKind::Bool, "").default("false"),
];

const JOB: JobSpec = JobSpec {
    title: "Plot Schematic",
    name: "sch.plot",
    args: &ARGS,
    output: "Output directory",
    output_note: "A PDF takes the name of the project.",
    default_output: output_directory,
    notice,
    run: Runner::Now(run),
    opens: false,
    report: "",
    file: false,
    options,
    verb: "Plot",
    placeholder: "Path of the directory to write",
    preview: no_preview,
    suffix: |_| None,
    asks_before_replacing: None,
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
        ("dxf_units", "DXF export units"),
        ("pdf_property_popups", "Generate property popups"),
        ("pdf_hierarchical_links", "Generate clickable links for hierarchical elements"),
        ("pdf_metadata", "Generate metadata from AUTHOR and SUBJECT variables"),
        ("pdf_open_after_plot", "Open file after plot"),
    ],
    choices: &[("format", &["PDF", "SVG", "DXF", "PostScript"]), ("page_size", &["Each sheet's size", "A4", "A"]), ("dxf_units", &["Inches", "Millimeters"])],
};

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
        JobOption { arg: "color_theme", values: themes.iter().map(|theme| theme.values.name().to_owned()).collect(), chosen, follows: Vec::new(), ticked: None },
        variants(engine, "variant_name"),
    ]
}

pub(super) fn variants(engine: &Engine, arg: &'static str) -> JobOption {
    let values = engine.design().schematic.as_ref().map(|_| engine.design().schematic().variants.names.iter().cloned().collect()).unwrap_or_default();
    JobOption { arg, values, chosen: None, follows: Vec::new(), ticked: None }
}

fn shown(values: &Value, name: &str) -> bool {
    let format = values["format"].as_str().unwrap_or("pdf");
    match name {
        "dxf_units" => format == "dxf",
        _ => !name.starts_with("pdf_") || format == "pdf",
    }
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

fn notice(_: &Engine) -> Option<String> {
    None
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
    let units = if args["dxf_units"].as_str() == Some("mm") { DxfUnits::Mm } else { DxfUnits::Inch };
    let in_memory = unsaved(engine).then(|| engine.design().schematic.clone()).flatten();
    let written = match in_memory {
        Some(schematic) => run_export_with(&job, units, move |_, _| Ok(schematic)),
        None => run_export_in(&job, units),
    }
    .map_err(|error| error.to_string())?;
    if let Some(file) = file_to_open(args, &written.0)
        && !cfg!(test)
    {
        crate::project_manager::files::launch(&file);
    }
    Ok(written)
}

fn file_to_open(args: &Value, written: &[String]) -> Option<PathBuf> {
    let opens = args["format"].as_str().unwrap_or("pdf") == "pdf" && args["pdf_open_after_plot"].as_bool() == Some(true);
    opens.then(|| written.first().map(PathBuf::from)).flatten()
}

impl State {
    pub(super) fn plot(&mut self) {
        if self.ui.view == View::Board {
            self.plot_board();
            return;
        }
        if self.ui.view != View::Schematic {
            self.toast("Plot", "Open the schematic or the board to plot it.", false);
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

#[cfg(test)]
mod tests {
    use super::file_to_open;
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn the_written_pdf_opens_only_when_the_pdf_is_the_format_and_the_box_is_ticked() {
        let written = vec!["out/project.pdf".to_owned()];
        assert_eq!(file_to_open(&json!({ "format": "pdf", "pdf_open_after_plot": true }), &written), Some(PathBuf::from("out/project.pdf")));
        assert_eq!(file_to_open(&json!({ "format": "pdf", "pdf_open_after_plot": false }), &written), None);
        assert_eq!(file_to_open(&json!({ "format": "svg", "pdf_open_after_plot": true }), &written), None);
        assert_eq!(file_to_open(&json!({ "pdf_open_after_plot": true }), &[]), None);
    }
}
