// Port of KiCad 10.0.8 common/eda_text.cpp (EDA_TEXT::GetRenderCache) and common/callback_gal.cpp (CALLBACK_GAL::DrawGlyph, outline glyphs).
use crate::font::{get_font, Glyph, Metrics};
use crate::geom::convert_basic_shapes_to_polygon::transform_oval_to_polygon;
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;

use super::polyline::LineChain;
use super::text::EdaText;
use super::text_polygons::attributes;
use super::trigo::EdaAngle;

fn line_chain(points: &[V2]) -> LineChain {
    let mut chain = LineChain::default();
    for &point in points {
        chain.append(point);
    }
    chain.set_closed(true);
    chain
}

/// The polygons that `formatRenderCache` writes: the outline glyphs of `GetLinesAsGlyphs`, each fractured when it
/// has holes, and an oval of the text thickness for each segment of a stroke glyph (overbars and underlines).
pub fn render_cache_polygons(text: &EdaText, shown: &str, draw_rotation: EdaAngle) -> Vec<LineChain> {
    let font = get_font(&text.font_name, text.bold, text.italic, &[]);
    let mut polygons = Vec::new();
    for glyph in font.get_lines_as_glyphs(shown, text.pos, &attributes(text, draw_rotation), &Metrics::DEFAULT) {
        let Glyph::Outline(outline_glyph) = &glyph else {
            for segment in glyph.stroke_segments() {
                let mut oval = ShapePolySet::new();
                transform_oval_to_polygon(&mut oval, segment.start, segment.end, text.stroke_width, text.stroke_width / 180, ErrorLoc::Inside, 0);
                polygons.push(line_chain(oval.coutline(0).cpoints()));
            }
            continue;
        };
        let mut set = ShapePolySet::new();
        for polygon in &outline_glyph.polygons {
            let outline = set.add_outline(&ShapeLineChain::from_points(&polygon.outline, true));
            for hole in &polygon.holes {
                set.add_hole(&ShapeLineChain::from_points(hole, true), outline);
            }
        }
        if set.has_holes() {
            set.fracture(true);
        }
        for index in 0..set.outline_count() {
            polygons.push(line_chain(set.coutline(index).cpoints()));
        }
    }
    polygons
}
