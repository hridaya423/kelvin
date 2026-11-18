// Port of KiCad 10.0.8 the helpers the EasyEDA importers call: UnescapeHTML of common/string_utils.cpp,
// FOOTPRINT::IsOnLayer and FOOTPRINT::GetLayerBoundingBox of pcbnew/footprint.cpp, PCB_TEXT::GetBoundingBox of
// pcbnew/pcb_text.cpp, EDA_SHAPE::SetPolyShape of include/eda_shape.h, and the render cache that
// PCB_IO_KICAD_SEXPR::formatRenderCache builds through EDA_TEXT::GetRenderCache and CALLBACK_GAL.

use regex::Regex;

use crate::font::{get_font, Glyph, Metrics, TextItem};
use crate::geom::box2::Box2I;
use crate::geom::eda_angle::EdaAngle as GeomAngle;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::vector2d::V2L;
use crate::pcb::board::Board;
use crate::pcb::connectivity::items::zone_bbox;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::layer::{Lset, PcbLayerId};
use crate::pcb::polyline::{LineChain, ShapeArc};
use crate::pcb::shape::{EdaShape, PolySet};
use crate::pcb::text::{RenderCache, Text};
use crate::pcb::text_polygons::{attributes, knockout_text_margin};
use crate::pcb::text_vars::shown_text;
use crate::pcb::trigo::ANGLE_0;

/// A kimath chain as the board model holds it, with its arcs.
pub fn line_chain(chain: &ShapeLineChain) -> LineChain {
    LineChain {
        points: chain.cpoints().to_vec(),
        shapes: chain.cshapes().to_vec(),
        arcs: chain.carcs().iter().map(|arc| ShapeArc::new(arc.p0(), arc.arc_mid(), arc.p1())).collect(),
        closed: chain.is_closed(),
    }
}

/// A kimath polygon set as the board model holds it.
pub fn poly_set(set: &ShapePolySet) -> PolySet {
    set.cpolygons().iter().map(|polygon| polygon.iter().map(line_chain).collect()).collect()
}

/// `EDA_SHAPE::SetPolyShape`: a shape with holes is fractured.
pub fn set_poly_shape(shape: &mut EdaShape, set: &ShapePolySet) {
    let mut set = set.clone();
    if set.has_holes() {
        set.fracture(true);
    }
    shape.poly = poly_set(&set);
}

/// `UnescapeHTML`.
pub fn unescape_html(text: &str) -> String {
    let regex = Regex::new(r"&(#(\d*)|#x([a-zA-Z0-9]{4})|amp|apos|gt|lt|quot);").expect("the pattern is valid");
    let mut result = String::new();
    let mut rest = text;
    while let Some(captures) = regex.captures(rest) {
        let whole = captures.get(0).expect("a match has group 0");
        result.push_str(&rest[..whole.start()]);
        let code = captures.get(1).map_or("", |m| m.as_str());
        let dec = captures.get(2).map_or("", |m| m.as_str());
        let hex = captures.get(3).map_or("", |m| m.as_str());
        if !dec.is_empty() || !hex.is_empty() {
            let value = if !dec.is_empty() { dec.parse::<u32>().unwrap_or(0) } else { u32::from_str_radix(hex, 16).unwrap_or(0) };
            if value != 0 {
                if let Some(ch) = char::from_u32(value) {
                    result.push(ch);
                }
            }
        } else {
            let replacement = match code {
                "quot" => "\"",
                "apos" => "'",
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                _ => "",
            };
            result.push_str(replacement);
        }
        rest = &rest[whole.end()..];
    }
    result.push_str(rest);
    result
}

/// `FOOTPRINT::IsOnLayer`.
pub fn footprint_is_on_layer(footprint: &Footprint, layer: PcbLayerId) -> bool {
    footprint.pads.iter().any(|pad| pad.padstack.layer_set.contains(layer))
        || footprint.zones.iter().any(|zone| zone.layers.contains(layer))
        || footprint.fields.iter().any(|field| field.text.layer == layer)
        || footprint.drawings.iter().any(|drawing| drawing.layer_set().contains(layer))
}

/// `PCB_TEXT::GetBoundingBox` of a footprint text.
pub fn footprint_text_bbox(board: &Board, footprint: &Footprint, text: &Text) -> Box2I {
    let base = &text.base;
    let angle = text.draw_rotation(Some(&footprint.frame()));
    let item = TextItem { shown_text: shown_text(board, Some(footprint), text, 0), draw_pos: base.pos, attributes: attributes(base, angle) };
    let font_box = item.text_box(-1, &Metrics::DEFAULT);
    let mut rect = Box2I::new(font_box.pos, V2L::new(font_box.width, font_box.height));
    if text.knockout {
        rect.inflate_by(knockout_text_margin(base.size, base.effective_pen_width()));
    }
    if angle != ANGLE_0 {
        rect = rect.bounding_box_rotated(base.pos, GeomAngle::degrees(angle.degrees()));
    }
    rect
}

/// `FOOTPRINT::GetLayerBoundingBox` of the drawings, pads and zones that EasyEDA footprints hold.
pub fn footprint_layer_bbox(board: &Board, footprint: &Footprint, layers: Lset, max_error: i32) -> Box2I {
    let mut bbox = Box2I::default();
    for drawing in &footprint.drawings {
        if footprint.private_layers.contains(drawing.layer()) {
            continue;
        }
        if !layers.and(drawing.layer_set()).any() {
            continue;
        }
        match drawing {
            Drawing::Shape(shape) => {
                bbox.merge(&shape.base.bounding_box(max_error));
            }
            Drawing::Text(text) => {
                bbox.merge(&footprint_text_bbox(board, footprint, text));
            }
            _ => {}
        }
    }
    for pad in &footprint.pads {
        if !layers.and(pad.padstack.layer_set).any() {
            continue;
        }
        bbox.merge(&pad.build_effective_shapes(max_error).bbox);
    }
    for zone in &footprint.zones {
        if !layers.and(zone.layers).any() {
            continue;
        }
        bbox.merge(&zone_bbox(zone));
    }
    bbox
}

/// `formatRenderCache`: the glyphs of an outline-font text at its draw position and rotation.
fn render_cache(board: &Board, footprint: Option<&Footprint>, text: &Text) -> Option<RenderCache> {
    if !text.base.is_outline_font() {
        return None;
    }
    let base = &text.base;
    let shown = shown_text(board, footprint, text, 0);
    let angle = text.draw_rotation(footprint.map(|fp| fp.frame()).as_ref());
    let font = get_font(&base.font_name, base.bold, base.italic, &[]);
    let glyphs = font.get_lines_as_glyphs(&shown, base.pos, &attributes(base, angle), &Metrics::DEFAULT);
    let mut cache = Vec::new();
    for glyph in glyphs {
        let Glyph::Outline(outline) = glyph else { continue };
        let mut set = ShapePolySet::new();
        for polygon in &outline.polygons {
            let index = set.add_outline(&ShapeLineChain::from_points(&polygon.outline, true));
            for hole in &polygon.holes {
                set.add_hole(&ShapeLineChain::from_points(hole, true), index);
            }
        }
        if set.has_holes() {
            set.fracture(true);
        }
        cache.push((0..set.outline_count()).map(|index| vec![line_chain(set.coutline(index))]).collect());
    }
    Some(RenderCache { text: shown, angle, glyphs: cache })
}

/// The render caches that saving the board writes for its outline-font texts.
pub fn build_render_caches(board: &mut Board) {
    let full = board.clone();
    for (target, footprint) in board.footprints.iter_mut().zip(&full.footprints) {
        for field in &mut target.fields {
            field.text.base.render_cache = render_cache(&full, Some(footprint), &field.text);
        }
        for drawing in &mut target.drawings {
            if let Drawing::Text(text) = drawing {
                text.base.render_cache = render_cache(&full, Some(footprint), text);
            }
        }
    }
    for drawing in &mut board.drawings {
        if let Drawing::Text(text) = drawing {
            text.base.render_cache = render_cache(&full, None, text);
        }
    }
}
