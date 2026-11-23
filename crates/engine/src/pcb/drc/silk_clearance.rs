// Port of KiCad 10.0.8 pcbnew/drc/drc_test_provider_silk_clearance.cpp.

use std::collections::HashMap;

use crate::geom::shape::ShapeRef;
use crate::geom::vector2d::V2;
use crate::libeval::drc_rule::{DrcConstraintType, Severity};
use crate::properties::ItemRef;

use super::super::board_outline::update_board_outline;
use super::super::expr::item::ItemId;
use super::super::expr::ExprBoard;
use super::super::item::{PCB_SHAPE_T, PCB_ZONE_T};
use super::super::layer::{
    Lset, PcbLayerId, B_ADHES, B_CRTYD, B_CU, B_FAB, B_MASK, B_PASTE, B_SILKS, EDGE_CUTS, F_ADHES, F_CRTYD, F_CU, F_FAB, F_MASK, F_PASTE,
    F_SILKS, MARGIN,
};
use super::code::DrcCode;
use super::edge_clearance::ALL_BASIC_ITEMS;
use super::item_props::{has_hole, zone_of};
use super::provider::DrcRun;
use super::rtree::{DrcRtree, ItemWithShape};

const CLEARANCE_FORMAT: &str = "(%s clearance %s; actual %s)";

const LAYER_PAIRS: [(PcbLayerId, PcbLayerId); 18] = [
    (F_SILKS, F_SILKS),
    (F_SILKS, F_MASK),
    (F_SILKS, F_ADHES),
    (F_SILKS, F_PASTE),
    (F_SILKS, F_CRTYD),
    (F_SILKS, F_FAB),
    (F_SILKS, F_CU),
    (F_SILKS, EDGE_CUTS),
    (F_SILKS, MARGIN),
    (B_SILKS, B_SILKS),
    (B_SILKS, B_MASK),
    (B_SILKS, B_ADHES),
    (B_SILKS, B_PASTE),
    (B_SILKS, B_CRTYD),
    (B_SILKS, B_FAB),
    (B_SILKS, B_CU),
    (B_SILKS, EDGE_CUTS),
    (B_SILKS, MARGIN),
];

fn target_layers() -> Lset {
    Lset::of(&[F_CU, F_SILKS, F_MASK, F_ADHES, F_PASTE, F_CRTYD, F_FAB, B_CU, B_SILKS, B_MASK, B_ADHES, B_PASTE, B_CRTYD, B_FAB, EDGE_CUTS, MARGIN])
}

pub fn is_tented(board: &ExprBoard, item: ItemId, layer: PcbLayerId) -> bool {
    let ItemRef::Via(via) = item.view(board.board) else { return false };
    if !layer.is_front() && !layer.is_back() {
        return true;
    }
    let front = layer.is_front();
    let flag = if front { via.padstack.front_mask } else { via.padstack.back_mask };
    flag.unwrap_or(if front { board.board.design.tent_vias_front } else { board.board.design.tent_vias_back })
}

fn is_rule_area(board: &ExprBoard, item: ItemId) -> bool {
    item.kicad_type(board.board) == PCB_ZONE_T && zone_of(board.board, item).is_some_and(|zone| zone.is_rule_area)
}

pub fn run(run: &mut DrcRun) -> bool {
    let board = run.board;
    let pcb = board.board;
    let check_individual_mask_items = board.design.solder_mask_min_width <= 0;
    if run.is_error_limit_exceeded(DrcCode::SilkClearance) && run.is_error_limit_exceeded(DrcCode::SilkMaskClearance) {
        return true;
    }
    let largest = run.engine.query_worst_constraint(DrcConstraintType::SilkClearance, false).map_or(0, |worst| worst.value.min());
    let mut silk_tree = DrcRtree::new();
    let mut target_tree = DrcRtree::new();
    let mut silk_items = Vec::new();
    run.for_each_geometry_item(&ALL_BASIC_ITEMS, Lset::of(&[F_SILKS, B_SILKS]), |item| {
        silk_items.push(item);
        true
    });
    let mut target_items = Vec::new();
    run.for_each_geometry_item(&ALL_BASIC_ITEMS, target_layers(), |item| {
        target_items.push(item);
        true
    });
    let items = silk_items.len() + target_items.len();
    for (index, &item) in silk_items.iter().enumerate() {
        if !run.report_progress_every(index, items, 500) {
            return false;
        }
        if is_rule_area(board, item) {
            continue;
        }
        for layer in [F_SILKS, B_SILKS] {
            if item.is_on_layer(pcb, layer) {
                silk_tree.insert(board, item, layer, 0, true);
            }
        }
    }
    for (index, &item) in target_items.iter().enumerate() {
        if !run.report_progress_every(silk_items.len() + index, items, 500) {
            return false;
        }
        if is_rule_area(board, item) {
            continue;
        }
        for layer in item.layer_set(pcb).and(target_layers()).seq() {
            target_tree.insert(board, item, layer, 0, true);
        }
    }
    let outline = update_board_outline(pcb);
    let outline = (!outline.is_empty()).then_some(outline);
    let outline_bbox = outline.as_ref().map(|outline| outline.bbox(0));
    let mut outline_collision_cache: HashMap<*const ItemWithShape, bool> = HashMap::new();
    let mut visitor = |run: &mut DrcRun, pair: &(PcbLayerId, PcbLayerId), ref_entry: &ItemWithShape, test_entry: &ItemWithShape, collision: &mut bool| -> bool {
        let mut ref_item = ref_entry.parent;
        let mut test_item = test_entry.parent;
        if run.is_error_limit_exceeded(DrcCode::SilkClearance) && run.is_error_limit_exceeded(DrcCode::SilkMaskClearance) {
            return false;
        }
        if run.is_invisible_text(ref_item) || run.is_invisible_text(test_item) {
            return true;
        }
        let hole;
        let mut ref_shape = ref_entry.shape();
        let mut test_shape = test_entry.shape();
        let mut test_is_entry = true;
        if is_tented(board, test_item, pair.0) {
            if !has_hole(pcb, test_item) {
                return true;
            }
            hole = board.effective_hole_shape(test_item).expect("an item with a hole");
            test_shape = ShapeRef::Segment(&hole);
            test_is_entry = false;
        }
        if let (Some(outline), Some(outline_bbox)) = (&outline, &outline_bbox) {
            if !board.bounding_box(test_item).intersects(outline_bbox) {
                return true;
            }
            let outline_shape = ShapeRef::PolySet(outline);
            let collides_outline = if test_is_entry {
                *outline_collision_cache
                    .entry(test_entry as *const ItemWithShape)
                    .or_insert_with(|| test_shape.collide(&outline_shape, 0, None, None))
            } else {
                test_shape.collide(&outline_shape, 0, None, None)
            };
            if !collides_outline {
                return true;
            }
        }
        let mut code = DrcCode::SilkClearance;
        let constraint = run.engine.eval_rules(board, DrcConstraintType::SilkClearance, Some(ref_item), Some(test_item), pair.1);
        let mut min_clearance = -1;
        if !constraint.is_null() && constraint.severity(run.engine) != Severity::Ignore {
            min_clearance = constraint.value.min();
        }
        if pair.1 == F_MASK || pair.1 == B_MASK {
            if check_individual_mask_items {
                min_clearance = min_clearance.max(0);
            }
            code = DrcCode::SilkMaskClearance;
        }
        if min_clearance < 0 || run.is_error_limit_exceeded(code) {
            return true;
        }
        if ref_item.kicad_type(pcb) == PCB_SHAPE_T
            && test_item.kicad_type(pcb) == PCB_SHAPE_T
            && ref_item.parent_footprint() == test_item.parent_footprint()
        {
            return true;
        }
        if pair.0 == pair.1 && ref_item.uuid(pcb) > test_item.uuid(pcb) {
            std::mem::swap(&mut ref_item, &mut test_item);
            std::mem::swap(&mut ref_shape, &mut test_shape);
        }
        let mut actual = 0;
        let mut pos = V2::ZERO;
        if ref_shape.collide(&test_shape, min_clearance, Some(&mut actual), Some(&mut pos)) {
            let mut violation = run.item(code, &[ref_item, test_item], pos, pair.1);
            if min_clearance > 0 {
                let detail = run.format_msg(CLEARANCE_FORMAT, &constraint.name(run.engine), min_clearance as f64, actual as f64);
                violation.set_error_detail(&detail);
            }
            violation.rule = run.violating_rule(&constraint);
            violation.path = DrcRun::two_shape_path(pos, ref_shape, test_shape, actual);
            run.report_violation(violation);
            *collision = true;
        }
        true
    };
    target_tree.query_colliding_pairs(run, &silk_tree, &LAYER_PAIRS, &mut visitor, largest, |run, done, count| run.report_progress_every(done, count, 500));
    !run.cancelled
}
