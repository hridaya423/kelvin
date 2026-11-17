// Port of KiCad 10.0.8 eeschema/sch_symbol.cpp (Plot, PlotPins, PlotDNP) and eeschema/lib_symbol.cpp (Plot, PlotFields).

use crate::geom::V2;
use crate::geom::util::ki_round;
use crate::plot::Plotter;
use crate::sch::lib_symbol::{LibItem, LibSymbol, Pin, PowerKind};
use crate::sch::symbol::{Symbol, Transform};
use crate::settings::layer_ids::*;

use super::bbox::{symbol_bbox, symbol_body_bbox};
use super::field::plot_field;
use super::pin::{PlotPin, plot_pin};
use super::resolve::FieldOwner;
use super::shape::{Frame, dim, plot_shape};
use super::text::{plot_lib_text, plot_lib_text_box};
use super::{DEFAULT_LINE_WIDTH_MILS, MILS, PlotContext};

/// What `SCH_SYMBOL::Plot` copies from the symbol into its temporary library symbol.
pub struct LibPlot<'a> {
    pub lib: &'a LibSymbol,
    pub unit: i32,
    pub body_style: i32,
    pub transform: Transform,
    pub offset: V2,
    pub dimmed: bool,
    /// The symbol, for pin names and for text variables in body text. `None` for a library export.
    pub symbol: Option<&'a Symbol>,
}

/// The name, type and shape of a library pin as the symbol's pin overrides them (`SCH_PIN::GetShownName`,
/// `GetType`, `GetShape`).
fn plot_pin_for<'a>(pin: &'a Pin, symbol: Option<&Symbol>) -> PlotPin<'a> {
    let mut out = PlotPin { pin, name: pin.name.clone(), kind: pin.kind, shape: pin.shape };
    if let Some(symbol_pin) = symbol.and_then(|symbol| symbol.pins.iter().find(|p| p.number == pin.number))
        && !symbol_pin.alt.is_empty()
    {
        out.name = symbol_pin.alt.replace(' ', "_");
        if let Some(alt) = pin.alternates.get(&symbol_pin.alt) {
            out.kind = alt.kind;
            out.shape = alt.shape;
        } else {
            out.kind = crate::sch::lib_symbol::PinType::Unspecified;
            out.shape = crate::sch::lib_symbol::PinShape::Line;
        }
    }
    out
}

fn item_selected(item: &LibItem, unit: i32, body_style: i32) -> bool {
    !(unit != 0 && item.unit() != 0 && item.unit() != unit) && !(body_style != 0 && item.body_style() != 0 && item.body_style() != body_style)
}

/// `LIB_SYMBOL::Plot`.
pub fn plot_lib_symbol(plotter: &mut dyn Plotter, plot: &LibPlot, background: bool, ctx: &PlotContext) {
    let mut color = ctx.render.layer_color(LAYER_DEVICE);
    if plot.dimmed {
        dim(&mut color, ctx, plotter.color_mode());
    }
    plotter.set_color(&color);
    let frame = Frame { transform: plot.transform, offset: plot.offset, layer: LAYER_DEVICE, in_lib_symbol: true, dimmed: plot.dimmed };
    for item in &plot.lib.items {
        if !item_selected(item, plot.unit, plot.body_style) {
            continue;
        }
        match item {
            LibItem::Shape(shape) => plot_shape(plotter, shape, background, ctx, &frame, plot.body_style),
            LibItem::Text(text) => {
                if !text.private {
                    plot_lib_text(plotter, text, background, &frame, plot.symbol, ctx)
                }
            }
            LibItem::TextBox(text_box) => {
                if !text_box.private {
                    plot_lib_text_box(plotter, text_box, background, &frame, plot.symbol, ctx)
                }
            }
            LibItem::Pin(pin) => {
                if !background {
                    plot_pin(plotter, &plot_pin_for(pin, plot.symbol), plot.lib, &plot.transform, plot.offset, plot.dimmed, ctx)
                }
            }
        }
    }
}

/// `SCH_SYMBOL::Plot`.
pub fn plot_symbol(plotter: &mut dyn Plotter, symbol: &Symbol, background: bool, ctx: &PlotContext) {
    if background {
        return;
    }
    let Some(lib) = ctx.lib_symbol(symbol) else { return };
    let dnp = ctx.symbol_dnp(symbol);
    let plot = LibPlot {
        lib,
        unit: ctx.symbol_unit(symbol),
        body_style: symbol.body_style,
        transform: symbol.transform,
        offset: symbol.position,
        dimmed: dnp,
        symbol: Some(symbol),
    };
    plotter.start_block(None);
    for local_background in [true, false] {
        plot_lib_symbol(plotter, &plot, local_background, ctx);
        for field in &symbol.fields {
            plot_field(plotter, field, FieldOwner::Symbol(symbol), local_background, &symbol.transform, symbol.position, dnp, ctx);
        }
    }
    if dnp {
        plot_dnp(plotter, symbol, Some(lib), ctx);
    }
    let bbox = symbol_bbox(symbol, Some(lib), plot.unit, ctx);
    if ctx.opts.pdf_property_popups {
        let mut properties = Vec::new();
        for field in &symbol.fields {
            let text = ctx.field_shown_text(field, FieldOwner::Symbol(symbol), false, 0);
            if !text.is_empty() {
                properties.push(format!("!{} = {}", field.display_name(), text));
            }
        }
        if !lib.keywords.is_empty() {
            properties.push(format!("!Keywords = {}", lib.keywords));
        }
        plotter.hyperlink_menu(bbox, &properties);
    }
    plotter.end_block(None);
    if lib.power == PowerKind::Normal {
        plotter.bookmark(bbox, &ctx.symbol_ref(symbol, false), "Symbols");
    }
}

/// The second plot of an overlapping symbol's fields and pins in `SCH_SCREEN::Plot`.
pub fn plot_overlapping_symbol(plotter: &mut dyn Plotter, symbol: &Symbol, ctx: &PlotContext) {
    let lib = ctx.lib_symbol(symbol);
    plotter.set_current_line_width(super::effective_pen_width(0, ctx.render), None);
    let dnp = ctx.symbol_dnp(symbol);
    for field in &symbol.fields {
        plot_field(plotter, field, FieldOwner::Symbol(symbol), false, &symbol.transform, V2::ZERO, dnp, ctx);
    }
    let unit = ctx.symbol_unit(symbol);
    for item in lib.iter().flat_map(|lib| &lib.items) {
        if let (LibItem::Pin(pin), Some(lib)) = (item, lib)
            && item_selected(item, unit, symbol.body_style)
        {
            plot_pin(plotter, &plot_pin_for(pin, Some(symbol)), lib, &symbol.transform, symbol.position, dnp, ctx);
        }
    }
    if dnp {
        plot_dnp(plotter, symbol, lib, ctx);
    }
}

/// `SCH_SYMBOL::PlotDNP`: a cross over the body, widened toward the pin ends. A symbol without a library symbol has
/// the dummy body.
fn plot_dnp(plotter: &mut dyn Plotter, symbol: &Symbol, lib: Option<&LibSymbol>, ctx: &PlotContext) {
    let unit = ctx.symbol_unit(symbol);
    let mut bbox = symbol_body_bbox(symbol, lib, unit, false, ctx);
    let pins = symbol_body_bbox(symbol, lib, unit, true, ctx);
    let mut margin_x = (bbox.x() - pins.x()).max(pins.end().x - bbox.end().x) as f64;
    let mut margin_y = (bbox.y() - pins.y()).max(pins.end().y - bbox.end().y) as f64;
    let stroke_width = (3.0 * (DEFAULT_LINE_WIDTH_MILS * MILS) as f64) as i32;
    margin_x = (margin_x * 0.6).max(margin_y * 0.3);
    margin_y = (margin_y * 0.6).max(margin_x * 0.3);
    bbox.inflate(ki_round(margin_x), ki_round(margin_y));
    plotter.set_color(&ctx.render.layer_color(LAYER_DNP_MARKER));
    plotter.thick_segment(bbox.origin(), bbox.end(), stroke_width, None);
    let (width, height) = (bbox.width() as i32, bbox.height() as i32);
    plotter.thick_segment(bbox.origin() + V2::new(width, 0), bbox.origin() + V2::new(0, height), stroke_width, None);
}

