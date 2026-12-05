// Port of KiCad 10.0.8 pcbnew/drc/drc_test_provider_silk_clearance.cpp.

use std::collections::HashSet;
use std::sync::OnceLock;

use rayon::prelude::*;

use crate::geom::box2::Box2I;
use crate::geom::shape::ShapeRef;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::vector2d::V2;
use crate::libeval::drc_rule::{DrcConstraintType, Severity};
use crate::properties::ItemRef;

use super::super::board_outline::update_board_outline;
use super::super::expr::item::ItemId;
use super::super::expr::sharded::OnceMap;
use super::super::expr::ExprBoard;
use super::super::item::{PCB_SHAPE_T, PCB_ZONE_T};
use super::super::layer::{
    Lset, PcbLayerId, B_ADHES, B_CRTYD, B_CU, B_FAB, B_MASK, B_PASTE, B_SILKS, EDGE_CUTS, F_ADHES, F_CRTYD, F_CU, F_FAB, F_MASK, F_PASTE,
    F_SILKS, MARGIN,
};
use super::code::DrcCode;
use super::edge_clearance::ALL_BASIC_ITEMS;
use super::engine::Constraint;
use super::item_props::{has_hole, zone_of};
use super::provider::DrcRun;
use super::rtree::{entry_shape, DrcRtree, LayerPair, ParentShape};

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

struct Hit {
    ref_item: ItemId,
    test_item: ItemId,
    constraint: Constraint,
    actual: i32,
    pos: V2,
    path: Option<(V2, V2)>,
}

enum PairTest {
    Skip,
    Test { code: DrcCode, min_clearance: i32, hit: Option<Box<Hit>> },
}

struct PairContext<'c, 'a> {
    run: &'c DrcRun<'a>,
    target_tree: &'c DrcRtree,
    silk_tree: &'c DrcRtree,
    outline: Option<&'c ShapePolySet>,
    outline_bbox: Option<Box2I>,
    meets_outline_bbox: OnceMap<ItemId, bool>,
    entry_meets_outline_bbox: Vec<OnceLock<bool>>,
    outline_collisions: Vec<OnceLock<bool>>,
    check_individual_mask_items: bool,
}

impl PairContext<'_, '_> {
    fn test(&self, &(pair, ref_index, test_index): &(LayerPair, u32, u32)) -> PairTest {
        let run = self.run;
        let board = run.board;
        let pcb = board.board;
        let ref_entry = self.silk_tree.entry(ref_index);
        let test_entry = self.target_tree.entry(test_index);
        let mut ref_item = ref_entry.parent;
        let mut test_item = test_entry.parent;
        if run.is_invisible_text(ref_item) || run.is_invisible_text(test_item) {
            return PairTest::Skip;
        }
        let hole;
        let mut ref_shape = ref_entry.shape();
        let mut test_shape = test_entry.shape();
        let mut test_is_entry = true;
        if is_tented(board, test_item, pair.0) {
            if !has_hole(pcb, test_item) {
                return PairTest::Skip;
            }
            hole = board.effective_hole_shape(test_item).expect("an item with a hole");
            test_shape = ShapeRef::Segment(&hole);
            test_is_entry = false;
        }
        if let (Some(outline), Some(outline_bbox)) = (self.outline, &self.outline_bbox) {
            let meets = *self.entry_meets_outline_bbox[test_index as usize].get_or_init(|| self.meets_outline_bbox.get_or_init(test_item, || board.bounding_box(test_item).intersects(outline_bbox)));
            if !meets {
                return PairTest::Skip;
            }
            let outline_shape = ShapeRef::PolySet(outline);
            let collides_outline = if test_is_entry {
                *self.outline_collisions[test_index as usize].get_or_init(|| test_shape.collide(&outline_shape, 0, None, None))
            } else {
                test_shape.collide(&outline_shape, 0, None, None)
            };
            if !collides_outline {
                return PairTest::Skip;
            }
        }
        let mut code = DrcCode::SilkClearance;
        let constraint = run.engine.eval_rules(board, DrcConstraintType::SilkClearance, Some(ref_item), Some(test_item), pair.1);
        let mut min_clearance = -1;
        if !constraint.is_null() && constraint.severity(run.engine) != Severity::Ignore {
            min_clearance = constraint.value.min();
        }
        if pair.1 == F_MASK || pair.1 == B_MASK {
            if self.check_individual_mask_items {
                min_clearance = min_clearance.max(0);
            }
            code = DrcCode::SilkMaskClearance;
        }
        if min_clearance < 0 {
            return PairTest::Skip;
        }
        if ref_item.kicad_type(pcb) == PCB_SHAPE_T
            && test_item.kicad_type(pcb) == PCB_SHAPE_T
            && ref_item.parent_footprint() == test_item.parent_footprint()
        {
            return PairTest::Test { code, min_clearance, hit: None };
        }
        if pair.0 == pair.1 && ref_item.uuid(pcb) > test_item.uuid(pcb) {
            std::mem::swap(&mut ref_item, &mut test_item);
            std::mem::swap(&mut ref_shape, &mut test_shape);
        }
        let mut actual = 0;
        let mut pos = V2::ZERO;
        if !ref_shape.collide(&test_shape, min_clearance, Some(&mut actual), Some(&mut pos)) {
            return PairTest::Test { code, min_clearance, hit: None };
        }
        let path = DrcRun::two_shape_path(pos, ref_shape, test_shape, actual);
        PairTest::Test { code, min_clearance, hit: Some(Box::new(Hit { ref_item, test_item, constraint, actual, pos, path })) }
    }
}

fn entry_shapes(run: &DrcRun, items: &[ItemId], layers: impl Fn(ItemId) -> Vec<PcbLayerId> + Sync) -> Vec<Vec<(PcbLayerId, Option<ParentShape>)>> {
    let board = run.board;
    items
        .par_iter()
        .map(|&item| {
            if is_rule_area(board, item) {
                return Vec::new();
            }
            layers(item).into_iter().map(|layer| (layer, cached_entry_shape(run, item, layer))).collect()
        })
        .collect()
}

fn cached_entry_shape(run: &DrcRun, item: ItemId, layer: PcbLayerId) -> Option<ParentShape> {
    let text = match item.view(run.board.board) {
        ItemRef::PcbText(text) => text,
        ItemRef::PcbField(field) if field.text.base.visible => &field.text,
        _ => return entry_shape(run.board, item, layer),
    };
    Some(ParentShape::Shape(run.caches.text_shape(run.board, item, text)))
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
    let silk_shapes = entry_shapes(run, &silk_items, |item| [F_SILKS, B_SILKS].into_iter().filter(|&layer| item.is_on_layer(pcb, layer)).collect());
    let target_shapes = entry_shapes(run, &target_items, |item| item.layer_set(pcb).and(target_layers()).seq());
    let mut silk_entries = Vec::new();
    for (index, (&item, shapes)) in silk_items.iter().zip(silk_shapes).enumerate() {
        if !run.report_progress_every(index, items, 500) {
            return false;
        }
        silk_entries.extend(shapes.into_iter().filter_map(|(layer, shape)| Some((item, layer, shape?))));
    }
    let mut target_entries = Vec::new();
    for (index, (&item, shapes)) in target_items.iter().zip(target_shapes).enumerate() {
        if !run.report_progress_every(silk_items.len() + index, items, 500) {
            return false;
        }
        target_entries.extend(shapes.into_iter().filter_map(|(layer, shape)| Some((item, layer, shape?))));
    }
    rayon::join(|| silk_tree.insert_shapes(board, silk_entries, 0, true), || target_tree.insert_shapes(board, target_entries, 0, true));
    let outline = update_board_outline(pcb);
    let outline = (!outline.is_empty()).then_some(outline);
    let pairs = target_tree.colliding_pair_candidates(&silk_tree, &LAYER_PAIRS, largest);
    let tests: Vec<PairTest> = {
        let context = PairContext {
            run: &*run,
            target_tree: &target_tree,
            silk_tree: &silk_tree,
            outline: outline.as_ref(),
            outline_bbox: outline.as_ref().map(|outline| outline.bbox(0)),
            meets_outline_bbox: OnceMap::default(),
            entry_meets_outline_bbox: (0..target_tree.size()).map(|_| OnceLock::new()).collect(),
            outline_collisions: (0..target_tree.size()).map(|_| OnceLock::new()).collect(),
            check_individual_mask_items,
        };
        pairs.par_iter().map(|pair| context.test(pair)).collect()
    };
    let mut colliding: HashSet<(ItemId, ItemId)> = HashSet::new();
    let count = pairs.len();
    for (done, (&(pair, ref_index, test_index), test)) in pairs.iter().zip(tests).enumerate() {
        if !run.report_progress_every(done, count, 500) {
            break;
        }
        let ref_parent = silk_tree.entry(ref_index).parent;
        let test_parent = target_tree.entry(test_index).parent;
        let key = if ref_parent <= test_parent { (ref_parent, test_parent) } else { (test_parent, ref_parent) };
        if colliding.contains(&key) {
            continue;
        }
        if run.is_error_limit_exceeded(DrcCode::SilkClearance) && run.is_error_limit_exceeded(DrcCode::SilkMaskClearance) {
            break;
        }
        let PairTest::Test { code, min_clearance, hit } = test else { continue };
        if run.is_error_limit_exceeded(code) {
            continue;
        }
        let Some(hit) = hit else { continue };
        let mut violation = run.item(code, &[hit.ref_item, hit.test_item], hit.pos, pair.1);
        if min_clearance > 0 {
            let detail = run.format_msg(CLEARANCE_FORMAT, &hit.constraint.name(run.engine), min_clearance as f64, hit.actual as f64);
            violation.set_error_detail(&detail);
        }
        violation.rule = run.violating_rule(&hit.constraint);
        violation.path = hit.path;
        run.report_violation(violation);
        colliding.insert(key);
    }
    !run.cancelled
}
