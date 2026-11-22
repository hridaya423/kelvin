// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_print_pcbnew.cpp and common/dialogs/dialog_print_generic.cpp: the board print dialog (layer list, Print drawing sheet, Print mirrored, Print one page per layer, Print board edges on all pages, Drill marks, Output mode, Print background color).

use std::path::Path;

use kelvin_engine::core::Engine;
use serde_json::{Value, json};

use super::palette::form::{ExportSpec, Form, JobSpec, Runner, Task};
use super::plot_board;
use super::State;

const JOB: JobSpec = JobSpec { title: "Print", name: "pcb.print", verb: "Print", run: Runner::Worker(run), preview, extras: None, ..plot_board::JOB };

const SPEC: ExportSpec = ExportSpec {
    shown,
    job: Some(&JOB),
    initial: &[("format", "pdf")],
    about: "Writes the layers that you tick as the pages of one PDF file that you print.",
    labels: &[
        ("layers", "Include Layers"),
        ("print_edges_on_all_pages", "Print board edges on all pages"),
        ("print_page_per_layer", "Print one page per layer"),
        ("mirror", "Print mirrored"),
        ("black_and_white", "Output mode"),
        ("drill_shape", "Drill marks"),
        ("plot_drawing_sheet", "Print drawing sheet"),
        ("background_color", "Print background color"),
    ],
    choices: &[("black_and_white", &["Color", "Black and white"]), ("drill_shape", &["No drill mark", "Small mark", "Real drill"])],
    ..plot_board::SPEC
};

pub(super) fn shown(values: &Value, name: &str) -> bool {
    match name {
        "layers" | "print_edges_on_all_pages" | "print_page_per_layer" | "mirror" | "black_and_white" | "drill_shape" | "plot_drawing_sheet" => true,
        "background_color" => values["black_and_white"].as_str() != Some("Black and white"),
        _ => false,
    }
}

fn prepared(args: &Value) -> Value {
    let mut args = args.clone();
    let on = |name: &str| args[name].as_bool() == Some(true);
    let (edges, page_per_layer) = (on("print_edges_on_all_pages"), on("print_page_per_layer"));
    args["single_file"] = json!(page_per_layer);
    args["layers_to_include_on_all_layers"] = json!(if edges { vec!["Edge.Cuts"] } else { Vec::new() });
    args["pdf_gen_mode"] = json!(if page_per_layer { "one-page-per-layer-one-file" } else { "all-layers-one-file" });
    args
}

fn run(engine: &Engine, args: &Value, directory: &Path) -> Result<Task, String> {
    plot_board::run(engine, &prepared(args), directory)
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
        if let Some(engine) = self.engine.as_ref() {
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
}
