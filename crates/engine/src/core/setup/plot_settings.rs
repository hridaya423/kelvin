// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_plot.cpp (DIALOG_PLOT::applyPlotSettings: the plot options that the Plot dialog writes into the board, with the layers that the board does not use selected).

use crate::core::FileArg;
use serde_json::json;

use crate::pcb::layer::{Lset, PcbLayerId};
use crate::pcb::plot::{FULL_DRILL_SHAPE, PlotParams, SMALL_DRILL_SHAPE};
use crate::plot::PlotFormat;

use super::{ArgDef, ArgKind, Args, CommandDef, CommandError, Commit};

pub const LAST_PLOT_PATH: &str = "pcbnew.last_paths.plot";

type Flag = fn(&mut PlotParams) -> &mut bool;

const FLAGS: [(&str, Flag); 19] = [
    ("plot_drawing_sheet", |p| &mut p.plot_drawing_sheet),
    ("subtract_solder_mask_from_silk", |p| &mut p.subtract_mask_from_silk),
    ("sketch_pads_on_fab_layers", |p| &mut p.sketch_pads_on_fab_layers),
    ("plot_pad_numbers", |p| &mut p.plot_pad_numbers),
    ("use_drill_origin", |p| &mut p.use_aux_origin),
    ("mirror", |p| &mut p.mirror),
    ("negative", |p| &mut p.negative),
    ("use_x2_format", |p| &mut p.use_gerber_x2_format),
    ("include_netlist_attributes", |p| &mut p.include_gerber_netlist_info),
    ("use_protel_file_extension", |p| &mut p.use_gerber_protel_extensions),
    ("create_gerber_job_file", |p| &mut p.create_gerber_job_file),
    ("disable_aperture_macros", |p| &mut p.gerber_disable_apert_macros),
    ("fit_page_to_board", |p| &mut p.svg_fit_page_to_board),
    ("polygon_mode", |p| &mut p.dxf_polygon_mode),
    ("single_file", |p| &mut p.pdf_single),
    ("pdf_metadata", |p| &mut p.pdf_metadata),
    ("front_fp_property_popups", |p| &mut p.pdf_front_fp_property_popups),
    ("back_fp_property_popups", |p| &mut p.pdf_back_fp_property_popups),
    ("force_a4", |p| &mut p.a4_output),
];

pub const PLOT_SETTINGS: CommandDef = CommandDef {
    name: "plot_settings.set",
    effects: &[],
    title: "Set plot settings",
    description: "Writes the plot options of the board, as the Plot dialog does when it plots: format, layers, \
                  the layers that print on every plotted layer (in their order), output directory and the options \
                  of each format. Copper layers that the board does not use stay selected. An absent argument keeps \
                  its value.",
    args: &[
        ArgDef::new("format", ArgKind::Text, "Plot format.").values(&["gerber", "post", "svg", "dxf", "pdf"]),
        ArgDef::new("layers", ArgKind::Texts, "The layers to plot, by name."),
        ArgDef::new("layers_to_include_on_all_layers", ArgKind::Texts, "The layers that print on every plotted layer, by name, in the order of the list."),
        ArgDef::new("output_directory", ArgKind::Text, "Output directory, absolute or relative to the board file.").file(FileArg::Target),
        ArgDef::new("drill_shape", ArgKind::Text, "Drill marks.").values(&["none", "small", "full"]),
        ArgDef::new("scale_selection", ArgKind::Integer, "Scaling: 0 auto, 1 is 1:1, 2 is 3:2, 3 is 2:1, 4 is 3:1."),
        ArgDef::new("dnp", ArgKind::Text, "Do-not-populate footprints on the fabrication layers.").values(&["show", "hide", "crossout"]),
        ArgDef::new("black_and_white", ArgKind::Bool, "Plot in black and white."),
        ArgDef::new("gerber_precision", ArgKind::Integer, "Gerber coordinate format: 5 for 4.5 or 6 for 4.6."),
        ArgDef::new("svg_precision", ArgKind::Integer, "Digits below 1 mm in SVG output."),
        ArgDef::new("dxf_units", ArgKind::Text, "DXF export units.").values(&["in", "mm"]),
        ArgDef::new("plot_drawing_sheet", ArgKind::Bool, "Plot the drawing sheet."),
        ArgDef::new("subtract_solder_mask_from_silk", ArgKind::Bool, "Remove silkscreen from areas without soldermask."),
        ArgDef::new("sketch_pads_on_fab_layers", ArgKind::Bool, "Sketch pads on the fabrication layers."),
        ArgDef::new("plot_pad_numbers", ArgKind::Bool, "Include pad numbers."),
        ArgDef::new("use_drill_origin", ArgKind::Bool, "Use the drill and place file origin."),
        ArgDef::new("mirror", ArgKind::Bool, "Mirrored plot."),
        ArgDef::new("negative", ArgKind::Bool, "Negative plot."),
        ArgDef::new("use_x2_format", ArgKind::Bool, "Gerber: extended X2 format."),
        ArgDef::new("include_netlist_attributes", ArgKind::Bool, "Gerber: netlist attributes."),
        ArgDef::new("use_protel_file_extension", ArgKind::Bool, "Gerber: Protel file name extensions."),
        ArgDef::new("create_gerber_job_file", ArgKind::Bool, "Gerber: write the job file."),
        ArgDef::new("disable_aperture_macros", ArgKind::Bool, "Gerber: no aperture macros."),
        ArgDef::new("fit_page_to_board", ArgKind::Bool, "SVG: fit the page to the board."),
        ArgDef::new("polygon_mode", ArgKind::Bool, "DXF: plot graphic items using their contours."),
        ArgDef::new("single_file", ArgKind::Bool, "PDF: one document."),
        ArgDef::new("pdf_metadata", ArgKind::Bool, "PDF: metadata from the AUTHOR and SUBJECT variables."),
        ArgDef::new("front_fp_property_popups", ArgKind::Bool, "PDF: property popups for front footprints."),
        ArgDef::new("back_fp_property_popups", ArgKind::Bool, "PDF: property popups for back footprints."),
        ArgDef::new("force_a4", ArgKind::Bool, "PostScript: force A4 output."),
    ],
    kicad_actions: &[],
    run: plot_settings_set,
};

fn layer_set(names: &[String], argument: &str) -> Result<Vec<PcbLayerId>, CommandError> {
    names.iter().map(|name| PcbLayerId::name_to_layer(name).ok_or_else(|| CommandError::argument(argument, format!("`{name}` is not a layer name")))).collect()
}

fn plot_settings_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let layers = args.opt_texts("layers").map(|names| layer_set(names, "layers")).transpose()?;
    let on_all_layers = args.opt_texts("layers_to_include_on_all_layers").map(|names| layer_set(names, "layers_to_include_on_all_layers")).transpose()?;
    let last_path = args.opt_text("output_directory").map(|directory| directory.replace('\\', "/"));
    commit.edit_board_settings(|settings| {
        let plot = &mut settings.plot;
        if let Some(format) = args.opt_text("format") {
            plot.set_format(match format {
                "post" => PlotFormat::Post,
                "svg" => PlotFormat::Svg,
                "dxf" => PlotFormat::Dxf,
                "pdf" => PlotFormat::Pdf,
                _ => PlotFormat::Gerber,
            });
        }
        if let Some(layers) = &layers {
            plot.layer_selection = Lset::of(layers).or(Lset::all_cu().without(settings.enabled_layers));
        }
        if let Some(sequence) = on_all_layers {
            plot.plot_on_all_layers = Lset::of(&sequence);
            plot.plot_on_all_layers_sequence = sequence;
        }
        if let Some(directory) = args.opt_text("output_directory") {
            plot.output_directory = directory.replace('\\', "/");
        }
        if let Some(shape) = args.opt_text("drill_shape") {
            plot.drill_marks = match shape {
                "small" => SMALL_DRILL_SHAPE,
                "full" => FULL_DRILL_SHAPE,
                _ => 0,
            };
        }
        if let Some(selection) = args.opt_int("scale_selection") {
            plot.scale_selection = selection as i32;
        }
        if let Some(dnp) = args.opt_text("dnp") {
            plot.hide_dnp_fps_on_fab_layers = dnp == "hide";
            plot.sketch_dnp_fps_on_fab_layers = dnp == "crossout";
            plot.crossout_dnp_fps_on_fab_layers = dnp == "crossout";
        }
        if let Some(on) = args.opt_bool("black_and_white") {
            plot.black_and_white = on;
        }
        if let Some(precision) = args.opt_int("gerber_precision") {
            plot.set_gerber_precision(precision as i32);
        }
        if let Some(precision) = args.opt_int("svg_precision") {
            plot.set_svg_precision(precision as i32);
        }
        if let Some(units) = args.opt_text("dxf_units") {
            plot.dxf_units_inch = units == "in";
        }
        for (name, flag) in FLAGS {
            if let Some(on) = args.opt_bool(name) {
                *flag(plot) = on;
            }
        }
        Ok(())
    })?;
    match last_path {
        Some(directory) => commit.edit_project(|file| {
            file.set(LAST_PLOT_PATH, json!(directory));
            Ok(())
        }),
        None => Ok(()),
    }
}
