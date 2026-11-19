// Port of KiCad 10.0.8 pcbnew/pcb_io/odbpp/odb_feature.cpp (FEATURES_MANAGER::InitFeatureList, AddVia,
// AddViaDrillHole).

use std::collections::VecDeque;

use crate::font::layout::split_lines;
use crate::font::text::TextItem;
use crate::font::{get_font, Glyph, Metrics};
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::layer::*;
use crate::pcb::pad::{Pad, PadAttrib};
use crate::pcb::padstack::{PadShape, PadstackMode};
use crate::pcb::plot::brditems_textbox::textbox_text_to_poly_set;
use crate::pcb::dimension_geom::{dimension_shapes, DimShape};
use crate::pcb::shape::{EdaShape, FillType, LineStyle, ShapeType, Stroke};
use crate::pcb::text::{EdaText, Text};
use crate::pcb::table_geom::draw_borders;
use crate::pcb::textbox::TextBox;
use crate::pcb::textbox_geom::textbox_draw_pos;
use crate::pcb::text_polygons::{attributes, draw_rotation, text_to_poly_set};
use crate::pcb::text_vars::{shown_text, table_cell_shown_text, textbox_shown_text};
use crate::pcb::track::{BoardTrack, Via};
use crate::pcb::zone::TeardropType;

use super::attribute::{Attr, Drill, PadUsage};
use super::eda::FeatureIdType;
use super::features::FeaturesManager;
use super::{Item, Odb};

/// The mask or paste margin that `AddPadShape` adds on `layer`.
pub(super) fn pad_expansion(odb: &Odb, pad: &Pad, footprint: Option<&Footprint>, layer: PcbLayerId) -> V2 {
    if layer == F_MASK || layer == B_MASK {
        let margin = pad.solder_mask_expansion(odb.board, footprint, layer);
        return V2::new(margin, margin);
    }
    if layer == F_PASTE || layer == B_PASTE {
        return pad.solder_paste_margin(odb.board, footprint, layer);
    }
    V2::ZERO
}

/// The `PAD( nullptr )` that `AddVia` draws: the via's padstack, at the via, on no board.
fn via_pad(odb: &Odb, via: &Via) -> Pad {
    let mut pad = Pad::new(V2::ZERO, odb.board.copper_layer_count);
    pad.padstack = via.padstack.clone();
    pad.pos = via.pos;
    pad
}

/// `GetSolderMaskExpansion` of a pad on no board, without a parent footprint.
fn boardless_mask_expansion(pad: &Pad, layer: PcbLayerId) -> V2 {
    if layer != F_MASK && layer != B_MASK || !pad.padstack.layer_set.and(Lset::all_cu()).any() {
        return V2::ZERO;
    }
    let mut margin = pad.padstack.solder_mask_margin.unwrap_or(0);
    if margin < 0 {
        let size = pad.size(if layer == B_MASK { B_CU } else { F_CU });
        margin = margin.max(-size.x.min(size.y) / 2);
    }
    V2::new(margin, margin)
}

impl Odb<'_> {
    fn add_via(&self, features: &mut FeaturesManager, track: usize, via: &Via, layer: PcbLayerId) {
        if !self.via_flash(track, layer) {
            return;
        }
        let pad = via_pad(self, via);
        let expansion = boardless_mask_expansion(&pad, layer);
        features.add_pad_shape(self.board, &pad, false, layer, expansion);
    }

    fn add_via_drill_hole(&self, features: &mut FeaturesManager, via: &Via, layer: PcbLayerId) {
        let mut pad = Pad::new(V2::ZERO, self.board.copper_layer_count);
        let hole = via.drill_value(&self.board.legacy, self.board.net_name(via.net));
        pad.pos = via.pos;
        pad.padstack.copper_layer_mut(F_CU).shape.size = V2::new(hole, hole);
        let expansion = boardless_mask_expansion(&pad, layer);
        features.add_pad_shape(self.board, &pad, false, layer, expansion);
    }

    fn last_feature(features: &FeaturesManager) -> usize {
        features.feature_count().wrapping_sub(1)
    }

    fn add_track(&mut self, features: &mut FeaturesManager, layer: PcbLayerId, index: usize) {
        let Some(&subnet) = self.track_subnets.get(&index) else { return };
        let layer_name = features.layer_name.clone();
        match &self.board.tracks[index] {
            BoardTrack::Track(track) => {
                let mut shape = EdaShape::new(if track.mid.is_some() { ShapeType::Arc } else { ShapeType::Segment });
                match track.mid {
                    Some(mid) => shape.set_arc_geometry(track.start, mid, track.end),
                    None => {
                        shape.start = track.start;
                        shape.end = track.end;
                    }
                }
                shape.stroke.width = track.width;
                features.add_shape(self.board, &shape, UNDEFINED_LAYER);
                self.eda.add_feature_id(subnet, FeatureIdType::Copper, &layer_name, Self::last_feature(features));
            }
            BoardTrack::Via(via) => {
                let hole = if layer != UNDEFINED_LAYER {
                    layer_name.contains("plugging")
                } else {
                    layer_name.contains("drill") || layer_name.contains("filling") || layer_name.contains("capping")
                };
                let geometry = Attr::Geometry(format!("VIA_RoundD{}", via.width(layer)));
                if hole {
                    self.add_via_drill_hole(features, via, layer);
                    self.eda.add_feature_id(subnet, FeatureIdType::Hole, &layer_name, Self::last_feature(features));
                    features.add_attribute_to_last(Attr::Drill(Drill::Via));
                } else {
                    self.add_via(features, index, via, layer);
                    self.eda.add_feature_id(subnet, FeatureIdType::Copper, &layer_name, Self::last_feature(features));
                    features.add_attribute_to_last(Attr::PadUsage(PadUsage::Via));
                }
                features.add_attribute_to_last(geometry);
            }
        }
    }

    fn add_zone(&mut self, features: &mut FeaturesManager, layer: PcbLayerId, index: usize) {
        let zone = &self.board.zones[index];
        let fill = zone.fill_poly_set(layer);
        let layer_name = features.layer_name.clone();
        for ii in 0..fill.outline_count() {
            features.add_contour(&fill, ii, FillType::FilledShape);
            let Some(&subnet) = self.plane_subnets.get(&(layer, index)) else { return };
            self.eda.add_feature_id(subnet, FeatureIdType::Copper, &layer_name, Self::last_feature(features));
            if zone.teardrop_type != TeardropType::None {
                features.add_attribute_to_last(Attr::TearDrop);
            }
        }
    }

    /// `plot_text` of `add_text`: one line of text as line and surface features with the text as attribute.
    fn plot_text(&self, features: &mut FeaturesManager, pos: V2, line: &str, base: &EdaText, rotation: crate::pcb::trigo::EdaAngle) {
        let font = get_font(&base.font_name, base.bold, base.italic, &[]);
        let mut attrs = attributes(base, rotation);
        attrs.stroke_width = base.effective_pen_width();
        attrs.multiline = false;
        let mut pen_width = attrs.stroke_width;
        if pen_width == 0 && attrs.bold {
            pen_width = crate::font::text::pen_size_for_bold(attrs.size.x.min(attrs.size.y));
        }
        let pen_width = pen_width.abs();
        let label = || Attr::String(line.to_string());
        let push_points = |features: &mut FeaturesManager, points: &mut VecDeque<V2>| {
            if points.len() < 2 {
                return;
            }
            if points.len() < 3 {
                features.add_feature_line(points[0], points[points.len() - 1], pen_width as i64);
                features.add_attribute_to_last(label());
            } else {
                for ii in 0..points.len() - 1 {
                    features.add_feature_line(points[ii], points[ii + 1], pen_width as i64);
                    features.add_attribute_to_last(label());
                }
            }
            points.clear();
        };
        let mut points: VecDeque<V2> = VecDeque::new();
        for glyph in font.draw(line, pos, V2::ZERO, &attrs, &Metrics::DEFAULT) {
            match &glyph {
                Glyph::Stroke(_) => {
                    for segment in glyph.stroke_segments() {
                        let (p1, p2) = (segment.start, segment.end);
                        if points.is_empty() {
                            points.push_back(p1);
                            points.push_back(p2);
                        } else if Some(&p1) == points.back() {
                            points.push_back(p2);
                        } else if Some(&p2) == points.front() {
                            points.push_front(p1);
                        } else if Some(&p1) == points.front() {
                            points.push_front(p2);
                        } else if Some(&p2) == points.back() {
                            points.push_back(p1);
                        } else {
                            push_points(features, &mut points);
                            points.push_back(p1);
                            points.push_back(p2);
                        }
                    }
                }
                Glyph::Outline(outline) => {
                    let mut glyph_set = ShapePolySet::new();
                    for polygon in &outline.polygons {
                        let mut chains = vec![ShapeLineChain::from_points(&polygon.outline, true)];
                        chains.extend(polygon.holes.iter().map(|hole| ShapeLineChain::from_points(hole, true)));
                        glyph_set.add_polygon(&chains);
                    }
                    if glyph_set.has_holes() {
                        glyph_set.fracture(true);
                    }
                    for index in 0..glyph_set.outline_count() {
                        let chain = glyph_set.coutline(index).clone();
                        if chain.point_count() < 3 {
                            continue;
                        }
                        let mut poly_set = ShapePolySet::new();
                        poly_set.add_outline(&chain);
                        features.add_contour(&poly_set, 0, FillType::FilledShape);
                        features.add_attribute_to_last(label());
                    }
                }
            }
        }
        if !points.is_empty() {
            push_points(features, &mut points);
        }
    }

    /// `add_text` for a `PCB_TEXT` or `PCB_FIELD`.
    fn add_text(&self, features: &mut FeaturesManager, footprint: Option<&Footprint>, text: &Text) {
        let shown = shown_text(self.board, footprint, text, 0);
        if !text.base.visible || shown.is_empty() {
            return;
        }
        let rotation = draw_rotation(&text.base, footprint.is_some());
        if text.knockout {
            let mut poly_set = ShapePolySet::new();
            text_to_poly_set(self.board, footprint, text, text.knockout, &mut poly_set, 0, self.board.design.max_error, ErrorLoc::Inside);
            poly_set.fracture(true);
            for ii in 0..poly_set.outline_count() {
                features.add_contour(&poly_set, ii, FillType::FilledShape);
                features.add_attribute_to_last(Attr::String(shown.clone()));
            }
        } else if text.base.multiline {
            let lines = split_lines(&shown);
            let item = TextItem { shown_text: shown.clone(), draw_pos: text.base.pos, attributes: attributes(&text.base, rotation) };
            let positions = item.line_positions(lines.len() as i32, &Metrics::DEFAULT);
            for (line, pos) in lines.iter().zip(positions) {
                self.plot_text(features, pos, line, &text.base, rotation);
            }
        } else {
            self.plot_text(features, text.base.pos, &shown, &text.base, rotation);
        }
    }

    /// `add_text` for a `PCB_TEXTBOX`, whose text always takes the multiline branch.
    fn add_textbox_text(&self, features: &mut FeaturesManager, textbox: &TextBox, shown: String) {
        if !textbox.text.visible || shown.is_empty() {
            return;
        }
        if textbox.knockout {
            let mut poly_set = textbox_text_to_poly_set(self.board, textbox, &shown, self.board.design.max_error);
            poly_set.fracture(true);
            for ii in 0..poly_set.outline_count() {
                features.add_contour(&poly_set, ii, FillType::FilledShape);
                features.add_attribute_to_last(Attr::String(shown.clone()));
            }
            return;
        }
        let rotation = textbox.text.angle;
        let lines = split_lines(&shown);
        let draw_pos = textbox_draw_pos(self.board, textbox, false);
        let item = TextItem { shown_text: shown.clone(), draw_pos, attributes: attributes(&textbox.text, rotation) };
        for (line, pos) in lines.iter().zip(item.line_positions(lines.len() as i32, &Metrics::DEFAULT)) {
            self.plot_text(features, pos, line, &textbox.text, rotation);
        }
    }

    fn add_pad(&mut self, features: &mut FeaturesManager, layer: PcbLayerId, fi: usize, pi: usize) {
        let Some(&subnet) = self.pad_subnets.get(&(fi, pi)) else { return };
        let footprint = &self.board.footprints[fi];
        let pad = &footprint.pads[pi];
        let layer_name = features.layer_name.clone();
        let has_hole = pad.padstack.drill.size.x > 0 && pad.padstack.drill.size.y > 0;
        if layer != UNDEFINED_LAYER {
            let expansion = pad_expansion(self, pad, Some(footprint), layer);
            features.add_pad_shape(self.board, pad, footprint.is_flipped(), layer, expansion);
            self.eda.add_feature_id(subnet, FeatureIdType::Copper, &layer_name, Self::last_feature(features));
            features.add_attribute_to_last(Attr::PadUsage(PadUsage::Toeprint));
            if !has_hole {
                features.add_attribute_to_last(Attr::Smd);
            }
        } else if layer_name.contains("drill") {
            let mut dummy = pad.clone();
            dummy.padstack.mode = PadstackMode::Normal;
            let drill = pad.padstack.drill.size;
            let shape = &mut dummy.padstack.copper_layer_mut(F_CU).shape;
            shape.shape = if drill.x == drill.y { PadShape::Circle } else { PadShape::Oval };
            shape.offset = V2::ZERO;
            shape.size = drill;
            features.add_pad_shape(self.board, &dummy, footprint.is_flipped(), layer, V2::ZERO);
            if pad.attribute == PadAttrib::Pth {
                self.eda.add_feature_id(subnet, FeatureIdType::Hole, &layer_name, Self::last_feature(features));
                features.add_attribute_to_last(Attr::Drill(Drill::Plated));
            } else {
                features.add_attribute_to_last(Attr::Drill(Drill::NonPlated));
            }
        }
    }

    /// `InitFeatureList`.
    pub(super) fn init_feature_list(&mut self, features: &mut FeaturesManager, layer: PcbLayerId, items: &[Item]) {
        let board = self.board;
        for &item in items {
            match item {
                Item::Track(index) => self.add_track(features, layer, index),
                Item::Zone(index) => self.add_zone(features, layer, index),
                Item::Pad(fi, pi) => self.add_pad(features, layer, fi, pi),
                Item::Field(fi, index) => {
                    let footprint = &board.footprints[fi];
                    self.add_text(features, Some(footprint), &footprint.fields[index].text);
                }
                Item::Drawing(index) => self.add_drawing(features, layer, None, &board.drawings[index]),
                Item::FootprintDrawing(fi, index) => {
                    let footprint = &board.footprints[fi];
                    self.add_drawing(features, layer, Some(footprint), &footprint.drawings[index]);
                }
            }
        }
    }

    /// The drawing cases of `InitFeatureList`.
    fn add_drawing(&self, features: &mut FeaturesManager, layer: PcbLayerId, footprint: Option<&Footprint>, drawing: &Drawing) {
        match drawing {
            Drawing::Shape(shape) => features.add_shape(self.board, &shape.base, layer),
            Drawing::Text(text) => self.add_text(features, footprint, text),
            Drawing::TextBox(textbox) => {
                self.add_textbox_text(features, textbox, textbox_shown_text(self.board, footprint, textbox, 0));
                if textbox.border_enabled {
                    features.add_shape(self.board, &textbox.shape, layer);
                }
            }
            Drawing::Dimension(dimension) => {
                self.add_text(features, footprint, &dimension.text);
                let mut temp_shape = EdaShape::new(ShapeType::Segment);
                temp_shape.stroke = Stroke::new(dimension.line_thickness, LineStyle::Solid);
                for shape in dimension_shapes(self.board, footprint, dimension) {
                    match shape {
                        DimShape::Segment(seg) => {
                            temp_shape.shape = ShapeType::Segment;
                            (temp_shape.start, temp_shape.end) = (seg.a, seg.b);
                        }
                        DimShape::Circle(center, radius) => {
                            temp_shape.shape = ShapeType::Circle;
                            temp_shape.fill = FillType::NoFill;
                            (temp_shape.start, temp_shape.end) = (center, V2::new(center.x + radius, center.y));
                        }
                    }
                    features.add_shape(self.board, &temp_shape, layer);
                }
            }
            Drawing::Table(table) => {
                for (index, cell) in table.cells.iter().enumerate() {
                    self.add_textbox_text(features, &cell.textbox, table_cell_shown_text(self.board, footprint, table, index, 0));
                }
                for (start, end, stroke) in draw_borders(self.board, table) {
                    if stroke.width > 0 {
                        features.add_feature_line(start, end, stroke.width as i64);
                    }
                }
            }
            Drawing::Barcode(barcode) => {
                let mut poly_set = ShapePolySet::new();
                barcode.transform_shape_to_polygon(self.board, footprint, &mut poly_set, layer, 0, self.board.design.max_error, ErrorLoc::Inside);
                poly_set.fracture(true);
                for ii in 0..poly_set.outline_count() {
                    features.add_contour(&poly_set, ii, FillType::FilledShape);
                }
            }
            Drawing::Target(_) | Drawing::ReferenceImage(_) => {}
        }
    }
}
