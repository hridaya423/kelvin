// Port of KiCad 10.0.8 pcbnew/drc/drc_cache_generator.cpp, with BOARD::GetMaxClearanceValue and
// BOARD_DESIGN_SETTINGS::GetBiggestClearanceValue.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};

use crate::geom::box2::Box2I;
use crate::geom::shape::Shape;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::kiid::Kiid;
use crate::geom::vector2d::V2;
use crate::libeval::drc_rule::DrcConstraintType;

use super::super::expr::item::ItemId;
use super::super::expr::sharded::OnceMap;
use super::super::board::Board;
use super::super::expr::ExprBoard;
use super::super::item::{
    Drawing,
    PCB_ARC_T, PCB_BARCODE_T, PCB_DIMENSION_T, PCB_FIELD_T, PCB_PAD_T, PCB_SHAPE_T, PCB_TABLECELL_T, PCB_TABLE_T, PCB_TEXTBOX_T, PCB_TEXT_T,
    PCB_TRACE_T, PCB_VIA_T,
};
use super::super::layer::{Lset, PcbLayerId};
use super::super::footprint::Footprint;
use super::super::shared::Shared;
use super::super::track::BoardTrack;
use super::super::text::Text;
use super::super::text_polygons::text_effective_shape;
use super::super::text_vars::shown_text;
use super::engine::DrcEngine;
use super::eval::maximum_clearance;
use super::geometry::zone_bbox;
use super::item_props::{clearance_overrides, is_on_copper_layer, zone_of};
use super::provider::for_each_geometry_item;
use super::copper_clearance::ZoneSegments;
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

pub struct DrcCaches {
    pub max_clearance: i32,
    pub max_physical_clearance: i32,
    pub zones: Vec<ItemId>,
    pub copper_zones: Vec<ItemId>,
    copper_zone_boxes: Vec<(ItemId, Box2I)>,
    item_clearance: OnceLock<i32>,
    zone_bboxes: HashMap<ItemId, Box2I>,
    copper_items: OnceLock<Arc<DrcRtree>>,
    copper_zone_trees: OnceMap<ItemId, Option<Arc<DrcRtree>>>,
    copper_slivers: OnceLock<Vec<Vec<V2>>>,
    run_caches: Option<Arc<RunCaches>>,
}

type ZoneFills = Vec<(PcbLayerId, Arc<ShapePolySet>)>;

pub type Spots = Vec<(V2, V2)>;

pub enum CopperRef<'a> {
    Pad(&'a Shared<Footprint>, usize),
    Track(&'a BoardTrack),
    Fill(Option<Arc<ShapePolySet>>),
}

enum Copper {
    Pad(Shared<Footprint>, usize),
    Track(BoardTrack),
    Fill(Option<Arc<ShapePolySet>>),
}

impl Copper {
    fn of(item: &CopperRef) -> Copper {
        match item {
            CopperRef::Pad(footprint, pad) => Copper::Pad((*footprint).clone(), *pad),
            CopperRef::Track(track) => Copper::Track((*track).clone()),
            CopperRef::Fill(fill) => Copper::Fill(fill.clone()),
        }
    }

    fn is_current(&self, item: &CopperRef) -> bool {
        match (self, item) {
            (Copper::Pad(a, a_pad), CopperRef::Pad(b, b_pad)) => std::ptr::eq::<Footprint>(&**a, &***b) && a_pad == b_pad,
            _ => true,
        }
    }

    fn is(&self, item: &CopperRef) -> bool {
        match (self, item) {
            (Copper::Pad(a, a_pad), CopperRef::Pad(b, b_pad)) => self.is_current(item) || a.pads[*a_pad] == b.pads[*b_pad],
            (Copper::Track(a), CopperRef::Track(b)) => a == *b,
            (Copper::Fill(Some(a)), CopperRef::Fill(Some(b))) => Arc::ptr_eq(a, b),
            (Copper::Fill(None), CopperRef::Fill(None)) => true,
            _ => false,
        }
    }
}

struct NarrowSpots {
    items: Vec<Copper>,
    max_error: i32,
    widths: Vec<i32>,
    epsilon: i32,
    spots: Arc<Vec<Spots>>,
    used: AtomicU64,
}

struct TextShape {
    text: Text,
    shown: String,
    in_footprint: bool,
    max_error: i32,
    shape: Arc<Shape>,
    used: AtomicU64,
}

#[derive(Default)]
pub struct RunCaches {
    generation: AtomicU64,
    zone_trees: Mutex<HashMap<(ItemId, Kiid), (ZoneFills, Arc<DrcRtree>)>>,
    narrow_spots: Mutex<HashMap<(i32, PcbLayerId), Arc<NarrowSpots>>>,
    text_shapes: RwLock<HashMap<Kiid, Arc<TextShape>>>,
    zone_segments: Mutex<HashMap<(ItemId, Kiid, PcbLayerId), (Arc<ShapePolySet>, Arc<ZoneSegments>)>>,
}

impl RunCaches {
    fn zone_tree(&self, zone: (ItemId, Kiid), fills: ZoneFills, build: impl FnOnce() -> DrcRtree) -> Arc<DrcRtree> {
        if let Some((built_from, tree)) = self.zone_trees.lock().unwrap_or_else(PoisonError::into_inner).get(&zone)
            && built_from.len() == fills.len()
            && built_from.iter().zip(&fills).all(|((a, a_fill), (b, b_fill))| a == b && Arc::ptr_eq(a_fill, b_fill))
        {
            return tree.clone();
        }
        let tree = Arc::new(build());
        self.zone_trees.lock().unwrap_or_else(PoisonError::into_inner).insert(zone, (fills, tree.clone()));
        tree
    }

    fn zone_segments(&self, key: (ItemId, Kiid, PcbLayerId), fill: Arc<ShapePolySet>, build: impl FnOnce(&ShapePolySet) -> ZoneSegments) -> Arc<ZoneSegments> {
        if let Some((built_from, segments)) = self.zone_segments.lock().unwrap_or_else(PoisonError::into_inner).get(&key)
            && Arc::ptr_eq(built_from, &fill)
        {
            return segments.clone();
        }
        let segments = Arc::new(build(&fill));
        self.zone_segments.lock().unwrap_or_else(PoisonError::into_inner).insert(key, (fill, segments.clone()));
        segments
    }

    fn narrow_spots(&self, key: (i32, PcbLayerId), items: &[CopperRef], max_error: i32, widths: &[i32], epsilon: i32, find: impl FnOnce() -> Vec<Spots>) -> Arc<Vec<Spots>> {
        let cached = self.narrow_spots.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
        if let Some(cached) = cached
            && cached.max_error == max_error
            && cached.widths == widths
            && cached.epsilon == epsilon
            && cached.items.len() == items.len()
            && cached.items.iter().zip(items).all(|(a, b)| a.is(b))
        {
            if cached.items.iter().zip(items).all(|(a, b)| a.is_current(b)) {
                cached.used.store(self.generation.load(Ordering::Relaxed), Ordering::Relaxed);
            } else {
                self.store_narrow_spots(key, items, max_error, widths, epsilon, cached.spots.clone());
            }
            return cached.spots.clone();
        }
        let spots = Arc::new(find());
        self.store_narrow_spots(key, items, max_error, widths, epsilon, spots.clone());
        spots
    }

    fn store_narrow_spots(&self, key: (i32, PcbLayerId), items: &[CopperRef], max_error: i32, widths: &[i32], epsilon: i32, spots: Arc<Vec<Spots>>) {
        let used = AtomicU64::new(self.generation.load(Ordering::Relaxed));
        let entry = NarrowSpots { items: items.iter().map(Copper::of).collect(), max_error, widths: widths.to_vec(), epsilon, spots, used };
        self.narrow_spots.lock().unwrap_or_else(PoisonError::into_inner).insert(key, Arc::new(entry));
    }

    #[cfg(test)]
    pub fn entries(&self) -> usize {
        self.zone_trees.lock().unwrap_or_else(PoisonError::into_inner).len() + self.narrow_spots.lock().unwrap_or_else(PoisonError::into_inner).len() + self.text_shapes.read().unwrap_or_else(PoisonError::into_inner).len() + self.zone_segments.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    pub fn clear(&self) {
        self.zone_trees.lock().unwrap_or_else(PoisonError::into_inner).clear();
        self.narrow_spots.lock().unwrap_or_else(PoisonError::into_inner).clear();
        self.text_shapes.write().unwrap_or_else(PoisonError::into_inner).clear();
        self.zone_segments.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    pub fn evict(&self, board: &Board, keep_text_shapes: bool, keep_narrow_spots: bool) {
        let generation = self.generation.fetch_add(1, Ordering::Relaxed);
        let used = |stamp: &AtomicU64| stamp.load(Ordering::Relaxed) == generation;
        self.narrow_spots.lock().unwrap_or_else(PoisonError::into_inner).retain(|_, entry| keep_narrow_spots || used(&entry.used));
        self.text_shapes.write().unwrap_or_else(PoisonError::into_inner).retain(|_, entry| keep_text_shapes || used(&entry.used));
        let live = |zone: ItemId| match zone {
            ItemId::Zone(index) => board.zones.get(index as usize),
            ItemId::FpZone { footprint, zone } => board.footprints.get(footprint as usize).and_then(|footprint| footprint.zones.get(zone as usize)),
            _ => None,
        };
        self.zone_trees.lock().unwrap_or_else(PoisonError::into_inner).retain(|&(zone, uuid), _| live(zone).is_some_and(|data| data.uuid == uuid));
        self.zone_segments.lock().unwrap_or_else(PoisonError::into_inner).retain(|&(zone, uuid, _), _| live(zone).is_some_and(|data| data.uuid == uuid));
    }

    fn text_shape(&self, text: &Text, shown: String, in_footprint: bool, max_error: i32, draw: impl FnOnce() -> Shape) -> Arc<Shape> {
        let cached = self.text_shapes.read().unwrap_or_else(PoisonError::into_inner).get(&text.uuid).cloned();
        if let Some(cached) = cached
            && cached.in_footprint == in_footprint
            && cached.max_error == max_error
            && cached.shown == shown
            && cached.text == *text
        {
            cached.used.store(self.generation.load(Ordering::Relaxed), Ordering::Relaxed);
            return cached.shape.clone();
        }
        let shape = Arc::new(draw());
        let used = AtomicU64::new(self.generation.load(Ordering::Relaxed));
        let entry = TextShape { text: text.clone(), shown, in_footprint, max_error, shape: shape.clone(), used };
        self.text_shapes.write().unwrap_or_else(PoisonError::into_inner).insert(text.uuid, Arc::new(entry));
        shape
    }
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxClearances {
    pub clearance: i32,
    pub physical: i32,
}

pub fn max_clearances(engine: &DrcEngine, board: &ExprBoard) -> MaxClearances {
    let value = super::phase::phase("plan: max clearance");
    let clearance = max_clearance_value(engine, board);
    drop(value);
    let _physical = super::phase::phase("plan: max physical");
    MaxClearances { clearance, physical: max_physical_clearance_value(engine, board) }
}

fn max_physical_clearance_value(engine: &DrcEngine, board: &ExprBoard) -> i32 {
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
                let pcb = board.board;
                let has_barcode = pcb.drawings.iter().zip(0..).any(|(drawing, index)| matches!(drawing, Drawing::Barcode(_)) && ItemId::Drawing(index).layer_set(pcb).any());
                if has_barcode {
                    largest_physical = conditional;
                }
            }
        }
    }
    largest_physical
}

impl DrcCaches {
    pub fn generate(engine: &DrcEngine, board: &ExprBoard) -> DrcCaches {
        let pcb = board.board;
        let measuring = super::phase::phase("caches: max clearances");
        let whole = engine.board_max_clearances().unwrap_or_else(|| max_clearances(engine, board));
        drop(measuring);
        let _listing = super::phase::phase("caches: zone lists");
        let largest_clearance = whole.clearance.min(i32::MAX / 3);
        let largest_physical = whole.physical.min(i32::MAX / 3);
        let copper = Lset::all_cu_mask(pcb.copper_layer_count);
        let mut zones = Vec::new();
        let mut copper_zones = Vec::new();
        let mut copper_zone_boxes = Vec::new();
        let mut zone_bboxes = HashMap::new();
        let board_zones = (0..pcb.zones.len() as u32).map(ItemId::Zone);
        let footprint_zones = pcb
            .footprints
            .iter()
            .enumerate()
            .flat_map(|(f, fp)| (0..fp.zones.len() as u32).map(move |zone| ItemId::FpZone { footprint: f as u32, zone }));
        for item in board_zones.chain(footprint_zones) {
            if matches!(item, ItemId::Zone(index) if board.zone_hidden(index as usize)) {
                continue;
            }
            let zone = zone_of(pcb, item).expect("a zone item names a zone");
            if zone.is_rule_area {
                continue;
            }
            zones.push(item);
            zone_bboxes.insert(item, zone_bbox(zone));
            if zone.layers.and(copper).any() {
                copper_zones.push(item);
                copper_zone_boxes.push((item, zone_bbox(zone)));
            }
        }
        DrcCaches {
            max_clearance: largest_clearance,
            max_physical_clearance: largest_physical,
            zones,
            copper_zones,
            copper_zone_boxes,
            item_clearance: OnceLock::new(),
            zone_bboxes,
            copper_items: OnceLock::new(),
            copper_zone_trees: OnceMap::default(),
            copper_slivers: OnceLock::new(),
            run_caches: engine.run_caches(),
        }
    }

    pub fn item_clearance(&self, engine: &DrcEngine, board: &ExprBoard) -> i32 {
        *self.item_clearance.get_or_init(|| {
            let pcb = board.board;
            let design = board.design;
            let mut worst = design.min_clearance.max(design.hole_clearance);
            worst = worst.max(engine.worst_clearance_between_items(DrcConstraintType::Clearance));
            worst = worst.max(engine.worst_clearance_between_items(DrcConstraintType::HoleClearance));
            for (f, fp) in pcb.footprints.iter().enumerate() {
                for pad in 0..fp.pads.len() as u32 {
                    if let Some((value, _)) = clearance_overrides(pcb, ItemId::Pad { footprint: f as u32, pad }) {
                        worst = worst.max(value);
                    }
                }
            }
            worst
        })
    }

    pub fn copper_zones_within(&self, item_bbox: Box2I) -> impl Iterator<Item = ItemId> + '_ {
        let mut reach = item_bbox;
        reach.inflate_by(self.max_clearance);
        self.copper_zone_boxes.iter().filter(move |(_, bbox)| reach.intersects(bbox)).map(|&(zone, _)| zone)
    }

    pub fn zone_bbox(&self, zone: ItemId) -> Box2I {
        self.zone_bboxes[&zone]
    }

    pub fn copper_slivers(&self, board: &ExprBoard) -> &Vec<Vec<V2>> {
        if let Some(found) = self.copper_slivers.get() {
            return found;
        }
        let found = super::sliver_checker::find_slivers(board);
        self.copper_slivers.get_or_init(|| found)
    }

    pub fn copper_item_tree(&self, board: &ExprBoard) -> Arc<DrcRtree> {
        self.copper_items
            .get_or_init(|| {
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
                Arc::new(tree)
            })
            .clone()
    }

    pub fn zone_segments(&self, board: &ExprBoard, zone: ItemId, layer: PcbLayerId, build: impl FnOnce(&ShapePolySet) -> ZoneSegments) -> Arc<ZoneSegments> {
        let fill = board.zone_fill(zone, layer);
        match &self.run_caches {
            Some(shared) => {
                let uuid = zone_of(board.board, zone).expect("a zone").uuid;
                shared.zone_segments((zone, uuid, layer), fill, build)
            }
            None => Arc::new(build(&fill)),
        }
    }

    pub fn narrow_spots(&self, key: (i32, PcbLayerId), items: &[CopperRef], max_error: i32, widths: &[i32], epsilon: i32, find: impl FnOnce() -> Vec<Spots>) -> Arc<Vec<Spots>> {
        match &self.run_caches {
            Some(shared) => shared.narrow_spots(key, items, max_error, widths, epsilon, find),
            None => Arc::new(find()),
        }
    }

    pub fn text_shape(&self, board: &ExprBoard, item: ItemId, text: &Text) -> Arc<Shape> {
        let pcb = board.board;
        let footprint = item.parent_footprint().map(|index| &*pcb.footprints[index]);
        let max_error = board.design.max_error;
        let draw = || text_effective_shape(pcb, footprint, text, max_error);
        match &self.run_caches {
            Some(shared) => shared.text_shape(text, shown_text(pcb, footprint, text, 0), footprint.is_some(), max_error, draw),
            None => Arc::new(draw()),
        }
    }

    pub fn copper_zone_tree(&self, board: &ExprBoard, zone: ItemId) -> Option<Arc<DrcRtree>> {
        self.copper_zone_trees.get_or_init(zone, || {
            let pcb = board.board;
            let data = zone_of(pcb, zone)?;
            if data.is_rule_area || !is_on_copper_layer(pcb, zone) {
                return None;
            }
            let build = || {
                let mut tree = DrcRtree::new();
                for layer in data.layers.seq() {
                    if layer.is_copper() {
                        tree.insert(board, zone, layer, 0, false);
                    }
                }
                tree
            };
            Some(match &self.run_caches {
                Some(shared) => {
                    let filled = data.layers.seq().into_iter().filter(|layer| layer.is_copper() && data.fills.contains_key(layer));
                    let fills = filled.map(|layer| (layer, board.zone_fill(zone, layer))).collect();
                    shared.zone_tree((zone, data.uuid), fills, build)
                }
                None => Arc::new(build()),
            })
        })
    }
}
