// Port of KiCad 10.0.8 pcbnew/plot_board_layers.cpp (initializePlotter, StartPlotBoard).

use std::path::Path;

use crate::drawing_sheet::{self as ds, build_draw_items, Clock, PageSizeType, ProjectVars, SheetContext};
use crate::geom::V2D;
use crate::pcb::export::{DateTime, BUILD_VERSION};
use crate::pcb::layer::PcbLayerId;
use crate::pcb::units::{mm_to_iu, IU_PER_MILS};
use crate::plot::dxf::{DxfPlotter, DxfUnits};
use crate::plot::gerber::GerberPlotter;
use crate::plot::pdf::PdfPlotter;
use crate::plot::drawing_sheet::plot_drawing_sheet;
use crate::plot::plotter::{PageSettings, Plotter};
use crate::plot::ps::PsPlotter;
use crate::plot::render_settings::RenderSettings;
use crate::plot::svg::SvgPlotter;
use crate::plot::PlotFormat;
use crate::settings::color4d::Color4d;
use crate::settings::layer_ids::LAYER_DRAWINGSHEET;

use super::brditems::{AnyPlotter, BoardPlotter};
use super::layers::PlotBoard;
use super::params::PlotParams;
use super::pcbplot::add_gerber_x2_attribute;

const KICAD_VERSION: &str = "10.0.8";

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

/// The page arguments of `StartPlotBoard`.
pub struct PlotPage<'s> {
    pub sheet_name: &'s str,
    pub sheet_path: &'s str,
    pub page_name: &'s str,
    pub page_number: &'s str,
    pub page_count: i32,
}

/// `PlotDrawingSheet` as `StartPlotBoard` calls it.
fn plot_board_drawing_sheet(plotter: &mut dyn Plotter, ctx: &PlotBoard, page: &PlotPage) {
    let board = ctx.board;
    let mut context = SheetContext::board();
    context.default_pen_width = plotter.render_settings().default_pen_width;
    context.page_number = page.page_number.to_string();
    context.sheet_count = page.page_count;
    context.file_name = ctx.board_path.to_string_lossy().into_owned();
    context.sheet_name = page.sheet_name.to_string();
    context.sheet_path = page.sheet_path.to_string();
    context.sheet_layer = plotter.render_settings().layer_name.clone();
    context.is_first_page = true;
    context.properties = board.properties.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    context.variant_name = ctx.variant.to_string();
    context.variant_description = board.variants.iter().find(|v| v.name == ctx.variant).map(|v| v.description.clone()).unwrap_or_default();
    context.project = ProjectVars {
        name: ctx.board_path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        text_vars: ctx.project.map(|p| p.text_variables().into_iter().collect()).unwrap_or_default(),
        ..ProjectVars::default()
    };
    context.clock = Clock::utc_now();
    context.kicad_version = Some(KICAD_VERSION.to_string());
    let page_type = PageSizeType::from_name(board.page.type_name()).unwrap_or(PageSizeType::A4);
    let page_info = if page_type == PageSizeType::User {
        ds::PageInfo { page_type, width_mils: board.page.width_mils, height_mils: board.page.height_mils, portrait: board.page.portrait }
    } else {
        ds::PageInfo::standard(page_type, board.page.portrait)
    };
    let block = &board.title_block;
    let title_block = ds::TitleBlock {
        title: block.title.clone(),
        date: block.date.clone(),
        revision: block.revision.clone(),
        company: block.company.clone(),
        comments: block.comments.clone(),
    };
    let items = build_draw_items(ctx.drawing_sheet, &page_info, &title_block, &context);
    let color = plotter.render_settings().layer_colors.get(&LAYER_DRAWINGSHEET).cloned().unwrap_or(Color4d::UNSPECIFIED);
    plot_drawing_sheet(plotter, ctx.drawing_sheet, &items, &color);
}

/// `StartPlotBoard` for a plotter that writes to memory: the caller writes `take_output` to the file.
/// `None` for HPGL, which KiCad 10 no longer plots.
pub fn start_plot_board(
    ctx: &PlotBoard,
    opts: &PlotParams,
    layer: PcbLayerId,
    layer_name: &str,
    full_file_name: &Path,
    page: &PlotPage,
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
        PlotFormat::Svg => {
            let mut svg = SvgPlotter::new();
            svg.date = date.iso8601();
            AnyPlotter::Svg(svg)
        }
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
    plotter.p().open_file(&full_file_name.to_string_lossy());
    if let Some(gerber) = plotter.gerber() {
        let use_x2_mode = plot_opts.use_gerber_x2_format;
        gerber.disable_apert_macros = plot_opts.gerber_disable_apert_macros;
        gerber.use_x2_format = use_x2_mode;
        gerber.use_net_attributes = plot_opts.include_gerber_netlist_info;
        add_gerber_x2_attribute(gerber, ctx.board, ctx.board_path, layer, !use_x2_mode, date);
    }
    match &mut plotter.plotter {
        AnyPlotter::Pdf(_) => todo!("PDF_PLOTTER::StartPlot( aPageNumber, aPageName ) and plotPdfBackground"),
        _ => plotter.p().start_plot(page.page_name),
    };
    if opts.plot_drawing_sheet {
        plot_board_drawing_sheet(plotter.p(), ctx, page);
        if opts.mirror || opts.scale != 1.0 || opts.auto_scale {
            initialize_plotter(&mut plotter, ctx, opts);
        }
    }
    if opts.negative {
        todo!("FillNegativeKnockout over ComputeBoundingBox( false, false )");
    }
    Some(plotter)
}
