// Port of KiCad 10.0.8 pcbnew/drc/drc_test_provider_text_dims.cpp.

use crate::font::{get_font, Glyph, Metrics};
use crate::geom::corner_strategy::CornerStrategy;
use crate::geom::shape::ARC_LOW_DEF;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::vector2d::V2;
use crate::libeval::drc_rule::{DrcConstraintType, Severity};
use crate::properties::ItemRef;

use super::super::board::Board;
use super::super::expr::item::ItemId;
use super::super::item::{PCB_DIMENSION_T, PCB_FIELD_T, PCB_TABLECELL_T, PCB_TEXTBOX_T, PCB_TEXT_T};
use super::super::layer::Lset;
use super::super::text::{EdaText, Text};
use super::super::text_polygons::{attributes, draw_rotation};
use super::super::text_vars::shown_text;
use super::code::DrcCode;
use super::describe::item_position;
use super::provider::DrcRun;

pub const ITEM_TYPES: [i32; 5] = [PCB_FIELD_T, PCB_TEXT_T, PCB_TEXTBOX_T, PCB_TABLECELL_T, PCB_DIMENSION_T];

/// The `EDA_TEXT` of a text item, as a `PCB_TEXT` for `GetShownText`.
pub fn text_of(board: &Board, item: ItemId) -> Option<Text> {
    let layer = item.layer(board);
    let wrap = |base: &EdaText| Text { base: base.clone(), layer, knockout: false, locked: false, uuid: item.uuid(board) };
    match item.view(board) {
        ItemRef::PcbText(text) => Some(text.clone()),
        ItemRef::PcbField(field) => Some(field.text.clone()),
        ItemRef::Dimension(dimension) => Some(dimension.text.clone()),
        ItemRef::PcbTextBox(textbox) => Some(wrap(&textbox.text)),
        ItemRef::PcbTableCell(cell) => Some(wrap(&cell.textbox.text)),
        _ => None,
    }
}

/// One glyph of `EDA_TEXT::GetRenderCache` as a polygon set: the cache stored in the board when it matches the
/// shown text and rotation, else the font's glyphs.
fn outline_glyphs(text: &EdaText, shown: &str, in_footprint: bool) -> Vec<ShapePolySet> {
    let rotation = draw_rotation(text, in_footprint);
    let mut glyphs = Vec::new();
    if let Some(cache) = text.render_cache.as_ref().filter(|cache| cache.text == shown && cache.angle == rotation) {
        for glyph in &cache.glyphs {
            let mut poly = ShapePolySet::new();
            for polygon in glyph {
                let outline = poly.new_outline();
                for (index, chain) in polygon.iter().enumerate() {
                    let hole = if index == 0 { -1 } else { poly.new_hole(outline) };
                    for &point in &chain.points {
                        poly.append(point, outline, hole);
                    }
                }
            }
            glyphs.push(poly);
        }
        return glyphs;
    }
    let font = get_font(&text.font_name, text.bold, text.italic, &[]);
    for glyph in font.draw(shown, text.pos, V2::ZERO, &attributes(text, rotation), &Metrics::DEFAULT) {
        let Glyph::Outline(outline_glyph) = glyph else { continue };
        let mut poly = ShapePolySet::new();
        for polygon in &outline_glyph.polygons {
            let outline = poly.new_outline();
            for &point in &polygon.outline {
                poly.append(point, outline, -1);
            }
            for hole_points in &polygon.holes {
                let hole = poly.new_hole(outline);
                for &point in hole_points {
                    poly.append(point, outline, hole);
                }
            }
        }
        glyphs.push(poly);
    }
    glyphs
}

fn hole_total(poly: &ShapePolySet) -> i32 {
    (0..poly.outline_count()).map(|outline| poly.hole_count(outline)).sum()
}

/// The glyph test of `checkTextThickness` for an outline font: a stroke that collapses or an area that changes by
/// more than a tenth when the glyph is deflated and inflated by half the minimum.
fn outline_glyphs_too_thin(glyphs: &[ShapePolySet], minimum: i32) -> bool {
    for glyph in glyphs {
        let outline_count = glyph.outline_count();
        if outline_count == 0 {
            continue;
        }
        let hole_count = hole_total(glyph);
        let mut poly = glyph.clone_drop_triangulation();
        poly.deflate(minimum / 2, CornerStrategy::ChamferAllCorners, ARC_LOW_DEF);
        poly.simplify();
        if poly.outline_count() != outline_count || hole_total(&poly) != hole_count {
            return true;
        }
        let glyph_area = glyph.area();
        if glyph_area == 0.0 {
            continue;
        }
        poly.inflate(minimum / 2, CornerStrategy::ChamferAllCorners, ARC_LOW_DEF, true);
        if (poly.area() - glyph_area).abs() / glyph_area > 0.1 {
            return true;
        }
    }
    false
}

fn check_text_thickness(run: &mut DrcRun, item: ItemId, text: &Text) {
    let board = run.board.board;
    let layer = item.layer(board);
    let constraint = run.engine.eval_rules(run.board, DrcConstraintType::TextThickness, Some(item), None, layer);
    if constraint.severity(run.engine) == Severity::Ignore {
        return;
    }
    let position = item_position(run.board, item);
    let base = &text.base;
    if base.is_outline_font() {
        if !constraint.value.has_min() || constraint.value.min() <= 0 {
            return;
        }
        let footprint = item.parent_footprint().map(|fp| &board.footprints[fp]);
        let shown = shown_text(board, footprint, text, 0);
        if outline_glyphs_too_thin(&outline_glyphs(base, &shown, footprint.is_some()), constraint.value.min()) {
            let mut violation = run.item(DrcCode::TextThickness, &[item], position, layer);
            violation.set_error_detail("(TrueType font characters with insufficient stroke weight)");
            violation.rule = run.violating_rule(&constraint);
            run.report_violation(violation);
        }
        return;
    }
    let actual = base.effective_pen_width();
    let name = constraint.name(run.engine);
    if constraint.value.has_min() && actual < constraint.value.min() {
        let mut violation = run.item(DrcCode::TextThickness, &[item], position, layer);
        violation.set_error_detail(&run.format_msg("(%s min thickness %s; actual %s)", &name, constraint.value.min() as f64, actual as f64));
        violation.rule = run.violating_rule(&constraint);
        run.report_violation(violation);
    }
    if constraint.value.has_max() && actual > constraint.value.max() {
        let mut violation = run.item(DrcCode::TextThickness, &[item], position, layer);
        violation.set_error_detail(&run.format_msg("(%s max thickness %s; actual %s)", &name, constraint.value.max() as f64, actual as f64));
        violation.rule = run.violating_rule(&constraint);
        run.report_violation(violation);
    }
}

fn check_text_height(run: &mut DrcRun, item: ItemId, text: &Text) {
    let layer = item.layer(run.board.board);
    let constraint = run.engine.eval_rules(run.board, DrcConstraintType::TextHeight, Some(item), None, layer);
    if constraint.severity(run.engine) == Severity::Ignore {
        return;
    }
    let actual = text.base.size.y;
    let position = item_position(run.board, item);
    let name = constraint.name(run.engine);
    if constraint.value.has_min() && actual < constraint.value.min() {
        let mut violation = run.item(DrcCode::TextHeight, &[item], position, layer);
        violation.set_error_detail(&run.format_msg("(%s min height %s; actual %s)", &name, constraint.value.min() as f64, actual as f64));
        violation.rule = run.violating_rule(&constraint);
        run.report_violation(violation);
    }
    if constraint.value.has_max() && actual > constraint.value.max() {
        let mut violation = run.item(DrcCode::TextHeight, &[item], position, layer);
        violation.set_error_detail(&run.format_msg("(%s max height %s; actual %s)", &name, constraint.value.max() as f64, actual as f64));
        violation.rule = run.violating_rule(&constraint);
        run.report_violation(violation);
    }
}

pub fn run(run: &mut DrcRun) -> bool {
    if run.is_error_limit_exceeded(DrcCode::TextHeight) && run.is_error_limit_exceeded(DrcCode::TextThickness) {
        return true;
    }
    if !run.engine.has_rules_for_constraint_type(DrcConstraintType::TextHeight)
        && !run.engine.has_rules_for_constraint_type(DrcConstraintType::TextThickness)
    {
        return true;
    }
    let mut items = Vec::new();
    run.for_each_geometry_item(&ITEM_TYPES, Lset(u128::MAX), |item| {
        items.push(item);
        true
    });
    for item in items {
        let Some(text) = text_of(run.board.board, item) else { continue };
        if !text.base.visible {
            continue;
        }
        let mut strikes = 0;
        if run.is_error_limit_exceeded(DrcCode::TextThickness) {
            strikes += 1;
        } else {
            check_text_thickness(run, item, &text);
        }
        if run.is_error_limit_exceeded(DrcCode::TextHeight) {
            strikes += 1;
        } else {
            check_text_height(run, item, &text);
        }
        if strikes >= 2 {
            break;
        }
    }
    true
}
