// Port of KiCad 10.0.8 pcbnew/drc/drc_rtree.h.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::geom::box2::Box2I;
use crate::geom::rtree::RTree;
use crate::geom::shape::{Shape, ShapeRef, ShapeType};
use crate::geom::shape_line_chain_base::LineChainBase;
use crate::geom::shape_poly_set::TriRef;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::shape_segment::ShapeSegment;
use crate::geom::vector2d::V2;
use crate::properties::ItemRef;

use super::super::expr::item::ItemId;
use super::super::expr::ExprBoard;
use super::super::item::{PCB_FIELD_T, PCB_PAD_T};
use super::super::layer::{PcbLayerId, PCB_LAYER_ID_COUNT, UNDEFINED_LAYER};
use super::item_props::zone_of;

/// The effective shape that `ITEM_WITH_SHAPE::parentShape` keeps alive.
#[derive(Clone)]
pub enum ParentShape {
    Shape(Arc<Shape>),
    Poly(Arc<ShapePolySet>),
}

impl ParentShape {
    pub fn as_ref(&self) -> ShapeRef<'_> {
        match self {
            ParentShape::Shape(shape) => Shape::as_ref(shape),
            ParentShape::Poly(poly) => ShapeRef::PolySet(poly),
        }
    }
}

/// Which part of the parent shape an entry indexes.
#[derive(Clone)]
enum Subshape {
    Whole,
    Compound(usize),
    Triangle { poly: i32, triangle: usize },
    Hole(ShapeSegment),
}

/// `DRC_RTREE::ITEM_WITH_SHAPE`.
#[derive(Clone)]
pub struct ItemWithShape {
    pub parent: ItemId,
    parent_shape: ParentShape,
    subshape: Subshape,
}

impl ItemWithShape {
    /// `ITEM_WITH_SHAPE::shape`.
    pub fn shape(&self) -> ShapeRef<'_> {
        match &self.subshape {
            Subshape::Whole => self.parent_shape.as_ref(),
            Subshape::Compound(index) => match self.parent_shape.as_ref() {
                ShapeRef::Compound(compound) => compound.shapes()[*index].as_ref(),
                _ => unreachable!("a compound subshape has a compound parent"),
            },
            Subshape::Triangle { poly, triangle } => match self.parent_shape.as_ref() {
                ShapeRef::PolySet(set) => {
                    let tpoly = set.triangulated_polygon(*poly);
                    ShapeRef::Tri(TriRef { tri: tpoly.triangles()[*triangle], parent: tpoly })
                }
                _ => unreachable!("a triangle has a polygon parent"),
            },
            Subshape::Hole(hole) => ShapeRef::Segment(hole),
        }
    }

    /// `ITEM_WITH_SHAPE::parentShape`.
    pub fn parent_shape(&self) -> ShapeRef<'_> {
        self.parent_shape.as_ref()
    }
}

/// `DRC_RTREE::LAYER_PAIR`.
pub type LayerPair = (PcbLayerId, PcbLayerId);

/// `DRC_RTREE`: one R-tree per layer over the subshapes of board items.
pub struct DrcRtree {
    trees: Vec<RTree<u32, i32>>,
    items: Vec<ItemWithShape>,
}

impl Default for DrcRtree {
    fn default() -> DrcRtree {
        DrcRtree::new()
    }
}

/// The search rectangle of a box: `GetX`, `GetY`, `GetRight`, `GetBottom`.
fn rect(bbox: &Box2I) -> ([i32; 2], [i32; 2]) {
    ([bbox.x(), bbox.y()], [bbox.right(), bbox.bottom()])
}

/// The effective shape that `Insert` indexes. A zone shares the cached fill or rule-area outline.
pub fn effective_parent_shape(board: &ExprBoard, item: ItemId, layer: PcbLayerId) -> ParentShape {
    if let Some(zone) = zone_of(board.board, item) {
        if zone.is_rule_area {
            return ParentShape::Poly(board.zone_outline(item));
        }
        if zone.fills.contains_key(&layer) {
            return ParentShape::Poly(board.zone_fill(item, layer));
        }
        return ParentShape::Shape(Arc::new(Shape::Null));
    }
    ParentShape::Shape(Arc::new(board.effective_shape(item, layer)))
}

/// `BOARD_ITEM::HasHole` of a pad: a drill in both directions.
fn pad_has_hole(board: &ExprBoard, item: ItemId) -> bool {
    match item.view(board.board) {
        ItemRef::Pad(pad) => pad.padstack.drill.size.x > 0 && pad.padstack.drill.size.y > 0,
        _ => false,
    }
}

impl DrcRtree {
    pub fn new() -> DrcRtree {
        DrcRtree { trees: (0..PCB_LAYER_ID_COUNT).map(|_| RTree::new()).collect(), items: Vec::new() }
    }

    fn tree(&self, layer: PcbLayerId) -> Option<&RTree<u32, i32>> {
        usize::try_from(layer.0).ok().and_then(|index| self.trees.get(index))
    }

    fn push(&mut self, layer: PcbLayerId, bbox: &Box2I, entry: ItemWithShape) {
        let (min, max) = rect(bbox);
        self.items.push(entry);
        let index = (self.items.len() - 1) as u32;
        self.trees[layer.0 as usize].insert(min, max, index);
    }

    /// `Insert( aItem, aLayer, aWorstClearance, aAtomicTables )`.
    pub fn insert(&mut self, board: &ExprBoard, item: ItemId, layer: PcbLayerId, worst_clearance: i32, atomic_tables: bool) {
        self.insert_on(board, item, layer, layer, worst_clearance, atomic_tables);
    }

    /// `Insert( aItem, aRefLayer, aTargetLayer, aWorstClearance, aAtomicTables )`.
    pub fn insert_on(
        &mut self,
        board: &ExprBoard,
        item: ItemId,
        ref_layer: PcbLayerId,
        target_layer: PcbLayerId,
        worst_clearance: i32,
        atomic_tables: bool,
    ) {
        assert!(target_layer != UNDEFINED_LAYER, "an R-tree entry has a layer");
        let kicad_type = item.kicad_type(board.board);
        if kicad_type == PCB_FIELD_T {
            if let ItemRef::PcbField(field) = item.view(board.board) {
                if !field.text.base.visible {
                    return;
                }
            }
        }
        let parent = match item {
            ItemId::TableCell { table, .. } if atomic_tables => ItemId::Drawing(table),
            ItemId::FpTableCell { footprint, table, .. } if atomic_tables => ItemId::FpDrawing { footprint, drawing: table },
            _ => item,
        };
        let shape = effective_parent_shape(board, item, ref_layer);
        let subshapes: Vec<Subshape> = match shape.as_ref() {
            whole if !whole.has_indexable_subshapes() => vec![Subshape::Whole],
            ShapeRef::Compound(compound) => (0..compound.shapes().len()).map(Subshape::Compound).collect(),
            ShapeRef::PolySet(set) => (0..set.triangulated_poly_count() as i32)
                .flat_map(|poly| (0..set.triangulated_polygon(poly).get_triangle_count()).map(move |triangle| Subshape::Triangle { poly, triangle }))
                .collect(),
            _ => vec![Subshape::Whole],
        };
        for subshape in subshapes {
            let entry = ItemWithShape { parent, parent_shape: shape.clone(), subshape };
            if entry.shape().shape_type() == ShapeType::Null {
                continue;
            }
            let mut bbox = entry.shape().bbox(0);
            bbox.inflate_by(worst_clearance);
            self.push(target_layer, &bbox, entry);
        }
        if kicad_type == PCB_PAD_T && pad_has_hole(board, item) {
            if let Some(hole) = board.effective_hole_shape(item) {
                let mut bbox = hole.bbox(0);
                bbox.inflate_by(worst_clearance);
                self.push(target_layer, &bbox, ItemWithShape { parent, parent_shape: shape.clone(), subshape: Subshape::Hole(hole) });
            }
        }
    }

    /// `clear`.
    pub fn clear(&mut self) {
        *self = DrcRtree::new();
    }

    fn search<'s>(&'s self, layer: PcbLayerId, min: [i32; 2], max: [i32; 2], mut visit: impl FnMut(&'s ItemWithShape) -> bool) {
        if let Some(tree) = self.tree(layer) {
            tree.search(min, max, |index| visit(&self.items[index as usize]));
        }
    }

    /// `CheckColliding( aRefShape, aTargetLayer, aClearance, aFilter )`.
    pub fn check_colliding(&self, ref_shape: ShapeRef, layer: PcbLayerId, clearance: i32, filter: Option<&dyn Fn(ItemId) -> bool>) -> bool {
        let mut bbox = ref_shape.bbox(0);
        bbox.inflate_by(clearance);
        let (min, max) = rect(&bbox);
        let mut count = 0;
        self.search(layer, min, max, |entry| {
            if filter.is_none_or(|filter| filter(entry.parent)) {
                let mut actual = 0;
                if ref_shape.collide(&entry.shape(), clearance, Some(&mut actual), None) {
                    count += 1;
                    return false;
                }
            }
            true
        });
        count > 0
    }

    /// `CheckColliding( aRefShape, aTargetLayer, aMaxClearance, aClearanceResolver )`: `resolver` gives `None` to
    /// skip an item, else the clearance it is owed.
    pub fn check_colliding_resolved(
        &self,
        ref_shape: ShapeRef,
        layer: PcbLayerId,
        max_clearance: i32,
        mut resolver: impl FnMut(ItemId) -> Option<i32>,
    ) -> bool {
        let mut bbox = ref_shape.bbox(0);
        bbox.inflate_by(max_clearance);
        let (min, max) = rect(&bbox);
        let mut collision = false;
        let mut resolved: HashMap<ItemId, Option<i32>> = HashMap::new();
        self.search(layer, min, max, |entry| {
            let clearance = *resolved.entry(entry.parent).or_insert_with(|| resolver(entry.parent));
            let Some(clearance) = clearance else { return true };
            if ref_shape.collide(&entry.shape(), clearance, None, None) {
                collision = true;
                return false;
            }
            true
        });
        collision
    }

    /// `QueryColliding( aRefItem, aRefLayer, aTargetLayer, aFilter, aVisitor, aClearance )`: the number of items
    /// that collide; `visitor` returns false to stop.
    #[allow(clippy::too_many_arguments)]
    pub fn query_colliding(
        &self,
        board: &ExprBoard,
        ref_item: ItemId,
        ref_layer: PcbLayerId,
        target_layer: PcbLayerId,
        mut filter: Option<&mut dyn FnMut(ItemId) -> bool>,
        mut visitor: Option<&mut dyn FnMut(ItemId) -> bool>,
        clearance: i32,
    ) -> i32 {
        let mut colliding: HashSet<ItemId> = HashSet::new();
        let mut filtered_out: HashMap<ItemId, bool> = HashMap::new();
        let mut bbox = board.bounding_box(ref_item);
        bbox.inflate_by(clearance);
        let (min, max) = rect(&bbox);
        let ref_shape = effective_parent_shape(board, ref_item, ref_layer);
        let mut count = 0;
        self.search(target_layer, min, max, |entry| {
            if entry.parent == ref_item || colliding.contains(&entry.parent) {
                return true;
            }
            let filtered = *filtered_out
                .entry(entry.parent)
                .or_insert_with(|| filter.as_mut().is_some_and(|filter| !filter(entry.parent)));
            if filtered {
                return true;
            }
            if ref_shape.as_ref().collide(&entry.shape(), clearance, None, None) {
                colliding.insert(entry.parent);
                count += 1;
                if let Some(visitor) = visitor.as_mut() {
                    return visitor(entry.parent);
                }
            }
            true
        });
        count
    }

    /// `QueryColliding( aBox, aRefShape, aLayer, aClearance, aActual, aPos )`: the smallest distance and its position
    /// over the entries whose boxes meet `bbox`.
    pub fn query_colliding_actual(&self, bbox: &Box2I, ref_shape: ShapeRef, layer: PcbLayerId, clearance: i32) -> Option<(i32, V2)> {
        let mut bbox = *bbox;
        bbox.inflate_by(clearance);
        let (min, max) = rect(&bbox);
        let mut collision = false;
        let mut actual = i32::MAX;
        let mut pos = V2::default();
        self.search(layer, min, max, |entry| {
            let mut current_actual = 0;
            let mut current_pos = V2::default();
            if ref_shape.collide(&entry.shape(), clearance, Some(&mut current_actual), Some(&mut current_pos)) {
                collision = true;
                if current_actual < actual {
                    actual = current_actual;
                    pos = current_pos;
                }
                if actual <= 0 {
                    return false;
                }
            }
            true
        });
        collision.then_some((actual.max(0), pos))
    }

    /// `QueryColliding( aBox, aRefShape, aLayer )`: a single outline without holes is tested segment by segment
    /// against the triangles.
    pub fn query_colliding_box(&self, bbox: &Box2I, ref_shape: ShapeRef, layer: PcbLayerId) -> bool {
        let (min, max) = rect(bbox);
        let mut collision = false;
        let poly = match ref_shape {
            ShapeRef::PolySet(poly) if poly.outline_count() == 1 && poly.hole_count(0) == 0 => Some(poly),
            _ => None,
        };
        match poly {
            Some(poly) => {
                let outline = poly.coutline(0);
                self.search(layer, min, max, |entry| {
                    let ShapeRef::Tri(tri) = entry.shape() else { return true };
                    for index in 0..tri.get_segment_count() as i32 {
                        if outline.collide_seg(&tri.get_segment(index), 0, None, None) {
                            collision = true;
                            return false;
                        }
                    }
                    if tri.point_inside(outline.cpoint(0), 0, false) {
                        collision = true;
                        return false;
                    }
                    true
                });
            }
            None => self.search(layer, min, max, |entry| {
                if ref_shape.collide(&entry.shape(), 0, None, None) {
                    collision = true;
                    return false;
                }
                true
            }),
        }
        collision
    }

    /// `GetObjectsAt`.
    pub fn objects_at(&self, point: V2, layer: PcbLayerId, clearance: i32) -> HashSet<ItemId> {
        let mut found = HashSet::new();
        self.search(layer, [point.x - clearance, point.y - clearance], [point.x + clearance, point.y + clearance], |entry| {
            found.insert(entry.parent);
            true
        });
        found
    }

    /// `QueryCollidingPairs`: every pair of an entry of `ref_tree` and an entry of this tree of another item whose
    /// boxes meet, by layer pair; `visitor` sets its last argument on a collision and returns false to stop. A pair of
    /// items that collided is not visited again.
    pub fn query_colliding_pairs(
        &self,
        ref_tree: &DrcRtree,
        layer_pairs: &[LayerPair],
        mut visitor: impl FnMut(&LayerPair, &ItemWithShape, &ItemWithShape, &mut bool) -> bool,
        max_clearance: i32,
    ) {
        let mut pairs: Vec<(LayerPair, u32, u32)> = Vec::new();
        for &pair in layer_pairs {
            let (ref_layer, target_layer) = pair;
            for ref_index in ref_tree.on_layer_indices(ref_layer) {
                let ref_entry = &ref_tree.items[ref_index as usize];
                let mut bbox = ref_entry.shape().bbox(0);
                bbox.inflate_by(max_clearance);
                let (min, max) = rect(&bbox);
                if let Some(tree) = self.tree(target_layer) {
                    tree.search(min, max, |test_index| {
                        if self.items[test_index as usize].parent != ref_entry.parent {
                            pairs.push((pair, ref_index, test_index));
                        }
                        true
                    });
                }
            }
        }
        let mut colliding: HashSet<(ItemId, ItemId)> = HashSet::new();
        for (pair, ref_index, test_index) in pairs {
            let ref_entry = &ref_tree.items[ref_index as usize];
            let test_entry = &self.items[test_index as usize];
            let key = if ref_entry.parent <= test_entry.parent {
                (ref_entry.parent, test_entry.parent)
            } else {
                (test_entry.parent, ref_entry.parent)
            };
            if colliding.contains(&key) {
                continue;
            }
            let mut collision = false;
            if !visitor(&pair, ref_entry, test_entry, &mut collision) {
                break;
            }
            if collision {
                colliding.insert(key);
            }
        }
    }

    /// `size`.
    pub fn size(&self) -> usize {
        self.items.len()
    }

    /// `empty`.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn on_layer_indices(&self, layer: PcbLayerId) -> Vec<u32> {
        self.tree(layer).map(RTree::items).unwrap_or_default()
    }

    /// `OnLayer`: the entries of `layer` in iterator order.
    pub fn on_layer(&self, layer: PcbLayerId) -> impl Iterator<Item = &ItemWithShape> {
        self.on_layer_indices(layer).into_iter().map(|index| &self.items[index as usize])
    }

    /// `Overlapping( aLayer, aRect )`: the entries of `layer` whose boxes meet `bbox`, in iterator order.
    pub fn overlapping(&self, layer: PcbLayerId, bbox: &Box2I) -> Vec<&ItemWithShape> {
        let (min, max) = rect(bbox);
        let mut found = Vec::new();
        self.search(layer, min, max, |entry| {
            found.push(entry);
            true
        });
        found
    }

    /// `Overlapping( aLayer, aPoint, aAccuracy )`.
    pub fn overlapping_point(&self, layer: PcbLayerId, point: V2, accuracy: i32) -> Vec<&ItemWithShape> {
        let mut bbox = Box2I::from_size(point, V2::ZERO);
        bbox.inflate_by(accuracy);
        self.overlapping(layer, &bbox)
    }
}
