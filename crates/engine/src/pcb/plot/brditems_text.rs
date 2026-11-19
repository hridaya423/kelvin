// Port of KiCad 10.0.8 pcbnew/plot_brditems_plotter.cpp (PlotFootprintTextItems, PlotText) and pcbnew/pcb_text.cpp
// (TransformTextToPolySet, buildBoundingHull).

use crate::font::layout::split_lines;
use crate::font::{get_font, Font, Glyph, Metrics, TextAttributes, TextItem};
use crate::geom::convert_basic_shapes_to_polygon::transform_oval_to_polygon;
use crate::geom::corner_strategy::CornerStrategy;
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_arc::ShapeArc as GeomArc;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;
use crate::pcb::item_polygons::geom_angle;
use crate::pcb::layer::*;
use crate::pcb::polyline::{LineChain, SHAPE_IS_PT};
use crate::pcb::shape::PolySet;
use crate::pcb::text::{EdaText, FieldId, Text};
use crate::pcb::text_polygons::{attributes, draw_rotation};
use crate::pcb::text_vars::shown_text;
use crate::pcb::textbox::TextBox;
use crate::pcb::trigo::{rotate_point_about, EdaAngle};
use crate::pcb::units::ki_round;
use crate::pcb::item::Drawing;
use crate::plot::gerber_metadata::{GbrApertureAttrib, GbrMetadata};
use crate::plot::FillT;

use super::brditems::{metadata, BrdItemsPlotter};
use super::brditems_textbox::textbox_text_to_poly_set;

const ARC_LOW_DEF: i32 = 25_400;

/// A file polygon set (outlines with holes) as a kimath polygon set.
pub fn poly_set(poly: &PolySet) -> ShapePolySet {
    let mut out = ShapePolySet::new();
    for polygon in poly {
        let Some(outline) = polygon.first() else { continue };
        out.add_outline(&parsed_chain(outline));
        let index = out.outline_count() - 1;
        for hole in &polygon[1..] {
            out.add_hole(&parsed_chain(hole), index);
        }
    }
    out
}

/// A file polyline as the parser builds it: points and arcs appended to a chain that is already closed, so a closing
/// point equal to the first one stays.
fn parsed_chain(chain: &LineChain) -> ShapeLineChain {
    let mut out = ShapeLineChain::new();
    out.set_closed(chain.closed);
    let mut index = 0;
    while index < chain.points.len() {
        let arc_index = chain.shapes[index].0;
        if arc_index == SHAPE_IS_PT {
            out.append(chain.points[index], false);
            index += 1;
            continue;
        }
        let arc = &chain.arcs[arc_index as usize];
        out.append_arc(&GeomArc::new(arc.start, arc.mid, arc.end, 0));
        while index < chain.points.len() && (chain.shapes[index].0 == arc_index || chain.shapes[index].1 == arc_index) {
            index += 1;
        }
    }
    out
}

fn closed_chain(points: &[V2]) -> ShapeLineChain {
    ShapeLineChain::from_points(points, true)
}

fn glyph_poly_set(glyph: &crate::font::OutlineGlyph) -> ShapePolySet {
    let mut out = ShapePolySet::new();
    for polygon in &glyph.polygons {
        out.add_outline(&closed_chain(&polygon.outline));
        let index = out.outline_count() - 1;
        for hole in &polygon.holes {
            out.add_hole(&closed_chain(hole), index);
        }
    }
    out
}

/// The draw font of `EDA_TEXT::GetDrawFont`, with the stroke font as the render settings' default.
pub fn draw_font(text: &EdaText) -> Font {
    get_font(&text.font_name, text.bold, text.italic, &[])
}

/// A glyph as `CALLBACK_GAL::DrawGlyph` hands it on: an outline glyph to the polygon callback, a stroke glyph to the
/// stroke callback one segment at a time.
enum DrawnGlyph {
    Outline(ShapePolySet),
    Stroke(Vec<(V2, V2)>),
}

/// The glyphs that `CALLBACK_GAL::DrawGlyphs` draws for an outline-font text, in order, from `GetLinesAsGlyphs`.
/// The render cache of the file is never used: KiCad's parser clears it with `SetVisible( true )` on a board text and
/// with `SetTextAngle` on a footprint text or field.
fn outline_glyphs(text: &EdaText, font: &Font, shown: &str, rotation: EdaAngle) -> Vec<DrawnGlyph> {
    font.get_lines_as_glyphs(shown, text.pos, &attributes(text, rotation), &Metrics::DEFAULT)
        .iter()
        .map(|glyph| match glyph {
            Glyph::Outline(outline) => DrawnGlyph::Outline(glyph_poly_set(outline)),
            Glyph::Stroke(_) => DrawnGlyph::Stroke(glyph.stroke_segments().iter().map(|s| (s.start, s.end)).collect()),
        })
        .collect()
}

/// The text shape that `PCB_TEXT::TransformTextToPolySet` draws through `CALLBACK_GAL`, before `Simplify`.
pub fn rendered_text_shape(eda: &EdaText, shown: &str, rotation: EdaAngle, max_error: i32, error_loc: ErrorLoc) -> ShapePolySet {
    let font = draw_font(eda);
    let pen_width = eda.effective_pen_width();
    let mut text_shape = ShapePolySet::new();
    if font.is_outline() {
        for glyph in outline_glyphs(eda, &font, shown, rotation) {
            match glyph {
                DrawnGlyph::Outline(mut poly) => {
                    poly.cache_triangulation(false, false);
                    for ii in 0..poly.triangulated_poly_count() {
                        let polygon = poly.triangulated_polygon(ii as i32);
                        for jj in 0..polygon.get_triangle_count() {
                            let (a, b, c) = polygon.get_triangle(jj);
                            text_shape.new_outline();
                            for point in [a, b, c] {
                                text_shape.append(point, -1, -1);
                            }
                        }
                    }
                }
                DrawnGlyph::Stroke(segments) => {
                    for (a, b) in segments {
                        transform_oval_to_polygon(&mut text_shape, a, b, pen_width, max_error, error_loc, 0);
                    }
                }
            }
        }
    } else {
        for glyph in font.draw(shown, eda.pos, V2::ZERO, &attributes(eda, rotation), &Metrics::DEFAULT) {
            for segment in glyph.stroke_segments() {
                transform_oval_to_polygon(&mut text_shape, segment.start, segment.end, pen_width, max_error, error_loc, 0);
            }
        }
    }
    text_shape
}

/// `PCB_TEXT::TransformTextToPolySet` with no clearance.
pub fn text_to_poly_set(text: &Text, shown: &str, rotation: EdaAngle, clearance: i32, max_error: i32, error_loc: ErrorLoc) -> ShapePolySet {
    let eda = &text.base;
    let pen_width = eda.effective_pen_width();
    let mut text_shape = rendered_text_shape(eda, shown, rotation, max_error, error_loc);
    text_shape.simplify();
    if text.knockout {
        let margin = ki_round(pen_width as f64 / 2.0).max(ki_round(eda.size.y as f64 / 9.0));
        let mut final_poly = bounding_hull(&text_shape, margin + clearance, rotation, eda.pos);
        final_poly.boolean_subtract(&text_shape);
        return final_poly;
    }
    if clearance > 0 || error_loc == ErrorLoc::Outside {
        let clearance = if error_loc == ErrorLoc::Outside { clearance + max_error } else { clearance };
        text_shape.inflate(clearance, CornerStrategy::RoundAllCorners, max_error, false);
    }
    text_shape
}

/// `PCB_TEXT::buildBoundingHull`.
fn bounding_hull(text_shape: &ShapePolySet, clearance: i32, rotation: EdaAngle, draw_pos: V2) -> ShapePolySet {
    let mut poly = text_shape.clone();
    poly.rotate(geom_angle(-rotation), draw_pos);
    let rect = poly.bbox(clearance);
    let origin = rect.origin();
    let corners = [origin, V2::new(rect.right(), origin.y), V2::new(rect.right(), rect.bottom()), V2::new(origin.x, rect.bottom())];
    let corners: Vec<V2> = corners.iter().map(|&c| rotate_point_about(c, draw_pos, rotation)).collect();
    let mut out = ShapePolySet::new();
    out.add_outline(&closed_chain(&corners));
    out
}

impl BrdItemsPlotter<'_> {
    /// `PlotFootprintTextItems`.
    pub fn plot_footprint_text_items(&mut self, footprint: usize) {
        if !self.opts.plot_fp_text {
            return;
        }
        let fp = &self.board.footprints[footprint];
        let dnp = fp.dnp_for_variant(self.variant);
        let field = |id: FieldId| &fp.fields.iter().find(|f| f.id == id).expect("a mandatory field").text;
        let reference = field(FieldId::Reference);
        let ref_layer = reference.layer;
        if self.opts.plot_reference
            && self.layer_mask.contains(ref_layer)
            && reference.base.visible
            && !(dnp && self.hide_dnp_items(ref_layer))
        {
            self.mark_footprint_plotted(footprint);
            self.plot_text(reference, Some(footprint), ref_layer, reference.knockout, dnp && self.crossout_dnp_items(ref_layer));
        }
        let value = field(FieldId::Value);
        let value_layer = value.layer;
        if self.opts.plot_value && self.layer_mask.contains(value_layer) && value.base.visible && !(dnp && self.hide_dnp_items(value_layer)) {
            self.mark_footprint_plotted(footprint);
            self.plot_text(value, Some(footprint), value_layer, value.knockout, false);
        }
        let fields = fp.fields.iter().filter(|f| f.id != FieldId::Reference && f.id != FieldId::Value && f.text.base.visible).map(|f| &f.text);
        let graphics = fp.drawings.iter().filter_map(|d| match d {
            Drawing::Text(text) => Some(text),
            Drawing::Dimension(dim) => Some(&dim.text),
            _ => None,
        });
        let texts: Vec<&Text> = fields.chain(graphics).collect();
        for text in texts {
            let text_layer = text.layer;
            let mut strikeout = false;
            if text_layer == EDGE_CUTS || text_layer.0 >= PCB_LAYER_ID_COUNT {
                continue;
            }
            if dnp && self.hide_dnp_items(text_layer) {
                continue;
            }
            if !self.layer_mask.contains(text_layer) || fp.private_layers.contains(text_layer) {
                continue;
            }
            if text.base.text == "${REFERENCE}" {
                if !self.opts.plot_reference {
                    continue;
                }
                strikeout = dnp && self.crossout_dnp_items(text_layer);
            }
            if text.base.text == "${VALUE}" && !self.opts.plot_value {
                continue;
            }
            self.mark_footprint_plotted(footprint);
            self.plot_text(text, Some(footprint), text_layer, text.knockout, strikeout);
        }
    }

    /// `PlotText` for a `PCB_TEXT` (a board text, a footprint text or field, or a dimension text).
    pub fn plot_text(&mut self, text: &Text, footprint: Option<usize>, layer: PcbLayerId, is_knockout: bool, strikeout: bool) {
        let board = self.board;
        let shown = shown_text(board, footprint.map(|i| &board.footprints[i]), text, 0);
        let rotation = draw_rotation(&text.base, footprint.is_some());
        self.plot_shown_text(text, None, &shown, rotation, layer, is_knockout, strikeout);
    }

    /// `PlotText` after `GetShownText` and `GetDrawRotation`, which differ between a `PCB_TEXT` and a `PCB_TEXTBOX`.
    #[allow(clippy::too_many_arguments)]
    pub fn plot_shown_text(
        &mut self,
        text: &Text,
        knockout_box: Option<&TextBox>,
        shown: &str,
        rotation: EdaAngle,
        layer: PcbLayerId,
        is_knockout: bool,
        strikeout: bool,
    ) {
        let board = self.board;
        let max_error = board.design.max_error;
        let eda = &text.base;
        let font = draw_font(eda);
        let shown = shown.to_string();
        if shown.is_empty() && knockout_box.is_none() || !self.layer_mask.contains(layer) {
            return;
        }
        let mut gbr_metadata = GbrMetadata::default();
        if layer.is_copper() {
            gbr_metadata.set_aperture_attrib(GbrApertureAttrib::NonConductor);
        }
        let color = self.get_color(layer.0);
        self.out.p().set_color(&color);
        let pos = eda.pos;
        let mut attrs: TextAttributes = attributes(eda, rotation);
        attrs.stroke_width = eda.effective_pen_width();
        attrs.multiline = false;
        self.out.p().set_current_line_width(attrs.stroke_width, None);
        let format = self.format;
        let md = metadata(format, &gbr_metadata);
        if is_knockout {
            let mut final_poly = match knockout_box {
                Some(textbox) => textbox_text_to_poly_set(board, textbox, &shown, max_error),
                None => text_to_poly_set(text, &shown, rotation, 0, max_error, ErrorLoc::Inside),
            };
            final_poly.fracture(true);
            for ii in 0..final_poly.outline_count() {
                self.out.p().plot_poly_chain(final_poly.coutline(ii), FillT::FilledShape, 0, md);
            }
        } else if font.is_outline() && !board.embedded_fonts {
            for glyph in outline_glyphs(eda, &font, &shown, rotation) {
                match glyph {
                    DrawnGlyph::Stroke(segments) => {
                        for (a, b) in segments {
                            self.out.p().thick_segment(a, b, attrs.stroke_width, md);
                        }
                    }
                    DrawnGlyph::Outline(mut poly) => {
                        if poly.has_holes() {
                            poly.fracture(true);
                        }
                        for ii in 0..poly.outline_count() {
                            self.out.p().plot_poly_chain(poly.coutline(ii), FillT::FilledShape, 0, md);
                        }
                    }
                }
            }
        } else if eda.multiline {
            let lines = split_lines(&shown);
            let item = TextItem { shown_text: shown.clone(), draw_pos: pos, attributes: attributes(eda, rotation) };
            let positions = item.line_positions(lines.len() as i32, &Metrics::DEFAULT);
            for (line, position) in lines.iter().zip(positions) {
                self.out.p().plot_text(position, &color, line, &attrs, Some(font.clone()), &Metrics::DEFAULT, md);
            }
            if strikeout && lines.len() == 1 {
                self.strikeout_text(text, &shown, rotation, attrs.stroke_width, md);
            }
        } else {
            self.out.p().plot_text(pos, &color, &shown, &attrs, Some(font.clone()), &Metrics::DEFAULT, md);
            if strikeout {
                self.strikeout_text(text, &shown, rotation, attrs.stroke_width, md);
            }
        }
    }

    fn strikeout_text(&mut self, text: &Text, shown: &str, rotation: EdaAngle, stroke_width: i32, md: crate::plot::PlotData) {
        let draw_pos = text.base.pos;
        let mut text_poly = text_to_poly_set(text, shown, rotation, 0, ARC_LOW_DEF, ErrorLoc::Inside);
        text_poly.rotate(geom_angle(-rotation), draw_pos);
        let rect = text_poly.bbox(0);
        let middle = (rect.top() + rect.bottom()) / 2;
        let start = rotate_point_about(V2::new(rect.left() - stroke_width, middle), draw_pos, rotation);
        let end = rotate_point_about(V2::new(rect.right() + stroke_width, middle), draw_pos, rotation);
        self.out.p().thick_segment(start, end, stroke_width, md);
    }
}
