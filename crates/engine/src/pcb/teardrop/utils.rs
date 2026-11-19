// Port of KiCad 10.0.8 pcbnew/teardrop/teardrop_utils.cpp (the track caches, the copper index, the clearance and zone
// queries, the fitted width, the chord test and findTouchingTrack).

use std::collections::{BTreeSet, HashMap};

use crate::geom::convert_basic_shapes_to_polygon::transform_circle_to_polygon_min_segs;
use crate::geom::seg::Seg;
use crate::geom::shape::{ErrorLoc, Shape, ShapeRef};
use crate::geom::shape_line_chain::Intersection;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::util::ki_round;
use crate::geom::{V2, V2D};
use crate::libeval::drc_rule::DrcConstraintType;

use super::super::board::Board;
use super::super::board_connected_item::ItemRef;
use super::super::drc::describe::track_length;
use super::super::drc::engine::DrcEngine;
use super::super::drc::rtree::DrcRtree;
use super::super::expr::item::ItemId;
use super::super::expr::ExprBoard;
use super::super::item::Drawing;
use super::super::layer::PcbLayerId;
use super::super::pad::Pad;
use super::super::padstack::{PadShape, Teardrop};
use super::super::table::Table;
use super::super::track::{BoardTrack, Track};
use super::{is_point_on_ends, track_at, TdTrack, TeardropManager};

/// `TRACK_BUFFER::idxFromLayNet`.
fn idx_from_lay_net(layer: PcbLayerId, netcode: i32) -> i32 {
    (netcode << 8) + (layer.0 & 0xFF)
}

/// The pad behind `item`, if it is one.
pub(super) fn pad_of(board: &Board, item: ItemId) -> Option<&Pad> {
    match item {
        ItemId::Pad { footprint, pad } => Some(&board.footprints[footprint as usize].pads[pad as usize]),
        _ => None,
    }
}

/// `TEARDROP_MANAGER::GetWidth`.
pub(super) fn get_width(board: &Board, item: ItemId, layer: PcbLayerId) -> i32 {
    match item {
        ItemId::Pad { .. } => {
            let size = pad_of(board, item).expect("a pad").size(layer);
            size.x.min(size.y)
        }
        ItemId::Track(index) => match &board.tracks[index as usize] {
            BoardTrack::Via(via) => via.width(layer),
            BoardTrack::Track(track) => track.width,
        },
        _ => 0,
    }
}

/// `TEARDROP_MANAGER::IsRound`.
pub(super) fn is_round(board: &Board, item: ItemId, layer: PcbLayerId) -> bool {
    match pad_of(board, item) {
        Some(pad) => {
            let shape = pad.shape(layer);
            let size = pad.size(layer);
            shape == PadShape::Circle || (shape == PadShape::Oval && size.x == size.y)
        }
        None => true,
    }
}

/// `GetPosition` of a pad, a via or a track.
pub(super) fn position_of(board: &Board, item: ItemId) -> V2 {
    match item {
        ItemId::Pad { .. } => pad_of(board, item).expect("a pad").pos,
        ItemId::Track(index) => match &board.tracks[index as usize] {
            BoardTrack::Via(via) => via.pos,
            BoardTrack::Track(track) => track.start,
        },
        _ => unreachable!("a teardrop anchor is a pad, a via or a track"),
    }
}

/// `HitTest( aPosition, aAccuracy )` of a pad, a via or a track.
pub(super) fn hit_test(board: &Board, item: ItemId, position: V2, accuracy: i32, max_error: i32) -> bool {
    match item {
        ItemId::Pad { .. } => pad_of(board, item).expect("a pad").hit_test(position, accuracy, max_error),
        ItemId::Track(index) => match &board.tracks[index as usize] {
            BoardTrack::Via(via) => via.hit_test(position, accuracy),
            BoardTrack::Track(track) => track.hit_test(position, accuracy),
        },
        _ => unreachable!("a teardrop anchor is a pad, a via or a track"),
    }
}

/// The pad, via or track outline that teardrops meet: a circle of `GetWidth / 2` for a round anchor, else the pad
/// shape on `layer`.
pub(super) fn anchor_polygon(board: &Board, item: ItemId, position: V2, layer: PcbLayerId, max_error: i32) -> ShapePolySet {
    let mut buffer = ShapePolySet::new();
    if is_round(board, item, layer) {
        transform_circle_to_polygon_min_segs(&mut buffer, position, get_width(board, item, layer) / 2, max_error, ErrorLoc::Inside, 16);
    } else {
        pad_of(board, item).expect("only a pad is not round").transform_shape_to_polygon(&mut buffer, layer, 0, max_error, ErrorLoc::Inside, board.design.max_error);
    }
    buffer
}

/// `BOARD_CONNECTED_ITEM::GetNetCode` of a connected item, `NETINFO_LIST::UNCONNECTED` for any other.
fn copper_netcode(board: &Board, item: ItemId) -> i32 {
    item.net(board).unwrap_or(0)
}

/// `TEARDROP_MANAGER::pairClearance`: the clearance that the source track owes `item` on `layer`, less the DRC epsilon.
fn pair_clearance(
    cache: &mut HashMap<(u32, ItemId, PcbLayerId), i32>,
    engine: &DrcEngine,
    expr: &ExprBoard,
    source: u32,
    item: ItemId,
    layer: PcbLayerId,
) -> i32 {
    *cache.entry((source, item, layer)).or_insert_with(|| {
        let constraint = engine.eval_rules(expr, DrcConstraintType::Clearance, Some(ItemId::Track(source)), Some(item), layer);
        let clearance = if constraint.value.has_min() { constraint.value.min() } else { 0 };
        0.max(clearance - expr.drc_epsilon())
    })
}

/// The children that `RunOnChildren( RECURSE )` gives for a table: its cells.
fn table_cells(table: &Table, cell: impl Fn(u32) -> ItemId) -> Vec<ItemId> {
    (0..table.cells.len() as u32).map(cell).collect()
}

impl TeardropManager<'_> {
    /// `TEARDROP_MANAGER::BuildTrackCaches`.
    pub(super) fn build_track_caches(&mut self, board: &Board) {
        let expr = self.expr(board);
        for (index, item) in board.tracks.iter().enumerate() {
            if let BoardTrack::Track(track) = item {
                self.tracks_rtree.insert(&expr, ItemId::Track(index as u32), track.layer, 0, false);
                self.track_lookup_list.entry(idx_from_lay_net(track.layer, track.net)).or_default().push(index as u32);
            }
        }
        self.put_back(expr);
    }

    /// `TEARDROP_MANAGER::ensureCopperIndex`: every copper item, and of the zones only the teardrops.
    pub(super) fn ensure_copper_index(&mut self, expr: &ExprBoard) {
        if self.copper_rtree.is_some() {
            return;
        }
        let board = expr.board;
        let mut tree = DrcRtree::new();
        let mut index_copper = |item: ItemId| {
            match item {
                ItemId::Group(_) | ItemId::FpGroup { .. } | ItemId::FpZone { .. } => return,
                ItemId::Zone(zone) if !board.zones[zone as usize].is_teardrop_area() => return,
                _ => {}
            }
            for layer in item.layer_set(board).cu_stack() {
                tree.insert(expr, item, layer, 0, false);
            }
        };
        for index in 0..board.tracks.len() as u32 {
            index_copper(ItemId::Track(index));
        }
        for index in 0..board.zones.len() as u32 {
            index_copper(ItemId::Zone(index));
        }
        for (index, drawing) in board.drawings.iter().enumerate() {
            let table = index as u32;
            index_copper(ItemId::Drawing(table));
            if let Drawing::Table(t) = drawing {
                table_cells(t, |cell| ItemId::TableCell { table, cell }).into_iter().for_each(&mut index_copper);
            }
        }
        for (f, fp) in board.footprints.iter().enumerate() {
            let footprint = f as u32;
            (0..fp.fields.len() as u32).for_each(|field| index_copper(ItemId::Field { footprint, field }));
            (0..fp.pads.len() as u32).for_each(|pad| index_copper(ItemId::Pad { footprint, pad }));
            (0..fp.points.len() as u32).for_each(|point| index_copper(ItemId::FpPoint { footprint, point }));
            for (d, drawing) in fp.drawings.iter().enumerate() {
                let table = d as u32;
                index_copper(ItemId::FpDrawing { footprint, drawing: table });
                if let Drawing::Table(t) = drawing {
                    table_cells(t, |cell| ItemId::FpTableCell { footprint, table, cell }).into_iter().for_each(&mut index_copper);
                }
            }
        }
        self.copper_rtree = Some(tree);
    }

    /// `TEARDROP_MANAGER::zoneConnections`: per filled island of the zone on `layer`, what the island reaches.
    fn zone_connections(&mut self, zone: u32, layer: PcbLayerId) -> &Vec<BTreeSet<ItemRef>> {
        let connectivity = self.connectivity;
        self.zone_connection_cache.entry((zone, layer)).or_insert_with(|| connectivity.zone_island_connections(ItemRef::Zone(zone), layer))
    }

    /// `TEARDROP_MANAGER::areItemsInSameZone`: one island of a zone with the track's net reaches both items.
    pub(super) fn are_items_in_same_zone(&mut self, board: &Board, pad_or_via: ItemRef, index: u32, track: &Track) -> bool {
        let layer = track.layer;
        for (z, zone) in board.zones.iter().enumerate() {
            if zone.is_teardrop_area() || !zone.layers.contains(layer) || zone.net != track.net || !zone.fills.contains_key(&layer) {
                continue;
            }
            let track_ref = ItemRef::Track(index);
            if self.zone_connections(z as u32, layer).iter().any(|island| island.contains(&pad_or_via) && island.contains(&track_ref)) {
                return true;
            }
        }
        false
    }

    /// `TEARDROP_MANAGER::collidesWithOtherNets`. `track` is a stub or the source track; with the anchor it is exempt.
    fn collides_with_other_nets(&mut self, expr: &ExprBoard, points: &[V2], source: u32, other: ItemId, track: &TdTrack) -> bool {
        if points.len() < 3 {
            return false;
        }
        let mut teardrop = super::outline_of(points);
        teardrop.simplify();
        if teardrop.outline_count() == 0 {
            return false;
        }
        teardrop.cache_triangulation(false, false);
        self.ensure_copper_index(expr);
        let board = expr.board;
        let source_track = track_at(board, source);
        let (layer, netcode) = (source_track.layer, source_track.net);
        let exempt: Vec<ItemId> = [Some(other), Some(ItemId::Track(source)), track.index.map(ItemId::Track)].into_iter().flatten().collect();
        let anchor_shapes: Vec<Shape> = if netcode <= 0 {
            let mut shapes = vec![expr.effective_shape(other, layer), expr.effective_shape(ItemId::Track(source), layer)];
            shapes.push(match track.index {
                Some(index) => expr.effective_shape(ItemId::Track(index), layer),
                None => track.track.effective_shape(layer, board),
            });
            shapes
        } else {
            Vec::new()
        };
        let mut touches_anchor: HashMap<ItemId, bool> = HashMap::new();
        let mut is_same_conductor = |item: ItemId| -> bool {
            let item_net = copper_netcode(board, item);
            if netcode > 0 {
                return item_net == netcode;
            }
            item_net <= 0
                && *touches_anchor.entry(item).or_insert_with(|| {
                    let shape = expr.effective_shape(item, layer);
                    anchor_shapes.iter().any(|anchor| Shape::as_ref(anchor).collide(&Shape::as_ref(&shape), 0, None, None))
                })
        };
        let (copper, cache, engine) = (self.copper_rtree.as_ref().expect("the copper index is built"), &mut self.pair_clearance_cache, self.engine);
        copper.check_colliding_resolved(ShapeRef::PolySet(&teardrop), layer, self.max_clearance, |item| {
            if exempt.contains(&item) || is_same_conductor(item) {
                return None;
            }
            Some(pair_clearance(cache, engine, expr, source, item, layer))
        })
    }

    /// `TEARDROP_MANAGER::computeFittedTeardropPolygon`: the requested shape, else the widest shape between the track
    /// width and the requested width that clears the copper of other nets, by bisection.
    pub(super) fn compute_fitted_teardrop_polygon(
        &mut self,
        expr: &ExprBoard,
        params: &Teardrop,
        track: &TdTrack,
        source: u32,
        other: ItemId,
        other_pos: V2,
    ) -> Option<Vec<V2>> {
        let points = self.compute_teardrop_polygon(expr.board, params, track, source, other, other_pos)?;
        if !self.collides_with_other_nets(expr, &points, source, other, track) {
            return Some(points);
        }
        let layer = track.track.layer;
        let preferred = ki_round(get_width(expr.board, other, layer) as f64 * params.best_width_ratio);
        let mut hi = if params.max_width > 0 { params.max_width.min(preferred) } else { preferred };
        let mut lo = track.track.width;
        if lo >= hi {
            return None;
        }
        let mut params = *params;
        let mut try_width = |manager: &mut Self, width: i32| -> Option<Vec<V2>> {
            params.max_width = width;
            let candidate = manager.compute_teardrop_polygon(expr.board, &params, track, source, other, other_pos)?;
            (!manager.collides_with_other_nets(expr, &candidate, source, other, track)).then_some(candidate)
        };
        let mut fitted = try_width(self, lo)?;
        for _ in 0..4 {
            if hi - lo <= 1 {
                break;
            }
            let mid = lo + (hi - lo) / 2;
            match try_width(self, mid) {
                Some(candidate) => {
                    fitted = candidate;
                    lo = mid;
                }
                None => hi = mid,
            }
        }
        (!fitted.is_empty()).then_some(fitted)
    }

    /// `TEARDROP_MANAGER::findTouchingTrack`: the track other than `track_ref` and `source` with an end at `end_point`;
    /// at a Y junction the longest. Gives the track and the end it touches with.
    pub(super) fn find_touching_track(&self, board: &Board, track_ref: &TdTrack, source: u32, end_point: V2) -> Option<(u32, u32)> {
        let layer = track_ref.track.layer;
        let ref_shape = track_ref.track.effective_shape(layer, board);
        let mut colliding: BTreeSet<ItemId> = BTreeSet::new();
        let mut candidate: Option<(u32, u32)> = None;
        let mut matches = 0;
        for entry in self.tracks_rtree.overlapping(layer, &track_ref.track.bounding_box(board)) {
            let ItemId::Track(index) = entry.parent else { continue };
            if Some(index) == track_ref.index || index == source || colliding.contains(&entry.parent) {
                continue;
            }
            if !Shape::as_ref(&ref_shape).collide(&entry.shape(), 0, None, None) {
                continue;
            }
            colliding.insert(entry.parent);
            let current = track_at(board, index);
            let found = is_point_on_ends(current, end_point, self.tolerance);
            if found == 0 {
                continue;
            }
            matches += 1;
            if let Some((previous, _)) = candidate.filter(|_| matches > 1) {
                if track_length(track_at(board, previous)) >= track_length(current) {
                    continue;
                }
            }
            candidate = Some((index, found));
        }
        candidate
    }
}

/// `TEARDROP_MANAGER::computeChordThroughShape`: the length of the copper span of `other` that the track's extended
/// centre line crosses at `inside_point`; `i32::MAX` for an arc, a degenerate track, or no crossing.
pub(super) fn compute_chord_through_shape(board: &Board, max_error: i32, track: &Track, other: ItemId, layer: PcbLayerId, inside_point: V2) -> i32 {
    if track.is_arc() {
        return i32::MAX;
    }
    let delta = V2D::from(track.end - track.start);
    let len = delta.euclidean_norm();
    if len == 0.0 {
        return i32::MAX;
    }
    let mut shapebuffer = anchor_polygon(board, other, position_of(board, other), layer, max_error);
    let dir = delta / len;
    let mid = (track.start + track.end) / 2.0;
    let reach = ki_round(shapebuffer.bbox(0).diagonal() as f64 + len);
    let offset = V2::new(ki_round(dir.x * reach as f64), ki_round(dir.y * reach as f64));
    let (ext_start, ext_end) = (mid - offset, mid + offset);
    let seg = Seg::new(ext_start, ext_end);
    let mut pts: Vec<Intersection> = Vec::new();
    for ii in 0..shapebuffer.outline_count() {
        let outline = shapebuffer.outline_mut(ii);
        outline.set_closed(true);
        outline.intersect_seg(&seg, &mut pts);
        for jj in 0..shapebuffer.hole_count(ii) {
            let hole = shapebuffer.hole_mut(ii, jj);
            hole.set_closed(true);
            hole.intersect_seg(&seg, &mut pts);
        }
    }
    if pts.len() < 2 {
        return i32::MAX;
    }
    let dir_as_int = V2::new(dir.x as i32, dir.y as i32);
    let mut proj: Vec<f64> = pts.iter().map(|hit| (hit.p - ext_start).dot(dir_as_int) as f64).collect();
    proj.sort_by(f64::total_cmp);
    let inside_proj = (V2D::from(inside_point) - V2D::from(ext_start)).dot(dir);
    for pair in proj.windows(2) {
        let sum = pair[0] + pair[1];
        let span_mid = ext_start + V2::new(ki_round(dir.x * sum / 2.0), ki_round(dir.y * sum / 2.0));
        if !shapebuffer.contains(span_mid, -1, 0, false) {
            continue;
        }
        if inside_proj >= pair[0] && inside_proj <= pair[1] {
            return ki_round(pair[1] - pair[0]);
        }
    }
    i32::MAX
}
