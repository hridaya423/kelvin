// Port of KiCad 10.0.8 pcbnew/drc/drc_cache_generator.cpp, with BOARD::GetMaxClearanceValue and
// BOARD_DESIGN_SETTINGS::GetBiggestClearanceValue.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use crate::geom::box2::Box2I;
use crate::libeval::drc_rule::DrcConstraintType;

use super::super::expr::item::ItemId;
use super::super::expr::ExprBoard;
use super::super::item::{
    PCB_ARC_T, PCB_BARCODE_T, PCB_DIMENSION_T, PCB_FIELD_T, PCB_PAD_T, PCB_SHAPE_T, PCB_TABLECELL_T, PCB_TABLE_T, PCB_TEXTBOX_T, PCB_TEXT_T,
    PCB_TRACE_T, PCB_VIA_T,
};
use super::super::layer::Lset;
use super::engine::DrcEngine;
use super::eval::maximum_clearance;
use super::geometry::zone_bbox;
use super::item_props::{clearance_overrides, is_on_copper_layer, zone_of};
use super::provider::for_each_geometry_item;
use super::rtree::DrcRtree;

const _: fn() = || {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<crate::libeval::value::Value>();
    send_sync::<crate::libeval::vm::FuncCall<super::super::expr::PcbExpr>>();
    send_sync::<super::super::expr::LayerChoices>();
    send_sync::<crate::pcb::netclass::NetClass>();
    send_sync::<crate::pcb::component_class::ComponentClass>();
    send_sync::<crate::geom::shape_poly_set::ShapePolySet>();
    send_sync::<DrcRtree>();
};

/// What `DRC_CACHE_GENERATOR::Run` leaves on the board: `m_DRCMaxClearance`, `m_DRCMaxPhysicalClearance`,
/// `m_DRCZones`, `m_DRCCopperZones`, `m_CopperItemRTreeCache` and `m_CopperZoneRTreeCache`. The R-trees are built on
/// first use; KiCad builds them here, and both give the same trees.
pub struct DrcCaches {
    pub max_clearance: i32,
    pub max_physical_clearance: i32,
    pub zones: Vec<ItemId>,
    pub copper_zones: Vec<ItemId>,
    zone_bboxes: HashMap<ItemId, Box2I>,
    copper_items: RefCell<Option<Arc<DrcRtree>>>,
    copper_zone_trees: RefCell<HashMap<ItemId, Arc<DrcRtree>>>,
}

/// The item types of the copper item R-tree.
const COPPER_ITEM_TYPES: [i32; 12] = [
    PCB_TRACE_T,
    PCB_ARC_T,
    PCB_VIA_T,
    PCB_PAD_T,
    PCB_SHAPE_T,
    PCB_FIELD_T,
    PCB_TEXT_T,
    PCB_TEXTBOX_T,
    PCB_TABLE_T,
    PCB_TABLECELL_T,
    PCB_DIMENSION_T,
    PCB_BARCODE_T,
];

/// `BOARD_DESIGN_SETTINGS::GetBiggestClearanceValue`.
pub fn biggest_clearance_value(engine: &DrcEngine, board: &ExprBoard) -> i32 {
    let design = board.design;
    let mut biggest = design.min_clearance.max(design.hole_clearance);
    biggest = biggest.max(design.hole_to_hole_min);
    biggest = biggest.max(design.copper_edge_clearance);
    for ty in [
        DrcConstraintType::Clearance,
        DrcConstraintType::PhysicalClearance,
        DrcConstraintType::PhysicalHoleClearance,
        DrcConstraintType::HoleClearance,
        DrcConstraintType::EdgeClearance,
        DrcConstraintType::HoleToHole,
    ] {
        if let Some(constraint) = engine.query_worst_constraint(ty, false) {
            biggest = biggest.max(constraint.value.min());
        }
    }
    biggest.min(maximum_clearance())
}

/// `BOARD::GetMaxClearanceValue`.
pub fn max_clearance_value(engine: &DrcEngine, board: &ExprBoard) -> i32 {
    let pcb = board.board;
    let mut worst = biggest_clearance_value(engine, board);
    let zone_clearance = |zone: &super::super::zone::Zone| if zone.is_rule_area { 0 } else { zone.clearance };
    for zone in &pcb.zones {
        worst = worst.max(zone_clearance(zone));
    }
    for (f, fp) in pcb.footprints.iter().enumerate() {
        for pad in 0..fp.pads.len() as u32 {
            if let Some((value, _)) = clearance_overrides(pcb, ItemId::Pad { footprint: f as u32, pad }) {
                worst = worst.max(value);
            }
        }
        for zone in &fp.zones {
            worst = worst.max(zone_clearance(zone));
        }
    }
    worst
}

impl DrcCaches {
    /// `DRC_CACHE_GENERATOR::Run` without the connectivity rebuild, which the job does before the board is borrowed.
    pub fn generate(engine: &DrcEngine, board: &ExprBoard) -> DrcCaches {
        let pcb = board.board;
        let mut largest_clearance = max_clearance_value(engine, board);
        let mut largest_physical = 0;
        if let Some(worst) = engine.query_worst_constraint(DrcConstraintType::PhysicalClearance, true) {
            largest_physical = worst.value.min();
        }
        if let Some(worst) = engine.query_worst_constraint(DrcConstraintType::PhysicalHoleClearance, true) {
            largest_physical = largest_physical.max(worst.value.min());
        }
        if largest_physical <= 0 {
            let mut conditional = 0;
            if let Some(worst) = engine.query_worst_constraint(DrcConstraintType::PhysicalClearance, false) {
                conditional = worst.value.min();
            }
            if let Some(worst) = engine.query_worst_constraint(DrcConstraintType::PhysicalHoleClearance, false) {
                conditional = conditional.max(worst.value.min());
            }
            if conditional > 0 {
                if engine.has_user_defined_physical_constraint() {
                    largest_physical = conditional;
                } else {
                    let mut has_barcode = false;
                    for_each_geometry_item(board, &[PCB_BARCODE_T], Lset(u128::MAX), &mut |_| {
                        has_barcode = true;
                        false
                    });
                    if has_barcode {
                        largest_physical = conditional;
                    }
                }
            }
        }
        largest_clearance = largest_clearance.min(i32::MAX / 3);
        largest_physical = largest_physical.min(i32::MAX / 3);
        let copper = Lset::all_cu_mask(pcb.copper_layer_count);
        let mut zones = Vec::new();
        let mut copper_zones = Vec::new();
        let mut zone_bboxes = HashMap::new();
        let board_zones = (0..pcb.zones.len() as u32).map(ItemId::Zone);
        let footprint_zones = pcb
            .footprints
            .iter()
            .enumerate()
            .flat_map(|(f, fp)| (0..fp.zones.len() as u32).map(move |zone| ItemId::FpZone { footprint: f as u32, zone }));
        for item in board_zones.chain(footprint_zones) {
            let zone = zone_of(pcb, item).expect("a zone item names a zone");
            if zone.is_rule_area {
                continue;
            }
            zones.push(item);
            zone_bboxes.insert(item, zone_bbox(zone));
            if zone.layers.and(copper).any() {
                copper_zones.push(item);
            }
        }
        DrcCaches {
            max_clearance: largest_clearance,
            max_physical_clearance: largest_physical,
            zones,
            copper_zones,
            zone_bboxes,
            copper_items: RefCell::new(None),
            copper_zone_trees: RefCell::new(HashMap::new()),
        }
    }

    /// `ZONE::GetBoundingBox` through `BOARD::m_ZoneBBoxCache`, for a zone of `zones`.
    pub fn zone_bbox(&self, zone: ItemId) -> Box2I {
        self.zone_bboxes[&zone]
    }

    /// `m_CopperItemRTreeCache`: the copper items on each board copper layer, a pad with a hole on every copper
    /// layer, inflated by the largest clearance.
    pub fn copper_item_tree(&self, board: &ExprBoard) -> Arc<DrcRtree> {
        if let Some(tree) = self.copper_items.borrow().as_ref() {
            return tree.clone();
        }
        let pcb = board.board;
        let copper = Lset::all_cu_mask(pcb.copper_layer_count);
        let mut tree = DrcRtree::new();
        for_each_geometry_item(board, &COPPER_ITEM_TYPES, copper, &mut |item| {
            let mut layers = item.layer_set(pcb).and(copper);
            if let crate::properties::ItemRef::Pad(pad) = item.view(pcb) {
                if pad.padstack.drill.size.x > 0 && pad.padstack.drill.size.y > 0 {
                    layers = copper;
                }
            }
            for layer in layers.seq() {
                tree.insert(board, item, layer, self.max_clearance, false);
            }
            true
        });
        let tree = Arc::new(tree);
        *self.copper_items.borrow_mut() = Some(tree.clone());
        tree
    }

    /// `m_CopperZoneRTreeCache[ zone ]`: the fill of a copper zone that is not a rule area, by copper layer; `None`
    /// for another zone.
    pub fn copper_zone_tree(&self, board: &ExprBoard, zone: ItemId) -> Option<Arc<DrcRtree>> {
        if let Some(tree) = self.copper_zone_trees.borrow().get(&zone) {
            return Some(tree.clone());
        }
        let pcb = board.board;
        let data = zone_of(pcb, zone)?;
        if data.is_rule_area || !is_on_copper_layer(pcb, zone) {
            return None;
        }
        let mut tree = DrcRtree::new();
        for layer in data.layers.seq() {
            if layer.is_copper() {
                tree.insert(board, zone, layer, 0, false);
            }
        }
        let tree = Arc::new(tree);
        self.copper_zone_trees.borrow_mut().insert(zone, tree.clone());
        Some(tree)
    }
}
