// Port of KiCad 10.0.8 eeschema/sch_symbol.cpp (Plot, PlotPins, PlotDNP) and eeschema/lib_symbol.cpp (Plot, PlotFields).

use crate::geom::V2;
use crate::plot::Plotter;
use crate::sch::lib_symbol::{LibItem, LibSymbol, Pin};
use crate::sch::screen::Screen;
use crate::sch::symbol::{Symbol, Transform};
use crate::settings::layer_ids::*;

use super::field::plot_field;
use super::pin::{PlotPin, plot_pin};
use super::resolve::FieldOwner;
use super::shape::{Frame, dim, plot_shape};
use super::text::{plot_lib_text, plot_lib_text_box};
use super::PlotContext;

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
    plotter.end_block(None);
}

/// The symbols whose texts `SCH_SCREEN::Plot` plots a second time because another symbol overlaps them. This needs
/// `SCH_SYMBOL::GetBoundingBox`, which needs the pin text extents of `PIN_LAYOUT_CACHE`; until that is ported the list
/// is empty.
pub fn overlapping_symbols<'a>(_screen: &'a Screen, _ctx: &PlotContext) -> Vec<&'a Symbol> {
    Vec::new()
}

/// The second plot of an overlapping symbol's fields and pins in `SCH_SCREEN::Plot`.
pub fn plot_overlapping_symbol(plotter: &mut dyn Plotter, symbol: &Symbol, ctx: &PlotContext) {
    let Some(lib) = ctx.lib_symbol(symbol) else { return };
    plotter.set_current_line_width(super::effective_pen_width(0, ctx.render), None);
    let dnp = ctx.symbol_dnp(symbol);
    for field in &symbol.fields {
        plot_field(plotter, field, FieldOwner::Symbol(symbol), false, &symbol.transform, V2::ZERO, dnp, ctx);
    }
    let unit = ctx.symbol_unit(symbol);
    for item in &lib.items {
        if let LibItem::Pin(pin) = item
            && item_selected(item, unit, symbol.body_style)
        {
            plot_pin(plotter, &plot_pin_for(pin, Some(symbol)), lib, &symbol.transform, symbol.position, dnp, ctx);
        }
    }
}

