// Port of KiCad 10.0.8 pcbnew/connectivity/connectivity_items.cpp, connectivity_items.h and connectivity_rtree.h.

use std::collections::BTreeSet;

use crate::geom::box2::Box2I;
use crate::geom::rtree::RTree;
use crate::geom::shape::{Shape as GeomShape, ShapeRef};
use crate::geom::shape_compound::ShapeCompound;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::{TriRef, TriangulatedPolygon};
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;

use crate::pcb::board::Board;
use crate::pcb::board_connected_item::{Item, ItemRef};
use crate::pcb::item::{PCB_ARC_T, PCB_PAD_T, PCB_SHAPE_T, PCB_TRACE_T, PCB_VIA_T, PCB_ZONE_T};
use crate::pcb::layer::*;
use crate::pcb::pad::PadAttrib;
use crate::pcb::pad_geom::{PadEffectiveShape, PadShapes};

pub type ItemId = usize;
pub type AnchorId = usize;

/// `CN_ANCHOR`. `cluster` is the serial of the ratsnest cluster that last took the anchor; serials stand in for cluster pointers.
#[derive(Debug, Clone)]
pub struct CnAnchor {
    pub pos: V2,
    pub item: Option<ItemId>,
    pub tag: i32,
    pub noline: bool,
    pub cluster: Option<u64>,
}

impl CnAnchor {
    pub const TAG_UNCONNECTED: i32 = -1;

    fn new(pos: V2, item: ItemId) -> CnAnchor {
        CnAnchor { pos, item: Some(item), tag: -1, noline: false, cluster: None }
    }
}

/// The cached geometry of a pad or a copper shape.
#[derive(Debug, Clone)]
pub enum ItemGeometry {
    None,
    Pad(Box<PadShapes>),
    Shape(ShapeCompound),
}

/// `CN_ZONE_LAYER`: one outline of a zone fill on one layer, with its triangles in an R-tree.
pub struct ZoneLayer {
    pub layer: PcbLayerId,
    pub subpoly_index: i32,
    pub outline: ShapeLineChain,
    teardrop: bool,
    triangulated: Vec<TriangulatedPolygon>,
    rtree: RTree<usize, i32>,
}

impl ZoneLayer {
    /// `CN_ZONE_LAYER( aParent, aLayer, aSubpolyIndex )` followed by `BuildRTree`.
    pub fn new(fill: &ShapePolySet, layer: PcbLayerId, subpoly_index: i32, teardrop: bool) -> ZoneLayer {
        let outline = if subpoly_index < fill.outline_count() { fill.coutline(subpoly_index).clone() } else { ShapeLineChain::new() };
        let mut zl = ZoneLayer { layer, subpoly_index, outline, teardrop, triangulated: Vec::new(), rtree: RTree::new() };
        if teardrop {
            return zl;
        }
        for ii in 0..fill.triangulated_poly_count() {
            let tri_poly = fill.triangulated_polygon(ii as i32);
            if tri_poly.get_source_outline_index() == subpoly_index {
                zl.triangulated.push(tri_poly.clone());
            }
        }
        for (pi, tri_poly) in zl.triangulated.iter().enumerate() {
            for (ti, tri) in tri_poly.tri_refs().enumerate() {
                let bbox = tri.bbox(0);
                zl.rtree.insert([bbox.x(), bbox.y()], [bbox.right(), bbox.bottom()], (pi << 32) | ti);
            }
        }
        zl
    }

    fn tri(&self, id: usize) -> TriRef<'_> {
        let poly = &self.triangulated[id >> 32];
        TriRef { tri: poly.triangles()[id & 0xffff_ffff], parent: poly }
    }

    pub fn has_valid_outline(&self) -> bool {
        self.outline.point_count() > 0
    }

    /// `CN_ZONE_LAYER::ContainsPoint`.
    pub fn contains_point(&self, p: V2) -> bool {
        if self.outline.point_count() == 0 {
            return false;
        }
        if self.teardrop {
            return self.outline.collide_point(p, 0, None, None);
        }
        let mut collision = false;
        self.rtree.search([p.x, p.y], [p.x, p.y], |id| {
            if ShapeRef::Tri(self.tri(id)).collide_point(p, 0, None, None) {
                collision = true;
                return false;
            }
            true
        });
        collision
    }

    /// `CN_ZONE_LAYER::Collide`.
    pub fn collide(&self, shape: ShapeRef<'_>) -> bool {
        if self.outline.point_count() == 0 {
            return false;
        }
        if self.teardrop {
            return shape.collide(&ShapeRef::LineChain(&self.outline), 0, None, None);
        }
        let bbox = shape.bbox(0);
        let mut collision = false;
        self.rtree.search([bbox.x(), bbox.y()], [bbox.right(), bbox.bottom()], |id| {
            if shape.collide(&ShapeRef::Tri(self.tri(id)), 0, None, None) {
                collision = true;
                return false;
            }
            true
        });
        collision
    }
}

/// `CN_ITEM` (and `CN_ZONE_LAYER` when `zone` is set).
pub struct CnItem {
    pub parent: ItemRef,
    pub zone: Option<Box<ZoneLayer>>,
    pub geometry: ItemGeometry,
    pub kicad_type: i32,
    can_change_net: bool,
    net: i32,
    valid: bool,
    dirty: bool,
    start_layer: i32,
    end_layer: i32,
    bbox: Box2I,
    connected: Vec<ItemId>,
    anchors: Vec<AnchorId>,
}

/// `CN_ITEM::SetLayers`: B_Cu maps to `i32::MAX` so that it sorts below every inner layer.
fn z_layer(layer: PcbLayerId) -> i32 {
    if layer == B_CU { i32::MAX } else { layer.0 }
}

impl CnItem {
    fn new(board: &Board, parent: ItemRef, kicad_type: i32, can_change_net: bool) -> CnItem {
        CnItem {
            parent,
            zone: None,
            geometry: ItemGeometry::None,
            kicad_type,
            can_change_net,
            net: board.item_net(parent),
            valid: true,
            dirty: true,
            start_layer: 0,
            end_layer: i32::MAX,
            bbox: Box2I::default(),
            connected: Vec::with_capacity(8),
            anchors: Vec::new(),
        }
    }

    fn set_layers(&mut self, start: PcbLayerId, end: PcbLayerId) {
        self.start_layer = z_layer(start);
        self.end_layer = z_layer(end);
    }

    pub fn valid(&self) -> bool {
        self.valid
    }

    pub fn set_valid(&mut self, valid: bool) {
        self.valid = valid;
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn set_dirty(&mut self, dirty: bool) {
        self.dirty = dirty;
    }

    pub fn start_layer(&self) -> i32 {
        self.start_layer
    }

    pub fn end_layer(&self) -> i32 {
        self.end_layer
    }

    /// `CN_ITEM::Layer`, in connectivity numbering (B_Cu is `i32::MAX`).
    pub fn layer(&self) -> i32 {
        self.start_layer
    }

    /// `CN_ITEM::GetBoardLayer`.
    pub fn board_layer(&self) -> PcbLayerId {
        if self.start_layer == i32::MAX { B_CU } else { PcbLayerId(self.start_layer) }
    }

    pub fn bbox(&self) -> Box2I {
        self.bbox
    }

    pub fn connected_items(&self) -> &[ItemId] {
        &self.connected
    }

    pub fn clear_connections(&mut self) {
        self.connected.clear();
    }

    pub fn can_change_net(&self) -> bool {
        self.can_change_net
    }

    /// `CN_ITEM::Connect`: a sorted set of item ids.
    pub fn connect(&mut self, other: ItemId) {
        if let Err(at) = self.connected.binary_search(&other) {
            self.connected.insert(at, other);
        }
    }

    pub fn anchors(&self) -> &[AnchorId] {
        &self.anchors
    }

    /// `CN_ITEM::Net`, which reads the parent's net. The item keeps a copy: the parent's net changes only through
    /// `ConnectivityAlgo`, which calls `set_net`, or through a remove and an add.
    pub fn net(&self) -> i32 {
        if !self.valid { -1 } else { self.net }
    }

    pub fn set_net(&mut self, net: i32) {
        self.net = net;
    }

    /// `CN_ITEM::AnchorCount`.
    pub fn anchor_count(&self) -> usize {
        if !self.valid {
            return 0;
        }
        if let Some(zone) = &self.zone {
            return if zone.has_valid_outline() && zone.outline.point_count() > 0 { 1 } else { 0 };
        }
        match self.kicad_type {
            PCB_TRACE_T | PCB_ARC_T => 2,
            PCB_SHAPE_T => self.anchors.len(),
            _ => 1,
        }
    }

    /// `CN_ITEM::GetAnchor`.
    pub fn get_anchor(&self, n: usize, board: &Board, anchors: &[CnAnchor]) -> V2 {
        if !self.valid {
            return V2::default();
        }
        if let Some(zone) = &self.zone {
            return if zone.has_valid_outline() { zone.outline.cpoint(0) } else { V2::default() };
        }
        match board.item(self.parent) {
            Item::Pad(pad) => pad.pos,
            Item::Track(track) => {
                if n == 0 {
                    track.start
                } else {
                    track.end
                }
            }
            Item::Via(via) => via.pos,
            Item::Shape(_) => self.anchors.get(n).map(|&a| anchors[a].pos).unwrap_or_default(),
            Item::Zone(_) => V2::default(),
        }
    }

    /// `CN_ZONE_LAYER::HasSingleConnection`.
    pub fn has_single_connection(&self, items: &[CnItem]) -> bool {
        let mut count = 0;
        for &c in &self.connected {
            if items[c].valid {
                count += 1;
            }
            if count > 1 {
                break;
            }
        }
        count == 1
    }

    /// `CN_ITEM::RemoveInvalidRefs`.
    pub fn remove_invalid_refs(&mut self, valid: &[bool]) {
        self.connected.retain(|&c| valid[c]);
    }
}

/// The effective shape of an item on a layer, borrowed from the item's cached geometry where it has one.
pub enum EffectiveShape<'a> {
    Owned(GeomShape),
    Borrowed(&'a ShapeCompound),
    Null,
}

impl EffectiveShape<'_> {
    pub fn as_ref(&self) -> Option<ShapeRef<'_>> {
        match self {
            EffectiveShape::Owned(shape) => Some(shape.as_ref()),
            EffectiveShape::Borrowed(compound) => Some(ShapeRef::Compound(compound)),
            EffectiveShape::Null => None,
        }
    }

    /// `SHAPE::Collide( const SHAPE* )`. `SHAPE_NULL` collides with nothing.
    pub fn collide(&self, other: &EffectiveShape<'_>) -> bool {
        match (self.as_ref(), other.as_ref()) {
            (Some(a), Some(b)) => a.collide(&b, 0, None, None),
            _ => false,
        }
    }
}

impl CnItem {
    /// `GetEffectiveShape( aLayer, aFlash )` of the parent item, with flashing already resolved.
    pub fn effective_shape<'a>(&'a self, board: &Board, layer: PcbLayerId, flash: bool) -> EffectiveShape<'a> {
        match board.item(self.parent) {
            Item::Pad(pad) => {
                let ItemGeometry::Pad(shapes) = &self.geometry else { unreachable!("a pad item caches its shapes") };
                match pad.effective_shape(shapes, layer, flash, board) {
                    PadEffectiveShape::Null => EffectiveShape::Null,
                    PadEffectiveShape::Hole(hole) => EffectiveShape::Owned(GeomShape::Segment(hole)),
                    PadEffectiveShape::Circle(circle) => EffectiveShape::Owned(GeomShape::Circle(circle)),
                    PadEffectiveShape::Layer(l) => EffectiveShape::Borrowed(&shapes.layers[&l]),
                }
            }
            Item::Track(track) => EffectiveShape::Owned(track.effective_shape(layer, board)),
            Item::Via(via) => EffectiveShape::Owned(GeomShape::Circle(via.effective_shape(layer, flash, board))),
            Item::Shape(_) => {
                let ItemGeometry::Shape(compound) = &self.geometry else { unreachable!("a shape item caches its shapes") };
                EffectiveShape::Borrowed(compound)
            }
            Item::Zone(_) => EffectiveShape::Null,
        }
    }
}

/// `CN_LIST`: the items in insertion order, their anchors, and the R-tree.
#[derive(Default)]
pub struct CnList {
    pub items: Vec<CnItem>,
    pub order: Vec<ItemId>,
    pub anchors: Vec<CnAnchor>,
    dirty: bool,
    has_invalid: bool,
    index: RTree<usize, i32>,
}

impl CnList {
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn set_dirty(&mut self, dirty: bool) {
        self.dirty = dirty;
    }

    pub fn set_has_invalid(&mut self, invalid: bool) {
        self.has_invalid = invalid;
    }

    pub fn size(&self) -> usize {
        self.order.len()
    }

    fn add_anchor(&mut self, item: ItemId, pos: V2) -> AnchorId {
        self.anchors.push(CnAnchor::new(pos, item));
        let id = self.anchors.len() - 1;
        self.items[item].anchors.push(id);
        id
    }

    fn push_item(&mut self, item: CnItem) -> ItemId {
        self.items.push(item);
        let id = self.items.len() - 1;
        self.order.push(id);
        id
    }

    fn add_item_to_tree(&mut self, id: ItemId) {
        let bbox = self.items[id].bbox;
        self.index.insert([bbox.x(), bbox.y()], [bbox.right(), bbox.bottom()], id);
        self.items[id].dirty = true;
        self.dirty = true;
    }

    /// `CN_LIST::FindNearby`: the items whose box and layer span meet those of `id`.
    pub fn find_nearby(&self, id: ItemId, mut visit: impl FnMut(ItemId)) {
        let item = &self.items[id];
        let (bbox, start, end) = (item.bbox, item.start_layer, item.end_layer);
        self.index.search([bbox.x(), bbox.y()], [bbox.right(), bbox.bottom()], |candidate| {
            let c = &self.items[candidate];
            if c.end_layer >= start && c.start_layer <= end {
                visit(candidate);
            }
            true
        });
    }

    /// `CN_LIST::Add( PAD* )`.
    pub fn add_pad(&mut self, board: &Board, parent: ItemRef) -> Option<ItemId> {
        let Item::Pad(pad) = board.item(parent) else { unreachable!() };
        if !pad.is_on_copper_layer() {
            return None;
        }
        let mut item = CnItem::new(board, parent, PCB_PAD_T, false);
        let shapes = pad.build_effective_shapes(board.design.max_error);
        item.bbox = shapes.bbox;
        item.geometry = ItemGeometry::Pad(Box::new(shapes));
        item.set_layers(F_CU, B_CU);
        if matches!(pad.attribute, PadAttrib::Smd | PadAttrib::Npth | PadAttrib::Conn) {
            if let Some(&first) = pad.padstack.layer_set.cu_stack().first() {
                item.set_layers(first, first);
            }
        }
        let unique: BTreeSet<V2> = pad.padstack.unique_layers().into_iter().map(|l| pad.shape_pos(l)).collect();
        let id = self.push_item(item);
        for anchor in unique {
            self.add_anchor(id, anchor);
        }
        self.add_item_to_tree(id);
        Some(id)
    }

    /// `CN_LIST::Add( PCB_TRACK* )` and `CN_LIST::Add( PCB_ARC* )`.
    pub fn add_track(&mut self, board: &Board, parent: ItemRef) -> ItemId {
        let Item::Track(track) = board.item(parent) else { unreachable!() };
        let mut item = CnItem::new(board, parent, if track.is_arc() { PCB_ARC_T } else { PCB_TRACE_T }, true);
        item.bbox = track.bounding_box(board);
        item.set_layers(track.layer, track.layer);
        let id = self.push_item(item);
        self.add_anchor(id, track.start);
        self.add_anchor(id, track.end);
        self.add_item_to_tree(id);
        id
    }

    /// `CN_LIST::Add( PCB_VIA* )`.
    pub fn add_via(&mut self, board: &Board, parent: ItemRef) -> ItemId {
        let Item::Via(via) = board.item(parent) else { unreachable!() };
        let mut item = CnItem::new(board, parent, PCB_VIA_T, !via.is_free);
        item.bbox = via.bounding_box();
        item.set_layers(via.top_layer(), via.bottom_layer());
        let id = self.push_item(item);
        self.add_anchor(id, via.pos);
        self.add_item_to_tree(id);
        id
    }

    /// `CN_LIST::Add( CN_ZONE_LAYER* )`, with the anchors that `CN_LIST::Add( ZONE*, aLayer )` gives each outline.
    pub fn add_zone_layer(&mut self, board: &Board, parent: ItemRef, zone_layer: ZoneLayer) -> ItemId {
        let Item::Zone(zone) = board.item(parent) else { unreachable!() };
        let mut item = CnItem::new(board, parent, PCB_ZONE_T, false);
        item.bbox = zone_bbox(zone);
        item.set_layers(zone_layer.layer, zone_layer.layer);
        item.zone = Some(Box::new(zone_layer));
        let id = self.push_item(item);
        self.add_item_to_tree(id);
        id
    }

    pub fn add_zone_layer_anchors(&mut self, id: ItemId) {
        let points: Vec<V2> = self.items[id].zone.as_ref().map(|z| z.outline.cpoints().to_vec()).unwrap_or_default();
        for p in points {
            self.add_anchor(id, p);
        }
    }

    /// `CN_LIST::Add( PCB_SHAPE* )`.
    pub fn add_shape(&mut self, board: &Board, parent: ItemRef) -> ItemId {
        let Item::Shape(shape) = board.item(parent) else { unreachable!() };
        let max_error = board.design.max_error;
        let mut item = CnItem::new(board, parent, PCB_SHAPE_T, true);
        item.bbox = shape.base.bounding_box(max_error);
        item.geometry = ItemGeometry::Shape(shape.effective_shape(max_error));
        item.set_layers(shape.layer, shape.layer);
        let id = self.push_item(item);
        for p in shape.connection_points(max_error) {
            self.add_anchor(id, p);
        }
        self.add_item_to_tree(id);
        id
    }

    /// `CN_LIST::RemoveInvalidItems`. The R-tree keeps removed ids; `find_nearby` callers skip invalid items.
    pub fn remove_invalid_items(&mut self) {
        if !self.has_invalid {
            return;
        }
        let items = &self.items;
        self.order.retain(|&id| items[id].valid);
        self.has_invalid = false;
    }

    pub fn clear_dirty_flags(&mut self) {
        for &id in &self.order {
            self.items[id].dirty = false;
        }
        self.dirty = false;
    }

    pub fn valid_flags(&self) -> Vec<bool> {
        self.items.iter().map(|i| i.valid).collect()
    }
}

/// `ZONE::GetBoundingBox`: the box of the zone outline.
pub fn zone_bbox(zone: &crate::pcb::zone::Zone) -> Box2I {
    let mut bbox = Box2I::default();
    for p in zone.outline.iter().flat_map(|c| c.points.iter()) {
        bbox.merge_point(*p);
    }
    bbox
}

/// `CN_CLUSTER`. `serial` is the creation order, which stands in for the cluster's address.
#[derive(Debug, Clone)]
pub struct CnCluster {
    pub serial: u64,
    conflicting: bool,
    origin_net: i32,
    origin_pad: Option<ItemId>,
    items: Vec<ItemId>,
    net_ranks: Vec<(i32, i32)>,
}

impl CnCluster {
    pub fn new(serial: u64) -> CnCluster {
        CnCluster {
            serial,
            conflicting: false,
            origin_net: -1,
            origin_pad: None,
            items: Vec::new(),
            net_ranks: Vec::new(),
        }
    }

    pub fn has_valid_net(&self) -> bool {
        self.origin_net > 0
    }

    pub fn origin_net(&self) -> i32 {
        self.origin_net
    }

    pub fn size(&self) -> usize {
        self.items.len()
    }

    pub fn is_orphaned(&self) -> bool {
        self.origin_pad.is_none()
    }

    pub fn is_conflicting(&self) -> bool {
        self.conflicting
    }

    pub fn items(&self) -> &[ItemId] {
        &self.items
    }

    /// `CN_CLUSTER::Contains( const BOARD_CONNECTED_ITEM* )`.
    pub fn contains_parent(&self, items: &[CnItem], parent: ItemRef) -> bool {
        self.items.iter().any(|&i| items[i].valid && items[i].parent == parent)
    }

    fn rank(&mut self, net: i32) -> &mut i32 {
        let at = match self.net_ranks.iter().position(|(n, _)| *n == net) {
            Some(at) => at,
            None => {
                self.net_ranks.push((net, 0));
                self.net_ranks.len() - 1
            }
        };
        &mut self.net_ranks[at].1
    }

    /// `CN_CLUSTER::Add`; `net_code` is the item's net.
    pub fn add(&mut self, id: ItemId, net_code: i32, items: &[CnItem], board: &Board) {
        self.items.push(id);
        let item = &items[id];
        if net_code <= 0 {
            return;
        }
        if self.origin_net <= 0 {
            self.origin_net = net_code;
            *self.rank(net_code) = 0;
        }
        if item.kicad_type != PCB_PAD_T {
            return;
        }
        if let Item::Pad(pad) = board.item(item.parent) {
            if pad.is_free_pad(board.net_name(net_code)) {
                return;
            }
            let rank = {
                let r = self.rank(net_code);
                *r += 1;
                *r
            };
            let origin_rank = *self.rank(self.origin_net);
            if self.origin_pad.is_none() || rank > origin_rank {
                self.origin_pad = Some(id);
                self.origin_net = net_code;
            }
            if self.origin_pad.is_some() && net_code != self.origin_net {
                self.conflicting = true;
            }
        }
    }
}
