// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (ROUTER_TOOL::getStartLayer, prepareInteractive, and the click
// and commit steps of performRouting) and pcbnew/router/pns_tool_base.cpp (updateStartItem, updateEndItem), without
// the event loop: one route from a start point to an end point, committed when it reaches the end.

use crate::geom::seg::Seg;
use crate::geom::vector2d::V2D;
use crate::geom::V2;
use crate::pcb::layer::{PcbLayerId, B_CU, F_CU};

use super::pns_item::{BoardItemRef, ItemKey, ItemRef, NetHandle, ANY_T};
use super::pns_kicad_iface::KicadIface;
use super::pns_layerset::PnsLayerRange;
use super::pns_router::{Router, RouterIface};
use super::pns_routing_settings::PnsMode;
use super::pns_segment::Segment;
use super::pns_tool_base::{pick_single_item, snap_to_item};

/// Why a route did not reach its end: the router's reason, the point where the trace stops, and the board item
/// that blocks it when one does.
#[derive(Clone, Debug, PartialEq)]
pub struct RouteFailure {
    pub reason: String,
    pub at: V2,
    pub blocking: Option<BoardItemRef>,
}

impl RouteFailure {
    fn new(reason: impl Into<String>, at: V2) -> RouteFailure {
        RouteFailure { reason: reason.into(), at, blocking: None }
    }
}

/// `ROUTER_TOOL::getStartLayer`: the view's top layer when the start item is on it, else the item's first layer.
fn start_layer(router: &Router<'_>, start_item: Option<ItemRef<'_>>, top_layer: PcbLayerId) -> PcbLayerId {
    let iface = router.get_interface();
    match start_item {
        Some(item) if !item.layers().overlaps_layer(iface.get_pns_layer_from_board_layer(top_layer.0)) => {
            PcbLayerId(iface.get_board_layer_from_pns_layer(item.layers().start()))
        }
        _ => top_layer,
    }
}

/// Routes from `from` to `to` as a click at each point does, with `top_layer` as the active layer. `net`, when it is
/// not null, limits the start item to that net. The router must hold a synced world and the routing settings.
pub fn route_between(
    router: &mut Router<'_>,
    iface: &KicadIface<'_>,
    from: V2,
    to: V2,
    net: NetHandle,
    top_layer: PcbLayerId,
) -> Result<(), RouteFailure> {
    let top_pns_layer = iface.get_pns_layer_from_board_layer(top_layer.0);
    let start_item = pick_single_item(router, from, net, -1, top_pns_layer, false, &[]);
    let start_snap = snap_to_item(router, start_item, from);

    let pcb_layer = start_layer(router, start_item.map(|id| router.get_world().item(id)), top_layer);
    let pns_layer = iface.get_pns_layer_from_board_layer(pcb_layer.0);
    if !pcb_layer.is_copper() {
        return Err(RouteFailure::new("Tracks on Copper layers only.", start_snap));
    }

    let mut sizes = router.sizes().clone();
    iface.set_start_layer_from_pcbnew(pcb_layer);
    let start_ref = start_item.map(|id| router.get_world().item(id));
    iface.import_sizes(router.get_world(), &mut sizes, start_ref, NetHandle::NULL, V2D::from(from));
    sizes.add_layer_pair(iface.get_pns_layer_from_board_layer(F_CU.0), iface.get_pns_layer_from_board_layer(B_CU.0));
    router.update_sizes(&sizes);

    if !router.start_routing(start_snap, start_item, pns_layer) {
        return Err(RouteFailure::new(router.failure_reason(), start_snap));
    }

    let (end_item, end_snap) = update_end_item(router, to, top_pns_layer, start_item);
    router.move_to(end_snap, end_item);

    let trace = router.placer_mut().expect("a placer while routing").traces();
    let world = router.get_world();
    let line = (trace.size() > 0).then(|| trace.get(world, 0).as_line().cloned()).flatten();
    let trace_end = line.as_ref().filter(|l| l.line.point_count() > 0).map_or(start_snap, |l| l.line.clast_point());

    if trace_end != end_snap {
        let blocking = line.as_ref().and_then(|l| blocking_item(router, l.blocking_obstacle, trace_end, end_snap, l.width));
        let reason = match router.failure_reason() {
            "" => "the route does not reach its end point",
            reason => reason,
        };
        let failure = RouteFailure { reason: reason.to_string(), at: trace_end, blocking };
        router.stop_routing();
        return Err(failure);
    }

    if !router.fix_route(end_snap, end_item, false, false) {
        let failure = RouteFailure::new("the route ends on no item of its net, or collides with a pad", trace_end);
        router.stop_routing();
        return Err(failure);
    }

    router.commit_routing();
    Ok(())
}

/// `TOOL_BASE::updateEndItem` for a click at `to`: the item of the routed net there, snapped, else the point itself.
fn update_end_item(
    router: &Router<'_>,
    to: V2,
    top_layer: i32,
    start_item: Option<super::pns_item::ItemId>,
) -> (Option<super::pns_item::ItemId>, V2) {
    let nets = router.get_current_nets();
    if router.settings().mode() != PnsMode::MarkObstacles && nets.first().is_none_or(|net| net.is_null()) {
        return (None, to);
    }

    let layer = if router.is_placing_via() { -1 } else { router.get_current_layer() };
    let avoid: Vec<_> = start_item.into_iter().collect();
    let end_item = nets.iter().find_map(|net| pick_single_item(router, to, *net, layer, top_layer, false, &avoid));
    (end_item, snap_to_item(router, end_item, to))
}

/// The board item that stops the trace: the line's blocking obstacle when the router recorded one, else the first
/// item that a straight segment from the trace end to the end point would hit.
fn blocking_item(router: &Router<'_>, obstacle: Option<ItemKey>, from: V2, to: V2, width: i32) -> Option<BoardItemRef> {
    let world = router.get_world();
    if let Some(ItemKey::Stored(id)) = obstacle {
        return world.item(id).parent();
    }
    let node = router.placer().and_then(|placer| placer.current_node(false))?;
    let mut probe = Segment::new(Seg::new(from, to), router.get_current_nets().first().copied().unwrap_or(NetHandle::NULL));
    probe.set_width(width);
    probe.base.layers = PnsLayerRange::new(router.get_current_layer(), router.get_current_layer());
    match world.check_colliding(node, ItemRef::from(&probe), ANY_T)?.item {
        ItemKey::Stored(id) => world.item(id).parent(),
        _ => None,
    }
}
