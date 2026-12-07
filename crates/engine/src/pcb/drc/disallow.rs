// Port of KiCad 10.0.8 pcbnew/drc/drc_test_provider_disallow.cpp. The rule-area-to-copper-zone cache that KiCad
// builds first is keyed on UNDEFINED_LAYER, which no lookup uses, so it is left out.

use crate::geom::vector2d::V2;
use crate::libeval::drc_rule::{DrcConstraintType, Severity};
use crate::properties::ItemRef;

use super::super::expr::item::ItemId;
use super::super::item::{PCB_ARC_T, PCB_BARCODE_T, PCB_FIELD_T, PCB_TABLE_T, PCB_TEXTBOX_T, PCB_TEXT_T, PCB_TRACE_T, PCB_ZONE_T};
use super::super::layer::{Lset, EDGE_CUTS, UNDEFINED_LAYER};
use super::code::DrcCode;
use super::describe::item_position;
use super::engine::Constraint;
use super::item_props::is_keepout_zone;
use super::phase::phase;
use super::provider::{extract_layer, DrcRun};
use super::rtree::DrcRtree;

fn has_hole(run: &DrcRun, item: ItemId) -> bool {
    match item.view(run.board.board) {
        ItemRef::Pad(pad) => pad.padstack.drill.size.x > 0 && pad.padstack.drill.size.y > 0,
        ItemRef::Via(_) => true,
        _ => false,
    }
}

fn check_text_on_edge_cuts(run: &mut DrcRun, item: ItemId) {
    let board = run.board.board;
    let ty = item.kicad_type(board);
    let is_text = matches!(ty, PCB_FIELD_T | PCB_TEXT_T | PCB_TEXTBOX_T | PCB_TABLE_T | PCB_BARCODE_T)
        || matches!(item.view(board), ItemRef::Dimension(_));
    if is_text && item.layer(board) == EDGE_CUTS {
        let violation = run.item(DrcCode::TextOnEdgecuts, &[item], item_position(run.board, item), EDGE_CUTS);
        run.report_violation(violation);
    }
}

fn check_anti_track_keepout(run: &mut DrcRun, track: ItemId, keepout: ItemId) {
    let shape = run.board.effective_shape(track, UNDEFINED_LAYER);
    let outline = run.board.zone_outline(keepout);
    let mut actual = 0;
    let mut pos = V2::ZERO;
    if outline.collide_shape(shape.as_ref(), 0, Some(&mut actual), Some(&mut pos)) {
        let layer = extract_layer(track.layer_set(run.board.board));
        let violation = run.item(DrcCode::AllowedItems, &[track], pos, layer);
        run.report_violation(violation);
    }
}

fn report_disallow(run: &mut DrcRun, item: ItemId, constraint: &Constraint, is_track_or_arc: bool) {
    let Some(rule) = constraint.parent_rule else { return };
    let implicit = run.engine.rules[rule].is_implicit();
    if is_track_or_arc && implicit {
        return;
    }
    let layer = extract_layer(item.layer_set(run.board.board));
    let mut pos = item_position(run.board, item);
    if implicit {
        if let Some(keepout) = run.engine.implicit_keepout(rule) {
            let shape = run.board.effective_shape(item, layer);
            let mut actual = 0;
            run.board.zone_outline(keepout).collide_shape(shape.as_ref(), 0, Some(&mut actual), Some(&mut pos));
        }
    }
    let mut violation = run.item(DrcCode::AllowedItems, &[item], pos, layer);
    violation.set_error_detail(&format!("({})", constraint.name(run.engine)));
    violation.rule = Some(run.rule_of(rule));
    run.report_violation(violation);
}

fn check_item(run: &mut DrcRun, anti_track_keepouts: &DrcRtree, item: ItemId) {
    let _item = super::phase::accrue("disallow item");
    if !run.is_error_limit_exceeded(DrcCode::TextOnEdgecuts) {
        let _edge = super::phase::accrue("disallow text on edge");
        check_text_on_edge_cuts(run, item);
    }
    if run.is_error_limit_exceeded(DrcCode::AllowedItems) || is_keepout_zone(run.board.board, item) {
        return;
    }
    let ty = item.kicad_type(run.board.board);
    let is_track_or_arc = ty == PCB_TRACE_T || ty == PCB_ARC_T;
    if is_track_or_arc {
        let layer = item.layer(run.board.board);
        let mut keepouts = Vec::new();
        let mut visitor = |other: ItemId| {
            keepouts.push(other);
            true
        };
        let max_physical_clearance = run.caches.max_physical_clearance;
        anti_track_keepouts.query_colliding(run.board, item, layer, layer, None, Some(&mut visitor), max_physical_clearance);
        for keepout in keepouts {
            check_anti_track_keepout(run, item, keepout);
        }
    }
    let rules = super::phase::accrue("disallow eval");
    let constraint = run.engine.eval_rules(run.board, DrcConstraintType::Disallow, Some(item), None, UNDEFINED_LAYER);
    drop(rules);
    if constraint.disallow_flags != 0 && constraint.severity(run.engine) != Severity::Ignore {
        report_disallow(run, item, &constraint, is_track_or_arc);
    }
    let _hole = super::phase::accrue("disallow hole");
    if has_hole(run, item) {
        let constraint = run.engine.eval_hole_proxy_rules(run.board, DrcConstraintType::Disallow, item, UNDEFINED_LAYER);
        if constraint.disallow_flags != 0 && constraint.severity(run.engine) != Severity::Ignore {
            report_disallow(run, item, &constraint, is_track_or_arc);
        }
    }
}

pub fn run(run: &mut DrcRun) -> bool {
    let setup = phase("disallow: setup");
    let mut anti_track_keepouts = DrcRtree::new();
    let mut zones = Vec::new();
    run.for_each_geometry_item(&[PCB_ZONE_T], Lset(u128::MAX), |item| {
        zones.push(item);
        true
    });
    let (mut anti_copper_keepouts, mut copper_zones) = (0, 0);
    for &item in &zones {
        let ItemRef::Zone(zone) = item.view(run.board.board) else { continue };
        if zone.is_rule_area {
            anti_copper_keepouts += usize::from(zone.do_not_allow_zone_fills);
            if zone.do_not_allow_tracks {
                for layer in zone.layers.seq() {
                    anti_track_keepouts.insert(run.board, item, layer, 0, false);
                }
            }
        } else if zone.is_on_copper_layer() {
            copper_zones += 1;
        }
    }
    let cached = anti_copper_keepouts * copper_zones;
    let total = zones.len() + cached;
    let mut items = Vec::new();
    run.for_each_geometry_item(&[], Lset(u128::MAX), |item| {
        items.push(item);
        true
    });
    let units: Vec<(usize, ItemId)> = items.into_iter().enumerate().collect();
    drop(setup);
    let _items = phase("disallow: items");
    run.for_each_unit(&units, |run, &(index, item)| {
        check_item(run, &anti_track_keepouts, item);
        run.report_progress_every(cached + index, total, 250);
    });
    !run.cancelled
}
