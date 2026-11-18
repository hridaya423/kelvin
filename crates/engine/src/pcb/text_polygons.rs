// Port of KiCad 10.0.8 pcbnew/pcb_text.cpp (GetShownText, GetDrawRotation, TransformTextToPolySet, buildBoundingHull,
// TransformShapeToPolygon), with the text variables of FOOTPRINT::ResolveTextVar and BOARD::ResolveTextVar.

use crate::font::strings::{resolve_text_vars, restore_escaped_markers, unescape_string};
use crate::font::{get_font, Angle, Glyph, HAlign as FontHAlign, Metrics, TextAttributes, VAlign as FontVAlign};
use crate::geom::convert_basic_shapes_to_polygon::transform_oval_to_polygon;
use crate::geom::corner_strategy::CornerStrategy;
use crate::geom::shape::{ErrorLoc, Shape};
use crate::geom::shape_compound::ShapeCompound;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::shape_segment::ShapeSegment;
use crate::geom::V2;
use crate::kiid::Kiid;

use super::board::Board;
use super::footprint::Footprint;
use super::item_polygons::geom_angle;
use super::text::{EdaText, FieldId, HAlign, Text, VAlign};
use super::trigo::{rotate_point_about, EdaAngle, ANGLE_180, ANGLE_90};
use super::units::ki_round;

pub(crate) fn footprint_resolve(board: &Board, footprint: &Footprint, token: &mut String, depth: i32) -> bool {
    let field_shown = |id: Option<FieldId>, name: &str| {
        footprint
            .fields
            .iter()
            .find(|f| id.map_or(f.name() == name, |id| f.id == id))
            .map(|f| shown_text(board, Some(footprint), &f.text, depth + 1))
    };
    match token.as_str() {
        "REFERENCE" => *token = field_shown(Some(FieldId::Reference), "").unwrap_or_default(),
        "VALUE" => *token = field_shown(Some(FieldId::Value), "").unwrap_or_default(),
        "LAYER" => *token = board.layer_name(footprint.layer),
        "FOOTPRINT_LIBRARY" => *token = footprint.fpid.library.clone(),
        "FOOTPRINT_NAME" => *token = footprint.fpid.item.clone(),
        name => match field_shown(None, name) {
            Some(text) => *token = text,
            None => return board_resolve(board, token, depth + 1),
        },
    }
    true
}

fn board_resolve(board: &Board, token: &mut String, depth: i32) -> bool {
    if let Some((reference, remainder)) = token.split_once(':') {
        let by_uuid = Kiid::parse(reference).and_then(|id| board.footprints.iter().find(|fp| fp.uuid == id));
        if let Some(footprint) = by_uuid {
            let mut remainder = remainder.to_string();
            if footprint_resolve(board, footprint, &mut remainder, depth + 1) {
                *token = remainder;
                return true;
            }
        } else {
            let reference_lower = reference.to_lowercase();
            *token = match board.footprints.iter().find(|fp| fp.reference().to_lowercase() == reference_lower) {
                Some(footprint) => {
                    let mut resolved = remainder.to_string();
                    if footprint_resolve(board, footprint, &mut resolved, depth + 1) {
                        resolved
                    } else {
                        format!("<Unresolved: {}:{}>", footprint.reference(), remainder)
                    }
                }
                None => format!("<Unknown reference: {reference}>"),
            };
            return true;
        }
    }
    let title_block = &board.title_block;
    let value = match token.as_str() {
        "ISSUE_DATE" => Some(title_block.date.clone()),
        "REVISION" => Some(title_block.revision.clone()),
        "TITLE" => Some(title_block.title.clone()),
        "COMPANY" => Some(title_block.company.clone()),
        name => name
            .strip_prefix("COMMENT")
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|n| (1..=9).contains(n))
            .map(|n| title_block.comments[n - 1].clone())
            .or_else(|| board.properties.get(name).cloned()),
    };
    match value {
        Some(value) => {
            *token = value;
            true
        }
        None => false,
    }
}

/// `PCB_TEXT::GetShownText( true, aDepth )`.
pub fn shown_text(board: &Board, footprint: Option<&Footprint>, text: &Text, depth: i32) -> String {
    let resolver = |token: &mut String| -> bool {
        if token == "LAYER" {
            *token = board.layer_name(text.layer);
            return true;
        }
        if let Some(footprint) = footprint {
            if footprint_resolve(board, footprint, token, depth + 1) {
                return true;
            }
        }
        board_resolve(board, token, depth + 1)
    };
    let mut shown = unescape_string(&text.base.text);
    if shown.contains("${") || shown.contains("@{") {
        let mut depth = depth;
        shown = resolve_text_vars(&shown, Some(&resolver), &mut depth);
    }
    restore_escaped_markers(&shown)
}

/// `PCB_TEXT::GetDrawRotation`.
pub fn draw_rotation(text: &EdaText, in_footprint: bool) -> EdaAngle {
    let mut rotation = text.angle;
    if in_footprint && text.keep_upright {
        while rotation > ANGLE_90 {
            rotation = rotation - ANGLE_180;
        }
        while rotation <= -ANGLE_90 {
            rotation = rotation + ANGLE_180;
        }
    } else {
        rotation = rotation.normalized();
    }
    rotation
}

pub fn attributes(text: &EdaText, rotation: EdaAngle) -> TextAttributes {
    TextAttributes {
        font_name: text.font_name.clone(),
        halign: match text.h_align {
            HAlign::Left => FontHAlign::Left,
            HAlign::Center => FontHAlign::Center,
            HAlign::Right => FontHAlign::Right,
        },
        valign: match text.v_align {
            VAlign::Top => FontVAlign::Top,
            VAlign::Center => FontVAlign::Center,
            VAlign::Bottom => FontVAlign::Bottom,
        },
        angle: Angle::from_degrees(rotation.degrees()),
        line_spacing: text.line_spacing,
        stroke_width: text.stroke_width,
        italic: text.italic,
        bold: text.bold,
        underlined: false,
        mirrored: text.mirrored,
        multiline: text.multiline,
        size: text.size,
        keep_upright: text.keep_upright,
    }
}

fn append_outline(buffer: &mut ShapePolySet, points: &[V2]) {
    let outline = buffer.new_outline();
    for &p in points {
        buffer.append(p, outline, -1);
    }
}

/// The text shape that `TransformTextToPolySet` draws through `CALLBACK_GAL`, before `Simplify`.
fn rendered_text(text: &EdaText, shown: &str, rotation: EdaAngle, max_error: i32, error_loc: ErrorLoc) -> ShapePolySet {
    let pen_width = text.effective_pen_width();
    let mut shape = ShapePolySet::new();
    let cache = text.render_cache.as_ref().filter(|c| text.is_outline_font() && c.text == shown && c.angle == rotation);
    if let Some(cache) = cache {
        for polygon in cache.glyphs.iter().flatten() {
            if let Some(outline) = polygon.first() {
                append_outline(&mut shape, &outline.points);
            }
        }
        return shape;
    }
    let font = get_font(&text.font_name, text.bold, text.italic, &[]);
    for glyph in font.draw(shown, text.pos, V2::ZERO, &attributes(text, rotation), &Metrics::DEFAULT) {
        match &glyph {
            Glyph::Stroke(_) => {
                for segment in glyph.stroke_segments() {
                    transform_oval_to_polygon(&mut shape, segment.start, segment.end, pen_width, max_error, error_loc, 0);
                }
            }
            Glyph::Outline(outline) => {
                for polygon in &outline.polygons {
                    append_outline(&mut shape, &polygon.outline);
                }
            }
        }
    }
    shape
}

/// `PCB_TEXT::TransformTextToPolySet` for text that is not a knockout, with no clearance and `ERROR_INSIDE`.
pub fn simplified_text_shape(text: &EdaText, shown: &str, rotation: EdaAngle, max_error: i32) -> ShapePolySet {
    let mut shape = rendered_text(text, shown, rotation, max_error, ErrorLoc::Inside);
    shape.simplify();
    shape
}

fn glyph_poly_set(chains: &[Vec<V2>]) -> ShapePolySet {
    let mut set = ShapePolySet::new();
    let Some((outline, holes)) = chains.split_first() else { return set };
    let index = set.add_outline(&ShapeLineChain::from_points(outline, true));
    for hole in holes {
        set.add_hole(&ShapeLineChain::from_points(hole, true), index);
    }
    set
}

/// `EDA_TEXT::GetEffectiveTextShape( true )`: a segment per stroke, the glyph area per outline glyph. KiCad adds the
/// triangles of each outline glyph; the glyph's polygon covers the same area.
pub fn effective_text_shape(board: &Board, footprint: Option<&Footprint>, text: &Text) -> ShapeCompound {
    let base = &text.base;
    let shown = shown_text(board, footprint, text, 0);
    let rotation = draw_rotation(base, footprint.is_some());
    let pen_width = base.effective_pen_width();
    let mut compound = ShapeCompound::new();
    let cache = base.render_cache.as_ref().filter(|c| base.is_outline_font() && c.text == shown && c.angle == rotation);
    if let Some(cache) = cache {
        for polygon in cache.glyphs.iter().flatten() {
            let chains: Vec<Vec<V2>> = polygon.iter().map(|chain| chain.points.clone()).collect();
            compound.add_shape(Shape::PolySet(glyph_poly_set(&chains)));
        }
        return compound;
    }
    let font = get_font(&base.font_name, base.bold, base.italic, &[]);
    for glyph in font.draw(&shown, base.pos, V2::ZERO, &attributes(base, rotation), &Metrics::DEFAULT) {
        match &glyph {
            Glyph::Stroke(_) => {
                for segment in glyph.stroke_segments() {
                    compound.add_shape(Shape::Segment(ShapeSegment::new(segment.start, segment.end, pen_width)));
                }
            }
            Glyph::Outline(outline) => {
                for polygon in &outline.polygons {
                    let chains: Vec<Vec<V2>> = std::iter::once(polygon.outline.clone()).chain(polygon.holes.iter().cloned()).collect();
                    compound.add_shape(Shape::PolySet(glyph_poly_set(&chains)));
                }
            }
        }
    }
    compound
}

/// `PCB_TEXT::GetEffectiveShape`.
pub fn text_effective_shape(board: &Board, footprint: Option<&Footprint>, text: &Text, max_error: i32) -> Shape {
    if text.knockout {
        let mut shape = ShapePolySet::new();
        text_to_poly_set(board, footprint, text, true, &mut shape, 0, max_error, ErrorLoc::Inside);
        return Shape::PolySet(shape);
    }
    Shape::Compound(effective_text_shape(board, footprint, text))
}

/// `PCB_TEXT::buildBoundingHull`.
fn build_bounding_hull(buffer: &mut ShapePolySet, rendered: &ShapePolySet, clearance: i32, rotation: EdaAngle, draw_pos: V2) {
    let mut poly = rendered.clone();
    poly.rotate(geom_angle(-rotation), draw_pos);
    let rect = poly.bbox(clearance);
    let origin = rect.origin();
    let (right, bottom) = (rect.right(), rect.bottom());
    let corners = [origin, V2::new(right, origin.y), V2::new(right, bottom), V2::new(origin.x, bottom)];
    let corners: Vec<V2> = corners.iter().map(|&c| rotate_point_about(c, draw_pos, rotation)).collect();
    append_outline(buffer, &corners);
}

/// `GetKnockoutTextMargin`.
pub fn knockout_text_margin(size: V2, thickness: i32) -> i32 {
    ki_round(thickness as f64 / 2.0).max(ki_round(size.y as f64 / 9.0))
}

/// `PCB_TEXT::TransformTextToPolySet`, with `knockout` standing for `IsKnockout()`.
#[allow(clippy::too_many_arguments)]
pub fn text_to_poly_set(
    board: &Board,
    footprint: Option<&Footprint>,
    text: &Text,
    knockout: bool,
    buffer: &mut ShapePolySet,
    mut clearance: i32,
    max_error: i32,
    error_loc: ErrorLoc,
) {
    let shown = shown_text(board, footprint, text, 0);
    let rotation = draw_rotation(&text.base, footprint.is_some());
    let mut shape = rendered_text(&text.base, &shown, rotation, max_error, error_loc);
    shape.simplify();
    if knockout {
        let margin = knockout_text_margin(text.base.size, text.base.effective_pen_width());
        let mut hull = ShapePolySet::new();
        build_bounding_hull(&mut hull, &shape, margin + clearance, rotation, text.base.pos);
        hull.boolean_subtract(&shape);
        buffer.append_set(&hull);
    } else {
        if clearance > 0 || error_loc == ErrorLoc::Outside {
            if error_loc == ErrorLoc::Outside {
                clearance += max_error;
            }
            shape.inflate(clearance, CornerStrategy::RoundAllCorners, max_error, false);
        }
        buffer.append_set(&shape);
    }
}

/// `PCB_TEXT::TransformShapeToPolygon`: the rotated bounding box of the rendered text.
pub fn text_to_polygon(
    board: &Board,
    footprint: Option<&Footprint>,
    text: &Text,
    buffer: &mut ShapePolySet,
    clearance: i32,
    max_error: i32,
    error_loc: ErrorLoc,
) {
    let shown = shown_text(board, footprint, text, 0);
    let rotation = draw_rotation(&text.base, footprint.is_some());
    let draw_pos = text.base.pos;
    let mut rendered = rendered_text(&text.base, &shown, rotation, max_error, error_loc);
    let poly = if text.knockout {
        let margin = knockout_text_margin(text.base.size, text.base.effective_pen_width());
        let mut hull = ShapePolySet::new();
        build_bounding_hull(&mut hull, &rendered, margin, rotation, draw_pos);
        hull
    } else {
        if error_loc == ErrorLoc::Outside {
            rendered.inflate(max_error, CornerStrategy::RoundAllCorners, max_error, false);
        }
        rendered
    };
    build_bounding_hull(buffer, &poly, clearance, rotation, draw_pos);
}
