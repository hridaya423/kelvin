// Port of KiCad 10.0.8 pcbnew/plot_board_layers.cpp (initializePlotter, StartPlotBoard).

use std::path::Path;

use crate::geom::V2D;
use crate::pcb::export::{DateTime, BUILD_VERSION};
use crate::pcb::layer::PcbLayerId;
use crate::pcb::units::{mm_to_iu, IU_PER_MILS};
use crate::plot::dxf::{DxfPlotter, DxfUnits};
use crate::plot::gerber::GerberPlotter;
use crate::plot::pdf::PdfPlotter;
use crate::plot::plotter::PageSettings;
use crate::plot::ps::PsPlotter;
use crate::plot::render_settings::RenderSettings;
use crate::plot::svg::SvgPlotter;
use crate::plot::PlotFormat;

use super::brditems::{AnyPlotter, BoardPlotter};
use super::layers::PlotBoard;
use super::params::PlotParams;
use super::pcbplot::add_gerber_x2_attribute;

/// `new GERBER_PLOTTER()`, with the build version and the date that its `StartPlot` prints.
pub fn gerber_plotter(date: &DateTime) -> GerberPlotter {
    let mut plotter = GerberPlotter::default();
    plotter.build_version = BUILD_VERSION.to_string();
    plotter.creation_date = date.date_time();
    plotter
}

/// `initializePlotter`.
fn initialize_plotter(plotter: &mut BoardPlotter, ctx: &PlotBoard, opts: &PlotParams) {
    let page = &ctx.board.page;
    let page_size_iu = V2D { x: page.width_mils * IU_PER_MILS, y: page.height_mils * IU_PER_MILS };
    let autocenter = opts.scale != 1.0 || opts.auto_scale;
    if opts.a4_output || autocenter {
        todo!("ComputeBoundingBox( false, false ) for an A4, scaled or autoscaled plot");
    }
    let compound_scale = opts.scale;
    let offset = if opts.use_aux_origin { ctx.board.design.aux_origin } else { Default::default() };
    let p = plotter.p();
    p.set_page_settings(PageSettings {
        size_mils: V2D { x: page_size_iu.x / IU_PER_MILS, y: page_size_iu.y / IU_PER_MILS },
        type_name: page.type_name().to_string(),
        portrait: page.portrait,
    });
    p.set_viewport(offset, IU_PER_MILS / 10.0, compound_scale, opts.mirror);
    p.set_gerber_coordinates_format(opts.gerber_precision, false);
    p.set_svg_coordinates_format(opts.svg_precision as usize);
    p.set_creator("PCBNEW");
    p.set_color_mode(!opts.black_and_white);
    p.set_text_mode(opts.text_mode);
}

/// `StartPlotBoard` for a plotter that writes to memory: the caller writes `take_output` to the file.
/// `None` for HPGL, which KiCad 10 no longer plots.
pub fn start_plot_board(
    ctx: &PlotBoard,
    board_path: &Path,
    opts: &PlotParams,
    layer: PcbLayerId,
    layer_name: &str,
    page_name: &str,
    date: &DateTime,
) -> Option<BoardPlotter> {
    let any = match opts.plot_format() {
        PlotFormat::Dxf => {
            let mut dxf = DxfPlotter::new();
            dxf.set_units(if opts.dxf_units_inch { DxfUnits::Inch } else { DxfUnits::Mm });
            AnyPlotter::Dxf(dxf)
        }
        PlotFormat::Post => AnyPlotter::Ps(PsPlotter::new()),
        PlotFormat::Pdf => AnyPlotter::Pdf(PdfPlotter::new()),
        PlotFormat::Gerber => AnyPlotter::Gerber(gerber_plotter(date)),
        PlotFormat::Svg => AnyPlotter::Svg(SvgPlotter::new()),
        PlotFormat::Hpgl => return None,
    };
    let mut plotter = BoardPlotter::new(any);
    let mut render_settings = RenderSettings::default();
    render_settings.layer_colors = opts.colors.colors.iter().map(|(&layer, color)| (layer, color.clone())).collect();
    render_settings.default_pen_width = mm_to_iu(0.0212);
    render_settings.layer_name = layer_name.to_string();
    render_settings.dash_length_ratio = opts.dashed_line_dash_ratio;
    render_settings.gap_length_ratio = opts.dashed_line_gap_ratio;
    plotter.p().set_render_settings(render_settings);
    let mut plot_opts = opts.clone();
    if plot_opts.plot_drawing_sheet {
        plot_opts.mirror = false;
        plot_opts.scale = 1.0;
        plot_opts.auto_scale = false;
    }
    initialize_plotter(&mut plotter, ctx, &plot_opts);
    if let Some(gerber) = plotter.gerber() {
        let use_x2_mode = plot_opts.use_gerber_x2_format;
        gerber.disable_apert_macros = plot_opts.gerber_disable_apert_macros;
        gerber.use_x2_format = use_x2_mode;
        gerber.use_net_attributes = plot_opts.include_gerber_netlist_info;
        add_gerber_x2_attribute(gerber, ctx.board, board_path, layer, !use_x2_mode, date);
    }
    plotter.p().start_plot(page_name);
    if opts.plot_drawing_sheet {
        todo!("PlotDrawingSheet on a board plot");
    }
    if opts.negative {
        todo!("FillNegativeKnockout over ComputeBoundingBox( false, false )");
    }
    Some(plotter)
}
