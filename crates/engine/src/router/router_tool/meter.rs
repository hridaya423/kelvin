use std::collections::BTreeSet;

use crate::geom::corner_strategy::CornerStrategy;
use crate::geom::shape::{ErrorLoc, ShapeRef};
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;
use crate::pcb::layer::PcbLayerId;
use crate::router::pns_item::{ItemId, ItemRef, NetHandle, ARC_T, SEGMENT_T, SOLID_T, VIA_T};
use crate::router::pns_node::{CollisionSearchOptions, NodeId, World};
use crate::router::pns_router::{Router, RouterMode, RouterState};

use super::RouterTool;

const NEAR_MINIMUM: i32 = 600_000;
const OUTLINE_ERROR: i32 = 5_000;

#[derive(Clone, Debug, PartialEq)]
pub struct RouteNear {
    pub keep_out: Vec<Vec<V2>>,
    pub layer: PcbLayerId,
    pub gap: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RouteMeter {
    pub length: i64,
    pub skew: Option<i64>,
    pub width: i32,
    pub pair_gap: Option<i32>,
    pub layer: PcbLayerId,
    pub clearance: i32,
    pub near: Vec<RouteNear>,
    pub near_reach: i32,
}

impl RouterTool {
    pub fn meter(&mut self) -> Option<RouteMeter> {
        self.with(|_, router, _| {
            if router.get_state() != RouterState::RouteTrack || !matches!(router.mode(), RouterMode::RouteSingle | RouterMode::RouteDiffPair) {
                return None;
            }
            let pair = router.mode() == RouterMode::RouteDiffPair;
            let nets = router.get_current_nets();
            let placer = router.placer_mut()?;
            let fixed_node = placer.current_node(false)?;
            let head_node = placer.current_node(true)?;
            let heads = placer.traces();

            let sizes = router.sizes();
            let (width, pair_gap, clearance) = if pair {
                (sizes.diff_pair_width, Some(sizes.diff_pair_gap), sizes.clearance)
            } else {
                (sizes.track_width, None, sizes.clearance)
            };
            let layer = router.get_current_layer();
            let layer = PcbLayerId(router.get_interface().get_board_layer_from_pns_layer(layer).max(0));
            let world = router.get_world();
            let lengths: Vec<i64> = nets
                .iter()
                .map(|net| {
                    let head: i64 = heads
                        .items
                        .iter()
                        .map(|entry| entry.get(world))
                        .filter(|item| item.net() == *net)
                        .filter_map(|item| item.as_line().map(|line| line.line.length()))
                        .sum();
                    (fixed_length(world, fixed_node, *net) + head).max(0)
                })
                .collect();
            let (length, skew) = match lengths.as_slice() {
                [only] => (*only, None),
                [p, n] => ((p + n) / 2, Some(p - n)),
                _ => return None,
            };
            let heads: Vec<ItemRef<'_>> = heads.items.iter().map(|entry| entry.get(world)).collect();
            let near = near_obstacles(router, head_node, &heads, &nets, clearance);
            Some(RouteMeter {
                length,
                skew,
                width,
                pair_gap,
                layer,
                clearance,
                near,
                near_reach: near_reach(clearance),
            })
        })
    }
}

fn near_reach(clearance: i32) -> i32 {
    clearance.saturating_mul(2).max(NEAR_MINIMUM)
}

fn item_length(item: ItemRef<'_>) -> i64 {
    if let Some(segment) = item.as_segment() {
        i64::from(segment.seg().length())
    } else if let Some(arc) = item.as_arc() {
        arc.arc.length().round() as i64
    } else {
        0
    }
}

fn fixed_length(world: &World<'_>, node: NodeId, net: NetHandle) -> i64 {
    let (removed, added) = world.get_updated_items(node);
    let total = |ids: Vec<ItemId>| -> i64 {
        ids.into_iter()
            .map(|id| world.item(id))
            .filter(|item| item.of_kind(SEGMENT_T | ARC_T) && item.net() == net)
            .map(item_length)
            .sum()
    };
    total(added) - total(removed)
}

fn near_obstacles(router: &Router<'_>, node: NodeId, heads: &[ItemRef<'_>], routed: &[NetHandle], clearance: i32) -> Vec<RouteNear> {
    let Some(rules) = router.get_rule_resolver() else { return Vec::new() };
    let world = router.get_world();
    let iface = router.get_interface();
    let margin = near_reach(clearance);
    let mut near: Vec<(ItemId, RouteNear)> = Vec::new();
    for head in heads {
        let Some(line) = head.as_line().filter(|line| line.line.segment_count() > 0) else { continue };
        let options = CollisionSearchOptions { override_clearance: clearance + margin, ..CollisionSearchOptions::default() };
        let mut found = BTreeSet::new();
        world.query_colliding(node, *head, &mut found, &options);
        for obstacle in found {
            let Some(id) = obstacle.item.stored() else { continue };
            let item = world.item(id);
            let (id, item) = match item.parent_pad_via() {
                Some(parent) => (parent.id.unwrap_or(id), parent),
                None => (id, item),
            };
            if !item.of_kind(SEGMENT_T | ARC_T | VIA_T | SOLID_T) || item.is_virtual() || routed.contains(&item.net()) {
                continue;
            }
            let rule = rules.clearance(item, Some(*head), false).max(0);
            let layer = if item.layers().overlaps_layer(head.layer()) { head.layer() } else { item.layer() };
            let Some(shape) = item.shape(layer) else { continue };
            let reach = line.width() / 2 + rule + margin;
            let gap = (0..line.line.segment_count())
                .filter_map(|i| {
                    let mut actual = 0;
                    shape
                        .collide_seg(&line.line.csegment(i), reach, Some(&mut actual), None)
                        .then(|| actual - line.width() / 2 - rule)
                })
                .min();
            let Some(gap) = gap else { continue };
            if let Some((_, seen)) = near.iter_mut().find(|(seen, _)| *seen == id) {
                seen.gap = seen.gap.min(gap);
                continue;
            }
            let keep_out = keep_out(&shape, rule);
            if keep_out.is_empty() {
                continue;
            }
            let layer = PcbLayerId(iface.get_board_layer_from_pns_layer(layer).max(0));
            near.push((id, RouteNear { keep_out, layer, gap }));
        }
    }
    near.into_iter().map(|(_, obstacle)| obstacle).collect()
}

fn keep_out(shape: &ShapeRef<'_>, clearance: i32) -> Vec<Vec<V2>> {
    let mut polygon = ShapePolySet::new();
    shape.transform_to_polygon(&mut polygon, OUTLINE_ERROR, ErrorLoc::Outside);
    polygon.inflate(clearance, CornerStrategy::RoundAllCorners, OUTLINE_ERROR, false);
    (0..polygon.outline_count()).map(|i| polygon.coutline(i).cpoints().to_vec()).collect()
}
