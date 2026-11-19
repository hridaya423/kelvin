// Port of KiCad 10.0.8 pcbnew/connectivity/connectivity_algo.cpp and connectivity_algo.h.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::stl_sort;

use crate::pcb::board::Board;
use crate::pcb::board_connected_item::{Item, ItemRef};
use crate::pcb::item::{Drawing, PCB_PAD_T, PCB_VIA_T, PCB_ZONE_T};
use crate::pcb::layer::*;
use crate::pcb::pad::ZoneLayerOverride;
use crate::pcb::zone::{TeardropType, Zone};

use super::items::{CnCluster, CnItem, CnList, ItemId, ZoneLayer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterSearchMode {
    Propagate,
    ConnectivityCheck,
    Ratsnest,
}

/// `ISOLATED_ISLANDS`: outline indices of one zone layer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IsolatedIslands {
    pub isolated_outlines: Vec<i32>,
    pub single_connection_outlines: Vec<i32>,
}

/// `CN_CONNECTIVITY_ALGO`.
#[derive(Default)]
pub struct ConnectivityAlgo {
    pub list: CnList,
    pub item_map: HashMap<ItemRef, Vec<ItemId>>,
    pub conn_clusters: Vec<CnCluster>,
    pub ratsnest_clusters: Vec<CnCluster>,
    pub net_changes: Vec<(ItemRef, i32)>,
    pub keep_nets: bool,
    dirty_nets: Vec<bool>,
    next_cluster_serial: u64,
}

/// A zone's fill on one layer, triangulated as `BOARD::CacheTriangulation` leaves it before `CONNECTIVITY_DATA::Build`.
fn zone_fill_poly_set(zone: &Zone, layer: PcbLayerId) -> ShapePolySet {
    let mut poly = zone.fill_poly_set(layer);
    poly.cache_triangulation(true, false);
    poly
}

fn is_teardrop(zone: &Zone) -> bool {
    zone.teardrop_type != TeardropType::None
}

/// The zone layers of each (zone, layer) fill of `jobs`, triangulated on scoped threads as `BOARD::CacheTriangulation`
/// does on its thread pool. The result is in `jobs` order whatever the thread count.
fn zone_layers_in_parallel(board: &Board, jobs: &[(usize, PcbLayerId)]) -> Vec<Vec<ZoneLayer>> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(jobs.len());
    let worker = || {
        let mut done = Vec::new();
        loop {
            let job = next.fetch_add(1, Ordering::Relaxed);
            let Some(&(zi, layer)) = jobs.get(job) else { return done };
            let zone = &board.zones[zi];
            let fill = zone_fill_poly_set(zone, layer);
            done.push((job, (0..fill.outline_count()).map(|j| ZoneLayer::new(&fill, layer, j, is_teardrop(zone))).collect()));
        }
    };
    let mut done: Vec<(usize, Vec<ZoneLayer>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(worker)).collect();
        workers.into_iter().flat_map(|w| w.join().expect("a triangulation thread finishes")).collect()
    });
    done.sort_by_key(|(job, _)| *job);
    done.into_iter().map(|(_, zitems)| zitems).collect()
}

impl ConnectivityAlgo {
    pub fn item_exists(&self, item: ItemRef) -> bool {
        self.item_map.contains_key(&item)
    }

    pub fn item_entry(&self, item: ItemRef) -> &[ItemId] {
        self.item_map.get(&item).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn is_net_dirty(&self, net: i32) -> bool {
        net >= 0 && self.dirty_nets.get(net as usize).copied().unwrap_or(false)
    }

    pub fn clear_dirty_flags(&mut self) {
        self.dirty_nets.iter_mut().for_each(|d| *d = false);
    }

    pub fn net_count(&self) -> usize {
        self.dirty_nets.len()
    }

    /// `CN_CONNECTIVITY_ALGO::MarkNetAsDirty`.
    pub fn mark_net_as_dirty(&mut self, net: i32) {
        if net < 0 {
            return;
        }
        let net = net as usize;
        if self.dirty_nets.len() <= net {
            let last_net = self.dirty_nets.len().saturating_sub(1);
            self.dirty_nets.resize(net + 1, false);
            for d in &mut self.dirty_nets[last_net..=net] {
                *d = true;
            }
        }
        self.dirty_nets[net] = true;
    }

    fn mark_item_net_as_dirty(&mut self, board: &Board, item: ItemRef) {
        self.mark_net_as_dirty(board.item_net(item));
    }

    /// `CN_CONNECTIVITY_ALGO::Build`.
    pub fn build(&mut self, board: &Board) {
        let mut jobs = Vec::new();
        for (zi, zone) in board.zones.iter().enumerate() {
            if !zone.layers.and(Lset::all_cu()).any() {
                continue;
            }
            self.item_map.insert(ItemRef::Zone(zi as u32), Vec::new());
            self.mark_net_as_dirty(zone.net);
            let layers = board.enabled_layers.and(zone.layers).and(Lset::all_cu());
            jobs.extend(layers.seq().into_iter().map(|layer| (zi, layer)));
        }
        for (&(zi, _), zitems) in jobs.iter().zip(zone_layers_in_parallel(board, &jobs)) {
            let parent = ItemRef::Zone(zi as u32);
            for zitem in zitems {
                let id = self.list.add_zone_layer(board, parent, zitem);
                self.item_map.entry(parent).or_default().push(id);
            }
        }
        for ti in 0..board.tracks.len() {
            self.add(board, ItemRef::Track(ti as u32));
        }
        for (fi, footprint) in board.footprints.iter().enumerate() {
            for pi in 0..footprint.pads.len() {
                self.add(board, ItemRef::Pad { footprint: fi as u32, pad: pi as u32 });
            }
        }
        for (di, drawing) in board.drawings.iter().enumerate() {
            if let Drawing::Shape(shape) = drawing {
                if shape.layer.is_copper() {
                    self.add(board, ItemRef::Shape(di as u32));
                }
            }
        }
    }

    /// `CN_CONNECTIVITY_ALGO::Add`.
    pub fn add(&mut self, board: &Board, item: ItemRef) -> bool {
        if !board.item_is_on_copper(item) {
            return false;
        }
        if self.item_map.get(&item).is_some_and(|e| !e.is_empty()) {
            return false;
        }
        match board.item(item) {
            Item::Pad(_) => {
                let id = self.list.add_pad(board, item);
                self.item_map.insert(item, id.into_iter().collect());
            }
            Item::Track(_) => {
                let id = self.list.add_track(board, item);
                self.item_map.insert(item, vec![id]);
            }
            Item::Via(_) => {
                let id = self.list.add_via(board, item);
                self.item_map.insert(item, vec![id]);
            }
            Item::Shape(shape) => {
                if !shape.layer.is_copper() {
                    return false;
                }
                let id = self.list.add_shape(board, item);
                self.item_map.insert(item, vec![id]);
            }
            Item::Zone(zone) => {
                self.item_map.insert(item, Vec::new());
                let layers = board.enabled_layers.and(zone.layers);
                for layer in layers.seq() {
                    let fill = zone_fill_poly_set(zone, layer);
                    for j in 0..fill.outline_count() {
                        let zl = ZoneLayer::new(&fill, layer, j, is_teardrop(zone));
                        let id = self.list.add_zone_layer(board, item, zl);
                        self.list.add_zone_layer_anchors(id);
                        self.item_map.entry(item).or_default().push(id);
                    }
                }
            }
        }
        self.mark_item_net_as_dirty(board, item);
        true
    }

    /// `CN_CONNECTIVITY_ALGO::Remove` for one connected item. A footprint is the removal of each of its pads.
    pub fn remove(&mut self, board: &Board, item: ItemRef) -> bool {
        self.mark_item_net_as_dirty(board, item);
        let Some(entry) = self.item_map.remove(&item) else { return true };
        for id in entry {
            self.list.items[id].set_valid(false);
        }
        self.list.set_dirty(true);
        self.list.set_has_invalid(true);
        true
    }

    /// `CN_CONNECTIVITY_ALGO::RemoveInvalidRefs`. Connections are symmetric, so only an invalid item and the items
    /// connected to it can hold a reference to an invalid item.
    pub fn remove_invalid_refs(&mut self) {
        let valid = self.list.valid_flags();
        let mut holders: Vec<ItemId> = Vec::new();
        for &id in self.list.order.iter().filter(|&&id| !valid[id]) {
            holders.push(id);
            holders.extend_from_slice(self.list.items[id].connected_items());
        }
        holders.sort_unstable();
        holders.dedup();
        for id in holders {
            self.list.items[id].remove_invalid_refs(&valid);
        }
    }

    /// `CN_CONNECTIVITY_ALGO::searchConnections`. The caller drops the ratsnest edges of invalid anchors.
    pub fn search_connections(&mut self, board: &mut Board) {
        self.remove_invalid_refs();
        self.list.remove_invalid_items();
        let dirty_items: Vec<ItemId> = self.list.order.iter().copied().filter(|&id| self.list.items[id].dirty()).collect();
        if self.list.is_dirty() {
            let mut deferred: Vec<(ItemId, i32)> = Vec::new();
            for &id in &dirty_items {
                let mut candidates = Vec::new();
                self.list.find_nearby(id, |c| candidates.push(c));
                for candidate in candidates {
                    self.visit(board, id, candidate, &mut deferred);
                }
            }
            stl_sort::sort_by(&mut deferred, |a, b| a.0 < b.0);
            let mut it = 0;
            while it < deferred.len() {
                let cn_item = deferred[it].0;
                let mut group_end = it;
                while group_end < deferred.len() && deferred[group_end].0 == cn_item {
                    group_end += 1;
                }
                let items = &self.list.items;
                let has_non_zone = items[cn_item].connected_items().iter().any(|&c| items[c].kicad_type != PCB_ZONE_T);
                if !has_non_zone {
                    let parent = items[cn_item].parent;
                    let existing = board.item_net(parent);
                    let keep_existing = deferred[it..group_end].iter().any(|e| e.1 == existing);
                    if !keep_existing && !self.keep_nets {
                        let best = deferred[it..group_end].iter().map(|e| e.1).min().unwrap_or(i32::MAX);
                        self.net_changes.push((parent, existing));
                        self.set_parent_net(board, parent, best);
                    }
                }
                it = group_end;
            }
        }
        self.list.clear_dirty_flags();
    }

    /// `SetNetCode` of a connected item, with the copy of its net in its connectivity items.
    fn set_parent_net(&mut self, board: &mut Board, parent: ItemRef, net: i32) {
        board.set_item_net(parent, net);
        let net = board.item_net(parent);
        for &id in self.item_map.get(&parent).into_iter().flatten() {
            self.list.items[id].set_net(net);
        }
    }

    fn connect(&mut self, a: ItemId, b: ItemId) {
        self.list.items[a].connect(b);
        self.list.items[b].connect(a);
    }

    /// `CN_VISITOR::operator()`: `item` is the item searched for, `candidate` one the R-tree found.
    fn visit(&mut self, board: &Board, item: ItemId, candidate: ItemId, deferred: &mut Vec<(ItemId, i32)>) {
        let items = &self.list.items;
        let (ci, mi) = (&items[candidate], &items[item]);
        if !ci.valid() || !mi.valid() {
            return;
        }
        if ci.parent == mi.parent {
            return;
        }
        if !ci.can_change_net() && !mi.can_change_net() && ci.net() != mi.net() {
            return;
        }
        if ci.dirty() && candidate < item {
            return;
        }
        let (a_zone, b_zone) = (ci.kicad_type == PCB_ZONE_T, mi.kicad_type == PCB_ZONE_T);
        if a_zone && b_zone {
            if check_zone_zone_connection(mi, ci) {
                self.connect(item, candidate);
            }
            return;
        }
        if a_zone {
            self.check_zone_item_connection(board, candidate, item, deferred);
            return;
        }
        if b_zone {
            self.check_zone_item_connection(board, item, candidate, deferred);
            return;
        }
        let common = board
            .item_layer_set(ci.parent)
            .and(board.item_layer_set(mi.parent))
            .and(board.enabled_layers);
        for layer in common.seq() {
            let shape_a = ci.effective_shape(board, layer, !conditionally_flashed(board, ci.parent, layer));
            let shape_b = mi.effective_shape(board, layer, !conditionally_flashed(board, mi.parent, layer));
            if shape_a.collide(&shape_b) {
                self.connect(item, candidate);
                return;
            }
        }
    }

    /// `CN_VISITOR::checkZoneItemConnection`.
    fn check_zone_item_connection(&mut self, board: &Board, zone_id: ItemId, item_id: ItemId, deferred: &mut Vec<(ItemId, i32)>) {
        let items = &self.list.items;
        let (zone_item, item) = (&items[zone_id], &items[item_id]);
        let zl = zone_item.zone.as_ref().expect("a zone item has a zone layer");
        let layer = zl.layer;
        if !board.item_is_on_layer(item.parent, layer) {
            return;
        }
        match board.item(item.parent) {
            Item::Pad(pad) => {
                if pad.conditionally_flashed(layer) && pad.zone_layer_override(layer) == ZoneLayerOverride::ForceNoZoneConnection {
                    return;
                }
                if pad.is_backdrilled_or_post_machined(layer, board) {
                    return;
                }
            }
            Item::Via(via) => {
                if via.conditionally_flashed(layer) && via.zone_layer_override(layer) == ZoneLayerOverride::ForceNoZoneConnection {
                    return;
                }
                if via.is_backdrilled_or_post_machined(layer) {
                    return;
                }
            }
            _ => {}
        }
        let mut hit = (0..item.anchor_count()).any(|i| zl.contains_point(item.get_anchor(i, board, &self.list.anchors)));
        if !hit {
            hit = item.effective_shape(board, layer, true).as_ref().is_some_and(|s| zl.collide(s));
        }
        if hit {
            if item.kicad_type == PCB_VIA_T && item.can_change_net() {
                deferred.push((item_id, zone_item.net()));
            }
            self.connect(zone_id, item_id);
        }
    }

    /// `CN_CONNECTIVITY_ALGO::SearchClusters( aMode )`.
    pub fn search_clusters(&mut self, board: &mut Board, mode: ClusterSearchMode) -> Vec<CnCluster> {
        self.search_clusters_filtered(board, mode, mode == ClusterSearchMode::Propagate, -1)
    }

    /// `CN_CONNECTIVITY_ALGO::SearchClusters( aMode, aExcludeZones, aSingleNet )`.
    pub fn search_clusters_filtered(
        &mut self,
        board: &mut Board,
        mode: ClusterSearchMode,
        exclude_zones: bool,
        single_net: i32,
    ) -> Vec<CnCluster> {
        if self.list.is_dirty() {
            self.search_connections(board);
        }
        let mut serial = self.next_cluster_serial;
        let clusters = self.collect_clusters(board, mode, exclude_zones, single_net, &mut serial);
        self.next_cluster_serial = serial;
        clusters
    }

    /// `SearchClusters( aMode, aExcludeZones, aSingleNet )` on connections that are up to date, for a holder of
    /// shared access. The clusters take the next serials and do not use them up.
    pub fn search_clean_clusters(&self, board: &Board, mode: ClusterSearchMode, exclude_zones: bool, single_net: i32) -> Vec<CnCluster> {
        assert!(!self.list.is_dirty(), "a shared cluster search needs searched connections");
        self.collect_clusters(board, mode, exclude_zones, single_net, &mut self.next_cluster_serial.clone())
    }

    fn collect_clusters(
        &self,
        board: &Board,
        mode: ClusterSearchMode,
        exclude_zones: bool,
        single_net: i32,
        serial: &mut u64,
    ) -> Vec<CnCluster> {
        let within_any_net = mode != ClusterSearchMode::Propagate;
        let items = &self.list.items;
        let nets: Vec<i32> = items.iter().map(|item| item.net()).collect();
        let item_set: Vec<ItemId> = self
            .list
            .order
            .iter()
            .copied()
            .filter(|&id| {
                let item = &items[id];
                let net = nets[id];
                !(within_any_net && net <= 0)
                    && item.valid()
                    && !(single_net >= 0 && net != single_net)
                    && !(exclude_zones && item.kicad_type == PCB_ZONE_T)
            })
            .collect();
        let mut visited = vec![false; items.len()];
        let mut clusters = Vec::new();
        let mut queue = VecDeque::new();
        for root in item_set {
            if visited[root] {
                continue;
            }
            let mut cluster = CnCluster::new(*serial);
            *serial += 1;
            visited[root] = true;
            let root_net = nets[root];
            queue.clear();
            queue.push_back(root);
            while let Some(current) = queue.pop_front() {
                cluster.add(current, nets[current], items, board);
                for &n in items[current].connected_items() {
                    let ni = &items[n];
                    if within_any_net && nets[n] != root_net {
                        continue;
                    }
                    if exclude_zones && ni.kicad_type == PCB_ZONE_T {
                        continue;
                    }
                    if !visited[n] && ni.valid() {
                        visited[n] = true;
                        queue.push_back(n);
                    }
                }
            }
            clusters.push(cluster);
        }
        let mut order: Vec<usize> = (0..clusters.len()).collect();
        stl_sort::sort_by(&mut order, |&a, &b| clusters[a].origin_net() < clusters[b].origin_net());
        let mut slots: Vec<Option<CnCluster>> = clusters.into_iter().map(Some).collect();
        order.into_iter().map(|i| slots[i].take().expect("each cluster once")).collect()
    }

    /// `CN_CONNECTIVITY_ALGO::PropagateNets`.
    pub fn propagate_nets(&mut self, board: &mut Board) {
        self.update_jumper_pads(board);
        self.conn_clusters = self.search_clusters(board, ClusterSearchMode::Propagate);
        self.propagate_connections(board);
    }

    /// `CN_CONNECTIVITY_ALGO::propagateConnections`.
    fn propagate_connections(&mut self, board: &mut Board) {
        let clusters = std::mem::take(&mut self.conn_clusters);
        for cluster in &clusters {
            if cluster.is_conflicting() || !cluster.has_valid_net() {
                continue;
            }
            for &id in cluster.items() {
                let item = &self.list.items[id];
                if !item.valid() || !item.can_change_net() {
                    continue;
                }
                let parent = item.parent;
                let net = item.net();
                if net != cluster.origin_net() && !self.keep_nets {
                    self.mark_net_as_dirty(net);
                    self.mark_net_as_dirty(cluster.origin_net());
                    self.net_changes.push((parent, net));
                    self.set_parent_net(board, parent, cluster.origin_net());
                }
            }
        }
        self.conn_clusters = clusters;
    }

    /// `CN_CONNECTIVITY_ALGO::GetClusters`.
    pub fn get_clusters(&mut self, board: &mut Board) -> &[CnCluster] {
        self.ratsnest_clusters = self.search_clusters(board, ClusterSearchMode::Ratsnest);
        &self.ratsnest_clusters
    }

    /// `CN_CONNECTIVITY_ALGO::updateJumperPads`.
    fn update_jumper_pads(&mut self, board: &Board) {
        let mut pads_by_footprint: BTreeMap<usize, BTreeMap<String, Vec<ItemId>>> = BTreeMap::new();
        for &id in &self.list.order {
            let item = &self.list.items[id];
            if !item.valid() || item.kicad_type != PCB_PAD_T {
                continue;
            }
            let ItemRef::Pad { footprint, .. } = item.parent else { continue };
            let fp = &board.footprints[footprint as usize];
            if !fp.duplicate_pad_numbers_are_jumpers && fp.jumper_pad_groups.is_empty() {
                continue;
            }
            let Item::Pad(pad) = board.item(item.parent) else { continue };
            pads_by_footprint.entry(footprint as usize).or_default().entry(pad.number.clone()).or_default().push(id);
        }
        for (footprint, pads_map) in &pads_by_footprint {
            let fp = &board.footprints[*footprint];
            if fp.duplicate_pad_numbers_are_jumpers {
                for pads in pads_map.values() {
                    self.connect_all(pads);
                }
            }
            for group in &fp.jumper_pad_groups {
                let to_connect: Vec<ItemId> =
                    group.iter().flat_map(|number| pads_map.get(number).into_iter().flatten().copied()).collect();
                self.connect_all(&to_connect);
            }
        }
    }

    fn connect_all(&mut self, list: &[ItemId]) {
        for i in 0..list.len() {
            for j in 1..list.len() {
                self.connect(list[i], list[j]);
            }
        }
    }

    /// `CN_CONNECTIVITY_ALGO::FillIsolatedIslandsMap` with connectivity already rebuilt.
    pub fn fill_isolated_islands_map(&mut self, board: &mut Board, map: &mut BTreeMap<u32, BTreeMap<PcbLayerId, IsolatedIslands>>) {
        self.conn_clusters = self.search_clusters(board, ClusterSearchMode::ConnectivityCheck);
        for (&zone, zone_islands) in map.iter_mut() {
            for (&layer, layer_islands) in zone_islands.iter_mut() {
                if board.zones[zone as usize].fills.get(&layer).is_none_or(|f| f.outlines.is_empty()) {
                    continue;
                }
                let mut not_in_connectivity = true;
                for cluster in &self.conn_clusters {
                    for &id in cluster.items() {
                        let item = &self.list.items[id];
                        if item.parent == ItemRef::Zone(zone) && item.board_layer() == layer {
                            let z = item.zone.as_ref().expect("a zone item has a zone layer");
                            not_in_connectivity = false;
                            if cluster.is_orphaned() {
                                layer_islands.isolated_outlines.push(z.subpoly_index);
                            } else if item.has_single_connection(&self.list.items) {
                                layer_islands.single_connection_outlines.push(z.subpoly_index);
                            }
                        }
                    }
                }
                if not_in_connectivity && layer.is_copper() {
                    layer_islands.isolated_outlines.push(0);
                }
            }
        }
    }
}

/// `ConditionallyFlashed` of a pad or a via; other items never flash conditionally.
fn conditionally_flashed(board: &Board, item: ItemRef, layer: PcbLayerId) -> bool {
    match board.item(item) {
        Item::Pad(pad) => pad.conditionally_flashed(layer),
        Item::Via(via) => via.conditionally_flashed(layer),
        _ => true,
    }
}

/// `CN_VISITOR::checkZoneZoneConnection`.
fn check_zone_zone_connection(a: &CnItem, b: &CnItem) -> bool {
    let (Some(za), Some(zb)) = (&a.zone, &b.zone) else { return false };
    if !za.has_valid_outline() || !zb.has_valid_outline() {
        return false;
    }
    let (box_a, box_b) = (a.bbox(), b.bbox());
    if zb.layer != za.layer {
        return false;
    }
    if !box_a.intersects(&box_b) {
        return false;
    }
    for &pt in za.outline.cpoints() {
        if box_b.contains(pt) && zb.contains_point(pt) {
            return true;
        }
    }
    for &pt in zb.outline.cpoints() {
        if box_a.contains(pt) && za.contains_point(pt) {
            return true;
        }
    }
    false
}
