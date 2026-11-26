// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_print_pcbnew.cpp and common/dialogs/dialog_print_generic.cpp: the board print dialog (layer list, Print drawing sheet, Print mirrored, Print one page per layer, Print board edges on all pages, Drill marks, Output mode, Print background color).

use std::path::Path;

use kelvin_engine::core::Engine;
use kelvin_engine::print::{MAX_SCALE, MIN_SCALE};
use serde_json::{Value, json};

use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::pcbnew_settings::new_pcbnew_settings;

use super::palette::form::{ExportSpec, Form, JobOption, JobSpec, Runner, Task};
use super::{plot, plot_board};
use super::State;

const JOB: JobSpec = JobSpec { title: "Print", name: "pcb.print", verb: "Print", run: Runner::Worker(run), preview, options, extras: None, ..plot_board::JOB };

const SPEC: ExportSpec = ExportSpec {
    shown,
    job: Some(&JOB),
    initial: &[("format", "pdf")],
    about: "Writes the layers that you tick as the pages of one PDF file that you print.",
    labels: &[
        ("layers", "Include Layers"),
        ("print_edges_on_all_pages", "Print board edges on all pages"),
        ("print_page_per_layer", "Print one page per layer"),
        ("as_item_checkboxes", "Print according to objects tab of appearance manager"),
        ("send_to_printer", "Send the PDF to the system printer"),
        ("printer_name", "Printer"),
        ("print_output_file", "Print to file"),
        ("mirror", "Print mirrored"),
        ("black_and_white", "Output mode"),
        ("drill_shape", "Drill marks"),
        ("plot_drawing_sheet", "Print drawing sheet"),
        ("background_color", "Print background color"),
        ("color_theme", "Use a different color theme for printing"),
        ("print_scale", "Scale"),
        ("custom_scale", "Custom scale"),
    ],
    choices: &[("black_and_white", &["Color", "Black and white"]), ("drill_shape", &["No drill mark", "Small mark", "Real drill"]), ("print_scale", &["Fit to page", "1:1", "Custom"])],
    ..plot_board::SPEC
};

pub(super) fn shown(values: &Value, name: &str) -> bool {
    match name {
        "print_edges_on_all_pages" => values["print_page_per_layer"].as_bool() == Some(true),
        "layers" | "print_page_per_layer" | "as_item_checkboxes" | "send_to_printer" | "mirror" | "black_and_white" | "drill_shape" | "plot_drawing_sheet" | "print_scale" => true,
        "printer_name" | "print_output_file" => values["send_to_printer"].as_bool() == Some(true),
        "custom_scale" => values["print_scale"].as_str() == Some("custom"),
        "background_color" | "color_theme" => values["black_and_white"].as_str() != Some("Black and white"),
        _ => false,
    }
}

fn options(engine: &Engine) -> Vec<JobOption> {
    let mut editor = new_pcbnew_settings();
    let _ = editor.load_from_file(user_settings_dir().as_deref());
    let mut options: Vec<JobOption> = plot_board::options(engine).into_iter().filter(|option| option.arg != "color_theme").collect();
    options.push(plot::theme_option(&editor.values.base.params.appearance_color_theme));
    options
}

pub(super) fn prepared(args: &Value) -> Value {
    let mut args = args.clone();
    let custom = args["custom_scale"].as_f64().unwrap_or(1.0).clamp(MIN_SCALE, MAX_SCALE);
    args["scale"] = match args["print_scale"].as_str() {
        Some("0") => json!("0"),
        Some("custom") => json!(custom.to_string()),
        _ => json!("1"),
    };
    let on = |name: &str| args[name].as_bool() == Some(true);
    let (edges, page_per_layer) = (on("print_edges_on_all_pages"), on("print_page_per_layer"));
    args["single_file"] = json!(page_per_layer);
    args["layers_to_include_on_all_layers"] = json!(if edges { vec!["Edge.Cuts"] } else { Vec::new() });
    args["pdf_gen_mode"] = json!(if page_per_layer { "one-page-per-layer-one-file" } else { "all-layers-one-file" });
    args
}

const PRINT_SCRIPT: &str = include_str!("print_to_printer.ps1");

fn send_to_printer(pdf: &Path, printer: &str, output_file: &str) -> Result<(), String> {
    let mut command = if cfg!(target_os = "windows") {
        let script = pdf.with_extension("print.ps1");
        std::fs::write(&script, PRINT_SCRIPT).map_err(|error| format!("The print script was not written: {error}."))?;
        let mut command = std::process::Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(script).env("KELVIN_PRINT_FILE", pdf).env("KELVIN_PRINTER", printer).env("KELVIN_PRINT_OUTPUT", output_file);
        command
    } else {
        let mut command = std::process::Command::new("lp");
        if !printer.is_empty() {
            command.args(["-d", printer]);
        }
        command.arg(pdf);
        command
    };
    let result = command.output();
    if cfg!(target_os = "windows") {
        let _ = std::fs::remove_file(pdf.with_extension("print.ps1"));
    }
    match result {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => Err(format!("The print command of the system failed: {}", String::from_utf8_lossy(&output.stderr).lines().next().unwrap_or("no message"))),
        Err(error) => Err(format!("The print command of the system did not start: {error}.")),
    }
}

fn run(engine: &Engine, args: &Value, directory: &Path) -> Result<Task, String> {
    let task = plot_board::run(engine, &prepared(args), directory)?;
    if args["send_to_printer"].as_bool() != Some(true) {
        return Ok(task);
    }
    let stem = engine.design().board.as_ref().and_then(|(path, _)| path.file_stem()).map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let pdf = directory.join(format!("{stem}.pdf"));
    let text = |name: &str| args[name].as_str().unwrap_or_default().to_owned();
    let (printer, output_file) = (text("printer_name"), text("print_output_file"));
    Ok(Box::new(move || {
        let written = task()?;
        send_to_printer(&pdf, &printer, &output_file)?;
        Ok(written)
    }))
}

fn preview(engine: &Engine, args: &Value) -> Vec<String> {
    plot_board::preview(engine, &prepared(args))
}

impl State {
    pub(super) fn print_board(&mut self) {
        let Some(mut form) = Form::of_export(self, &SPEC) else {
            self.toast("Print", "The project has no board.", false);
            return;
        };
        if let Some(engine) = self.engine.as_mut() {
            super::layers_panel::sync_visible_items(engine, &self.appearance);
            plot_board::board_defaults(&mut form, engine);
        }
        self.ui.palette_open = true;
        self.palette.form = Some(form);
        super::palette::form::check(self);
    }
}

pub mod scenes {
    use super::super::{State, View};

    pub fn open(s: &mut State) {
        s.set_view(View::Board);
        s.print_board();
    }

    pub fn custom_scale(s: &mut State) {
        open(s);
        if let Some(form) = s.palette.form.as_mut() {
            form.choose("print_scale", "custom");
            form.fill_number("custom_scale", 0.5);
        }
    }
}
