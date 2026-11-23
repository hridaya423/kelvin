// Port of KiCad 10.0.8 pcbnew/pcbplot.cpp (PLOT_CONTROLLER::OpenPlotfile, PlotLayer, SetColorMode).

use std::fs;
use std::path::Path;

use crate::pcb::export::DateTime;
use crate::pcb::layer::PcbLayerId;
use crate::plot::Plotter;
use crate::settings::color_settings::ColorSettings;

use super::jobs::LoadedBoard;
use super::layers::{plot_board_layers, plot_interactive_layer, plot_one_board_layer};
use super::params::{PlotParams, NO_DRILL_SHAPE};
use super::start::{start_plot_board, PlotPage};

pub struct ControllerPlot<'a> {
    pub layers: &'a [PcbLayerId],
    pub single_layer: bool,
    pub sheet_name: &'a str,
    pub sheet_path: &'a str,
    pub color_mode: Option<bool>,
    pub kicad_version: bool,
}

pub fn plot_controller_layers(loaded: &LoadedBoard, variant: &str, opts: &PlotParams, request: &ControllerPlot, path: &Path) -> Result<(), String> {
    let Some(&layer) = request.layers.first() else { return Err("No layers selected for plotting.".into()) };
    let mut ctx = loaded.plot_board(variant);
    if !request.kicad_version {
        ctx.kicad_version = None;
    }
    let mut opts = opts.clone();
    opts.colors = ColorSettings::default();
    let opts = &opts;
    let page = PlotPage { sheet_name: request.sheet_name, sheet_path: request.sheet_path, page_name: "1", page_number: "", page_count: 1 };
    let layer_name = loaded.board.layer_name(layer);
    let mut out = start_plot_board(&ctx, opts, layer, &layer_name, path, &page, &DateTime::now()).ok_or_else(|| format!("Failed to create file '{}'.", path.display()))?;
    if let Some(color_mode) = request.color_mode {
        out.p().set_color_mode(color_mode);
    }
    if request.single_layer && opts.drill_marks == NO_DRILL_SHAPE {
        plot_one_board_layer(&mut out, &ctx, layer, opts, true);
    } else {
        plot_board_layers(&mut out, &ctx, request.layers, opts);
    }
    plot_interactive_layer(&mut out, &ctx, opts);
    out.p().end_plot();
    fs::write(path, out.take_output()).map_err(|_| format!("Failed to create file '{}'.", path.display()))
}
