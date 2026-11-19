// Port of KiCad 10.0.8 pcbnew/connectivity/connectivity_data.cpp and connectivity_data.h, with BOARD::BuildConnectivity from pcbnew/board.cpp and FlashLayer from pcbnew/pad.cpp and pcbnew/pcb_track.cpp.

pub mod algo;
pub mod delaunator;
pub mod from_to_cache;
pub mod items;
pub mod ratsnest;
pub mod topo_match;

use std::collections::BTreeSet;

use crate::geom::seg::Seg;
use crate::geom::shape::{ErrorLoc, ShapeRef};
use crate::geom::shape_circle::ShapeCircle;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::util::ki_round;
use crate::geom::V2;

use crate::pcb::board::Board;
use crate::pcb::board_connected_item::{Item, ItemRef};
use crate::pcb::item::{PCB_ARC_T, PCB_PAD_T, PCB_TRACE_T, PCB_VIA_T};
use crate::pcb::layer::*;
use crate::pcb::pad::{PadAttrib, ZoneLayerOverride};
use crate::pcb::padstack::{DrillShape, PadShape, UnconnectedLayerMode};

use algo::{ClusterSearchMode, ConnectivityAlgo, IsolatedIslands};
use items::{CnCluster, ItemId};
use ratsnest::RnNet;

/// A ratsnest edge (`CN_EDGE`) whose two anchors are clean: the parents of the anchors, and the anchors' positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnconnectedEdge {
    pub net: i32,
    pub source: ItemRef,
    pub target: ItemRef,
    pub source_pos: V2,
    pub target_pos: V2,
    pub visible: bool,
}

/// `RN_DYNAMIC_LINE`: a ratsnest line drawn while items move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RnDynamicLine {
    pub net_code: i32,
    pub a: V2,
    pub b: V2,
}

/// `CONNECTIVITY_DATA`.
#[derive(Default)]
pub struct ConnectivityData {
    pub algo: ConnectivityAlgo,
    nets: Vec<RnNet>,
    dynamic_ratsnest: Vec<RnDynamicLine>,
}

impl std::fmt::Debug for ConnectivityData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectivityData").field("items", &self.algo.list.size()).field("nets", &self.nets.len()).finish()
    }
}

/// `BOARD::BuildConnectivity`, which kicad-cli runs after it loads a board. Net propagation changes the nets of tracks and vias in `board`.
pub fn build_connectivity(board: &mut Board) -> ConnectivityData {
    ConnectivityData::build(board)
}

const NON_ZONE_TYPES: [i32; 4] = [PCB_TRACE_T, PCB_ARC_T, PCB_VIA_T, PCB_PAD_T];

pub(crate) fn is_front_board_tech(layer: PcbLayerId) -> bool {
    [F_SILKS, F_MASK, F_ADHES, F_PASTE].contains(&layer)
}

pub(crate) fn is_back_board_tech(layer: PcbLayerId) -> bool {
    [B_SILKS, B_MASK, B_ADHES, B_PASTE].contains(&layer)
}

impl ConnectivityData {
    /// `CONNECTIVITY_DATA::Build( BOARD* )`.
    pub fn build(board: &mut Board) -> ConnectivityData {
        let mut data = ConnectivityData::default();
        data.algo.build(board);
        data.internal_recalculate_ratsnest(board);
        data
    }

    /// `CONNECTIVITY_DATA::Build( aGlobalConnectivity, aLocalItems )` with `CN_CONNECTIVITY_ALGO::LocalBuild`, for the items
    /// that move. A footprint is passed as its pads.
    pub fn local_build(board: &mut Board, local_items: &[ItemRef]) -> ConnectivityData {
        let mut data = ConnectivityData::default();
        for &item in local_items.iter().filter(|i| !matches!(i, ItemRef::Zone(_))) {
            data.algo.add(board, item);
        }
        data.internal_recalculate_ratsnest(board);
        data
    }

    /// `CONNECTIVITY_DATA::Move`.
    pub fn move_by(&mut self, delta: V2) {
        for anchor in &mut self.algo.list.anchors {
            anchor.pos = anchor.pos + delta;
        }
    }

    /// `CONNECTIVITY_DATA::BlockRatsnestItems`. A footprint is passed as its pads.
    pub fn block_ratsnest_items(&mut self, items: &[ItemRef]) {
        let list = &self.algo.list;
        let anchors: Vec<usize> =
            items.iter().flat_map(|&i| self.algo.item_entry(i)).flat_map(|&c| list.items[c].anchors().iter().copied()).collect();
        for anchor in anchors {
            self.algo.list.anchors[anchor].noline = true;
        }
    }

    /// `CONNECTIVITY_DATA::ComputeLocalRatsnest`: the nearest pair between each net of the board and of the moving items in
    /// `dynamic`, in net order, then the ratsnest among the moving items, shifted by `internal_offset`.
    pub fn compute_local_ratsnest(&mut self, board: &Board, items: &[ItemRef], dynamic: &ConnectivityData, internal_offset: V2) {
        self.dynamic_ratsnest.clear();
        for nc in 1..self.nets.len().min(dynamic.nets.len()) {
            let (dynamic_net, static_net) = (&dynamic.nets[nc], &self.nets[nc]);
            if dynamic_net.node_count() != 0 && dynamic_net.node_count() != static_net.node_count() {
                if let Some((a, b)) = static_net.nearest_bicolored_pair(&self.algo.list, dynamic_net, &dynamic.algo.list) {
                    self.dynamic_ratsnest.push(RnDynamicLine { net_code: nc as i32, a, b });
                }
            }
        }
        for edge in self.ratsnest_for_items(board, items) {
            let (a, b) = (board.item_position(edge.source) + internal_offset, board.item_position(edge.target) + internal_offset);
            self.dynamic_ratsnest.push(RnDynamicLine { net_code: 0, a, b });
        }
    }

    /// `CONNECTIVITY_DATA::ClearLocalRatsnest`.
    pub fn clear_local_ratsnest(&mut self) {
        for anchor in &mut self.algo.list.anchors {
            anchor.noline = false;
        }
        self.hide_local_ratsnest();
    }

    /// `CONNECTIVITY_DATA::HideLocalRatsnest`.
    pub fn hide_local_ratsnest(&mut self) {
        self.dynamic_ratsnest.clear();
    }

    /// `CONNECTIVITY_DATA::GetLocalRatsnest`.
    pub fn local_ratsnest(&self) -> &[RnDynamicLine] {
        &self.dynamic_ratsnest
    }

    /// `CONNECTIVITY_DATA::MarkItemNetAsDirty`. A footprint is passed as its pads.
    pub fn mark_item_net_as_dirty(&mut self, board: &Board, item: ItemRef) {
        self.algo.mark_net_as_dirty(board.item_net(item));
    }

    /// `CONNECTIVITY_DATA::Add`.
    pub fn add(&mut self, board: &Board, item: ItemRef) -> bool {
        self.algo.add(board, item);
        true
    }

    /// `CONNECTIVITY_DATA::Remove`. The item must still be at its index in `board`.
    pub fn remove(&mut self, board: &Board, item: ItemRef) -> bool {
        self.algo.remove(board, item);
        true
    }

    /// `CONNECTIVITY_DATA::Update`.
    pub fn update(&mut self, board: &Board, item: ItemRef) -> bool {
        self.algo.remove(board, item);
        self.algo.add(board, item);
        true
    }

    /// `CONNECTIVITY_DATA::RemoveInvalidRefs`, for the ratsnest edges; `searchConnections` drops the item references.
    fn remove_invalid_net_refs(&mut self) {
        if self.algo.list.is_dirty() {
            for net in &mut self.nets {
                net.remove_invalid_refs(&self.algo.list);
            }
        }
    }

    /// `CONNECTIVITY_DATA::PropagateNets`.
    pub fn propagate_nets(&mut self, board: &mut Board) {
        self.remove_invalid_net_refs();
        self.algo.propagate_nets(board);
    }

    /// `CONNECTIVITY_DATA::RecalculateRatsnest`.
    pub fn recalculate_ratsnest(&mut self, board: &mut Board) {
        self.internal_recalculate_ratsnest(board);
    }

    /// `CONNECTIVITY_DATA::internalRecalculateRatsnest`.
    fn internal_recalculate_ratsnest(&mut self, board: &mut Board) {
        self.propagate_nets(board);
        let last_net = self.algo.net_count();
        if last_net >= self.nets.len() {
            self.nets.resize_with(last_net + 1, RnNet::default);
        } else {
            for net in &mut self.nets[last_net..] {
                net.clear();
            }
        }
        self.algo.get_clusters(board);
        let clusters = std::mem::take(&mut self.algo.ratsnest_clusters);
        for net in 0..last_net {
            if self.algo.is_net_dirty(net as i32) {
                self.nets[net].clear();
            }
        }
        for cluster in &clusters {
            let net = cluster.origin_net();
            if cluster.is_orphaned() && cluster.size() == 1 && self.algo.list.items[cluster.items()[0]].zone.is_some() {
                continue;
            }
            if self.algo.is_net_dirty(net) {
                self.nets[net as usize].add_cluster(cluster, &mut self.algo.list);
            }
        }
        self.algo.ratsnest_clusters = clusters;
        self.algo.clear_dirty_flags();
        self.update_ratsnest(board);
    }

    /// `CONNECTIVITY_DATA::updateRatsnest`.
    fn update_ratsnest(&mut self, board: &Board) {
        let dirty: Vec<usize> = (1..self.nets.len()).filter(|&i| self.nets[i].is_dirty() && self.nets[i].node_count() > 0).collect();
        for &i in &dirty {
            self.nets[i].update_net(&mut self.algo.list, board);
        }
        for &i in &dirty {
            self.nets[i].optimize_rn_edges(&self.algo.list, board);
        }
    }

    /// `CONNECTIVITY_DATA::ClearRatsnest`.
    pub fn clear_ratsnest(&mut self) {
        for net in &mut self.nets {
            net.clear();
        }
    }

    /// `CONNECTIVITY_DATA::GetNetCount`.
    pub fn net_count(&self) -> usize {
        self.algo.net_count()
    }

    /// `CONNECTIVITY_DATA::GetRatsnestForNet`.
    pub fn ratsnest_for_net(&mut self, net: i32) -> Option<&mut RnNet> {
        if net < 0 {
            return None;
        }
        self.nets.get_mut(net as usize)
    }

    /// `CONNECTIVITY_DATA::GetUnconnectedCount`.
    pub fn unconnected_count(&self, visible_only: bool) -> usize {
        let list = &self.algo.list;
        self.nets.iter().map(|net| net.edges(list).iter().filter(|e| e.visible || !visible_only).count()).sum()
    }

    /// `CONNECTIVITY_DATA::RunOnUnconnectedEdges`, collected in its order. Edges with a dirty end are skipped, as DRC skips them.
    pub fn unconnected_edges(&self) -> Vec<UnconnectedEdge> {
        self.clean_edges(0..self.nets.len() as i32)
    }

    /// `CONNECTIVITY_DATA::GetRatsnestForItems`: the edges whose two ends belong to `items`.
    pub fn ratsnest_for_items(&self, board: &Board, items: &[ItemRef]) -> Vec<UnconnectedEdge> {
        let set: BTreeSet<ItemRef> = items.iter().copied().collect();
        let nets: BTreeSet<i32> = items.iter().map(|&i| board.item_net(i)).collect();
        self.clean_edges(nets).into_iter().filter(|e| set.contains(&e.source) && set.contains(&e.target)).collect()
    }

    /// `CONNECTIVITY_DATA::GetRatsnestForPad`.
    pub fn ratsnest_for_pad(&self, board: &Board, pad: ItemRef) -> Vec<UnconnectedEdge> {
        self.clean_edges([board.item_net(pad)]).into_iter().filter(|e| e.source == pad || e.target == pad).collect()
    }

    /// `CONNECTIVITY_DATA::GetRatsnestForComponent`, which keeps the edges between two of the footprint's pads whatever
    /// KiCad's `aSkipInternalConnections` says.
    pub fn ratsnest_for_component(&self, board: &Board, footprint: usize) -> Vec<UnconnectedEdge> {
        let pads: BTreeSet<ItemRef> =
            (0..board.footprints[footprint].pads.len()).map(|p| ItemRef::Pad { footprint: footprint as u32, pad: p as u32 }).collect();
        let nets: BTreeSet<i32> = pads.iter().map(|&p| board.item_net(p)).collect();
        self.clean_edges(nets).into_iter().filter(|e| pads.contains(&e.source) || pads.contains(&e.target)).collect()
    }

    /// The edges of `nets` whose ends are both clean, in `GetEdges` order.
    fn clean_edges(&self, nets: impl IntoIterator<Item = i32>) -> Vec<UnconnectedEdge> {
        let list = &self.algo.list;
        let mut result = Vec::new();
        for code in nets {
            let Some(net) = usize::try_from(code).ok().and_then(|c| self.nets.get(c)) else { continue };
            let edges = net.edges(list);
            for edge in edges {
                let (Some(source), Some(target)) = (edge.source, edge.target) else { continue };
                if net.node_dirty(source, list) || net.node_dirty(target, list) {
                    continue;
                }
                let (a, b) = (net.anchor(source, list), net.anchor(target, list));
                let parent = |item: Option<ItemId>| list.items[item.expect("a clean anchor has an item")].parent;
                result.push(UnconnectedEdge {
                    net: code,
                    source: parent(a.item),
                    target: parent(b.item),
                    source_pos: a.pos,
                    target_pos: b.pos,
                    visible: edge.visible,
                });
            }
        }
        result
    }

    /// `CONNECTIVITY_DATA::GetNodeCount`: all nets when `net` is negative.
    pub fn node_count(&self, net: i32) -> usize {
        if net < 0 {
            self.nets.iter().map(RnNet::node_count).sum()
        } else {
            self.nets.get(net as usize).map_or(0, RnNet::node_count)
        }
    }

    /// `CONNECTIVITY_DATA::GetPadCount`: all nets when `net` is negative.
    pub fn pad_count(&self, board: &Board, net: i32) -> usize {
        let items = &self.algo.list.items;
        self.algo
            .list
            .order
            .iter()
            .filter(|&&id| {
                let item = &items[id];
                item.valid() && item.kicad_type == PCB_PAD_T && (net < 0 || net == board.item_net(item.parent))
            })
            .count()
    }

    fn connected_of(&self, item: ItemRef) -> impl Iterator<Item = ItemId> + '_ {
        self.algo.item_entry(item).iter().flat_map(|&c| self.algo.list.items[c].connected_items().iter().copied())
    }

    /// `CONNECTIVITY_DATA::GetConnectedItems`: the items of the clusters that hold `item`.
    pub fn connected_items(&mut self, board: &mut Board, item: ItemRef, ignore_nets: bool, exclude_zones: bool) -> Vec<ItemRef> {
        self.remove_invalid_net_refs();
        let (mode, net) = connected_items_search(board, item, ignore_nets);
        let clusters = self.algo.search_clusters_filtered(board, mode, exclude_zones, net);
        self.items_of_clusters_holding(&clusters, item)
    }

    /// `CONNECTIVITY_DATA::GetConnectedItems` on connections that are up to date, for a holder of shared access.
    pub fn connected_items_clean(&self, board: &Board, item: ItemRef, ignore_nets: bool, exclude_zones: bool) -> Vec<ItemRef> {
        let (mode, net) = connected_items_search(board, item, ignore_nets);
        let clusters = self.algo.search_clean_clusters(board, mode, exclude_zones, net);
        self.items_of_clusters_holding(&clusters, item)
    }

    fn items_of_clusters_holding(&self, clusters: &[CnCluster], item: ItemRef) -> Vec<ItemRef> {
        let items = &self.algo.list.items;
        clusters
            .iter()
            .filter(|c| c.contains_parent(items, item))
            .flat_map(|c| c.items().iter().filter(|&&i| items[i].valid()).map(|&i| items[i].parent))
            .collect()
    }

    /// `CONNECTIVITY_DATA::GetNetItems`, ordered by item reference in place of KiCad's pointer order.
    pub fn net_items(&self, net: i32, types: &[i32]) -> Vec<ItemRef> {
        let items = &self.algo.list.items;
        let set: BTreeSet<ItemRef> = self
            .algo
            .list
            .order
            .iter()
            .map(|&id| &items[id])
            .filter(|i| i.valid() && i.net() == net && types.contains(&i.kicad_type))
            .map(|i| i.parent)
            .collect();
        set.into_iter().collect()
    }

    /// `CONNECTIVITY_DATA::GetConnectedTracks`.
    pub fn connected_tracks(&self, item: ItemRef) -> Vec<ItemRef> {
        let items = &self.algo.list.items;
        let set: BTreeSet<ItemRef> = self
            .connected_of(item)
            .filter(|&c| items[c].valid() && matches!(items[c].kicad_type, PCB_TRACE_T | PCB_VIA_T | PCB_ARC_T))
            .map(|c| items[c].parent)
            .collect();
        set.into_iter().collect()
    }

    /// `CONNECTIVITY_DATA::GetConnectedPads`.
    pub fn connected_pads(&self, item: ItemRef) -> Vec<ItemRef> {
        let items = &self.algo.list.items;
        let set: BTreeSet<ItemRef> =
            self.connected_of(item).filter(|&c| items[c].valid() && items[c].kicad_type == PCB_PAD_T).map(|c| items[c].parent).collect();
        set.into_iter().collect()
    }

    /// `CONNECTIVITY_DATA::GetConnectedPadsAndVias`: the pads and the vias, with repeats, in the order of the connections.
    pub fn connected_pads_and_vias(&self, item: ItemRef) -> (Vec<ItemRef>, Vec<ItemRef>) {
        let items = &self.algo.list.items;
        let (mut pads, mut vias) = (Vec::new(), Vec::new());
        for c in self.connected_of(item).filter(|&c| items[c].valid()) {
            match items[c].kicad_type {
                PCB_PAD_T => pads.push(items[c].parent),
                PCB_VIA_T => vias.push(items[c].parent),
                _ => {}
            }
        }
        (pads, vias)
    }

    /// `CONNECTIVITY_DATA::GetZoneIslandConnections`: for each island of the zone on `layer`, the items it connects to.
    pub fn zone_island_connections(&self, zone: ItemRef, layer: PcbLayerId) -> Vec<BTreeSet<ItemRef>> {
        let items = &self.algo.list.items;
        self.algo
            .item_entry(zone)
            .iter()
            .map(|&c| &items[c])
            .filter(|island| island.zone.is_some() && island.valid() && island.board_layer() == layer)
            .map(|island| island.connected_items().iter().filter(|&&o| items[o].valid()).map(|&o| items[o].parent).collect())
            .collect()
    }

    /// `CONNECTIVITY_DATA::FillIsolatedIslandsMap` with connectivity already rebuilt.
    pub fn fill_isolated_islands_map(
        &mut self,
        board: &mut Board,
        map: &mut std::collections::BTreeMap<u32, std::collections::BTreeMap<PcbLayerId, IsolatedIslands>>,
    ) {
        self.remove_invalid_net_refs();
        self.algo.fill_isolated_islands_map(board, map);
    }

    /// `CONNECTIVITY_DATA::IsConnectedOnLayer`. An empty `types` matches every item type.
    pub fn is_connected_on_layer(&self, board: &Board, item: ItemRef, layer: PcbLayerId, types: &[i32]) -> bool {
        let items = &self.algo.list.items;
        let parent_footprint = board.item_footprint(item);
        let ly_idx = if layer == B_CU { i32::MAX } else { layer.0 };
        let item_net = board.item_net(item);
        for c in self.connected_of(item) {
            let connected = &items[c];
            if !(connected.valid()
                && connected.start_layer() <= ly_idx
                && connected.end_layer() >= ly_idx
                && (types.is_empty() || types.contains(&connected.kicad_type))
                && connected.net() == item_net)
            {
                continue;
            }
            let connected_item = connected.parent;
            if connected_item == item {
                continue;
            }
            if parent_footprint.is_some() && board.item_footprint(connected_item) == parent_footprint {
                continue;
            }
            if let (Item::Pad(this_pad), Item::Pad(other_pad)) = (board.item(item), board.item(connected_item)) {
                let conditional = |mode: UnconnectedLayerMode| {
                    matches!(mode, UnconnectedLayerMode::RemoveExceptStartAndEnd | UnconnectedLayerMode::RemoveAll)
                };
                if conditional(this_pad.padstack.unconnected_layer_mode) && conditional(other_pad.padstack.unconnected_layer_mode) {
                    continue;
                }
            }
            if let Some(zone_layer) = &connected.zone {
                let ItemRef::Zone(zi) = connected_item else { unreachable!() };
                let zone = &board.zones[zi as usize];
                let island = zone_layer.subpoly_index;
                match board.item(item) {
                    Item::Pad(pad) => {
                        if zone.is_filled {
                            let fill = zone.fill_poly_set(layer);
                            let mut hull = ShapePolySet::new();
                            let max_error = board.design.max_error;
                            pad.transform_shape_to_polygon(&mut hull, pad.padstack.effective_layer_for(layer), 0, max_error, ErrorLoc::Inside);
                            let hull = hull.coutline(0);
                            if fill.coutline(island).cpoints().iter().any(|&pt| !hull.point_inside(pt, 0, false)) {
                                return true;
                            }
                        }
                        continue;
                    }
                    Item::Via(via) => {
                        if zone.is_filled {
                            let fill = zone.fill_poly_set(layer);
                            let hull = ShapeCircle::new(via.pos, via.width(layer) / 2);
                            let outside = |pt: V2| !ShapeRef::Circle(&hull).collide_seg(&Seg::new(pt, pt), 0, None, None);
                            if fill.coutline(island).cpoints().iter().any(|&pt| outside(pt)) {
                                return true;
                            }
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            return true;
        }
        false
    }

    /// `PAD::FlashLayer( aLayer, false )` and `PCB_VIA::FlashLayer`.
    pub fn flash_layer(&self, board: &Board, item: ItemRef, layer: PcbLayerId) -> bool {
        if layer == UNDEFINED_LAYER {
            return true;
        }
        match board.item(item) {
            Item::Pad(pad) => {
                if !pad.is_on_layer(layer) {
                    return false;
                }
                let ps = &pad.padstack;
                let shape = &ps.copper_layer(layer).shape;
                if pad.attribute == PadAttrib::Npth && layer.is_copper() {
                    if shape.shape == PadShape::Circle && ps.drill.shape == DrillShape::Circle {
                        if shape.offset == V2::default() && ps.drill.size.x >= shape.size.x {
                            return false;
                        }
                    } else if shape.shape == PadShape::Oval
                        && ps.drill.shape == DrillShape::Oblong
                        && shape.offset == V2::default()
                        && ps.drill.size.x >= shape.size.x
                        && ps.drill.size.y >= shape.size.y
                    {
                        return false;
                    }
                }
                if pad.attribute == PadAttrib::Pth && (layer == F_MASK || layer == B_MASK) {
                    return true;
                }
                let layer = if is_front_board_tech(layer) {
                    F_CU
                } else if is_back_board_tech(layer) {
                    B_CU
                } else {
                    layer
                };
                if pad.attribute == PadAttrib::Pth && layer.is_copper() {
                    match ps.unconnected_layer_mode {
                        UnconnectedLayerMode::KeepAll => return true,
                        UnconnectedLayerMode::StartEndOnly => return layer == ps.drill.start || layer == ps.drill.end,
                        UnconnectedLayerMode::RemoveExceptStartAndEnd if layer.is_external_copper() => return true,
                        _ => {}
                    }
                    if pad.zone_layer_override(layer) == ZoneLayerOverride::ForceFlashed {
                        return true;
                    }
                    return self.is_connected_on_layer(board, item, layer, &NON_ZONE_TYPES);
                }
                true
            }
            Item::Via(via) => {
                if !via.is_on_layer(layer, board) {
                    return false;
                }
                if !layer.is_copper() {
                    return true;
                }
                let drill = &via.padstack.drill;
                match via.padstack.unconnected_layer_mode {
                    UnconnectedLayerMode::KeepAll => return true,
                    UnconnectedLayerMode::RemoveExceptStartAndEnd if layer == drill.start || layer == drill.end => return true,
                    UnconnectedLayerMode::StartEndOnly => return layer == drill.start || layer == drill.end,
                    _ => {}
                }
                via.zone_layer_override(layer) == ZoneLayerOverride::ForceFlashed
                    || self.is_connected_on_layer(board, item, layer, &NON_ZONE_TYPES)
            }
            _ => true,
        }
    }

    /// `CONNECTIVITY_DATA::TestTrackEndpointDangling`: the dangling end, or `None` when the track or via connects.
    /// A zone is tested against its fill, as when DRC has not built its zone R-tree cache.
    pub fn test_track_endpoint_dangling(&self, board: &Board, track: ItemRef, ignore_tracks_in_pads: bool) -> Option<V2> {
        let entry = self.algo.item_entry(track);
        let &citem = entry.first()?;
        let items = &self.algo.list.items;
        if !items[citem].valid() {
            return None;
        }
        match board.item(track) {
            Item::Track(t) => {
                let layer = t.layer;
                let accuracy = ki_round(t.width as f64 / 2.0);
                let (mut start_count, mut end_count) = (0, 0);
                for &c in items[citem].connected_items() {
                    let connected = &items[c];
                    let parent = connected.parent;
                    let (hit_start, hit_end) = if let ItemRef::Zone(zi) = parent {
                        let fill = board.zones[zi as usize].fill_poly_set(layer);
                        let shape = ShapeRef::PolySet(&fill);
                        (shape.collide_point(t.start, accuracy, None, None), shape.collide_point(t.end, accuracy, None, None))
                    } else {
                        let shape = connected.effective_shape(board, layer, self.flash_layer(board, parent, layer));
                        match shape.as_ref() {
                            Some(s) => (s.collide_point(t.start, accuracy, None, None), s.collide_point(t.end, accuracy, None, None)),
                            None => (false, false),
                        }
                    };
                    if hit_start && hit_end {
                        if matches!(parent, ItemRef::Zone(_)) {
                            return None;
                        }
                        if matches!(connected.kicad_type, PCB_PAD_T | PCB_VIA_T) && ignore_tracks_in_pads {
                            return None;
                        }
                        if min_dist(board, parent, t.start) < min_dist(board, parent, t.end) {
                            start_count += 1;
                        } else {
                            end_count += 1;
                        }
                    } else if hit_start {
                        start_count += 1;
                    } else if hit_end {
                        end_count += 1;
                    }
                    if start_count > 0 && end_count > 0 {
                        return None;
                    }
                }
                Some(if start_count == 0 { t.start } else { t.end })
            }
            Item::Via(via) => {
                let connected = items[citem].connected_items();
                if connected.is_empty() {
                    return if via.net <= 0 { None } else { Some(via.pos) };
                }
                let first_layer = items[connected[0]].layer();
                if connected.iter().any(|&c| items[c].layer() != first_layer) {
                    return None;
                }
                Some(via.pos)
            }
            _ => None,
        }
    }
}

/// The cluster search of `CONNECTIVITY_DATA::GetConnectedItems`: within the item's net unless nets are ignored.
fn connected_items_search(board: &Board, item: ItemRef, ignore_nets: bool) -> (ClusterSearchMode, i32) {
    if ignore_nets {
        (ClusterSearchMode::Propagate, -1)
    } else {
        (ClusterSearchMode::ConnectivityCheck, board.item_net(item))
    }
}

/// `getMinDist` of `CONNECTIVITY_DATA::TestTrackEndpointDangling`.
fn min_dist(board: &Board, item: ItemRef, point: V2) -> i32 {
    match board.item(item) {
        Item::Track(track) => track.start.distance(point).min(track.end.distance(point)) as i32,
        _ => board.item_position(item).distance(point) as i32,
    }
}
