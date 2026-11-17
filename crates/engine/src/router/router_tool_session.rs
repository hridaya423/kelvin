// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (ROUTER_TOOL: getStartLayer, prepareInteractive,
// finishInteractive, switchLayerOnViaPlacement, updateSizesAfterRouterEvent, handleLayerSwitch, onViaCommand, and the
// events of performRouting) and pcbnew/router/pns_tool_base.cpp (TOOL_BASE: Reset, updateStartItem, updateEndItem),
// without the event loop: each public method of `RouterTool` is one event of an interactive route.

use std::path::Path;

use self_cell::self_cell;

use crate::geom::seg::Seg;
use crate::geom::vector2d::V2D;
use crate::geom::V2;
use crate::libeval::drc_rule::DrcConstraintType;
use crate::pcb::board::Board;
use crate::pcb::layer::{Lset, PcbLayerId, B_CU, F_CU};
use crate::project::project_file::ProjectFile;

use super::pns_item::{BoardItemRef, ItemId, ItemKey, ItemRef, NetHandle, ANY_T};
use super::pns_kicad_iface::{net_code, BoardChange, BoardRules, KicadIface, KicadIfaceError, ToolItem};
use super::pns_layerset::PnsLayerRange;
use super::pns_router::{Router, RouterIface, RouterState};
use super::pns_routing_settings::PnsMode;
use super::pns_segment::Segment;
use super::pns_tool_base::{pick_single_item, snap_to_item};
use super::pns_via::ViaType;

struct SessionBoard {
    board: Board,
    rules: BoardRules,
}

self_cell!(
    struct IfaceCell {
        owner: SessionBoard,
        #[covariant]
        dependent: KicadIface,
    }
);

self_cell!(
    struct RouterCell {
        owner: IfaceCell,
        #[not_covariant]
        dependent: Router,
    }
);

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

/// A layer event of `handleLayerSwitch`: a direct switch to a copper layer (`layerDirectSwitchActions`), or a via
/// command (`ACT_PlaceThroughVia` and the others) with its type and, for the commands that ask, the chosen layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerEvent {
    Direct(PcbLayerId),
    Via { via_type: ViaType, select_layer: Option<PcbLayerId> },
}

struct ToolState {
    start_item: Option<ItemId>,
    start_snap: V2,
    end_item: Option<ItemId>,
    end_snap: V2,
    mouse: V2,
    active_layer: PcbLayerId,
    original_active_layer: PcbLayerId,
}

/// The interactive router of one board: KiCad's `ROUTER_TOOL` with its `PNS_KICAD_IFACE` and `ROUTER`, over a copy
/// of the board taken when the tool was made.
pub struct RouterTool {
    cell: RouterCell,
    state: ToolState,
}

impl RouterTool {
    /// `TOOL_BASE::Reset`: a new interface and router over a copy of `board`, with a synced world.
    pub fn new(
        board: &Board,
        project: Option<&ProjectFile>,
        rules_path: Option<&Path>,
        use_connected_track_width: bool,
    ) -> Result<RouterTool, KicadIfaceError> {
        let owner = SessionBoard { board: board.clone(), rules: BoardRules::new(board, project, rules_path) };
        let iface = IfaceCell::try_new(owner, |owner| KicadIface::new(&owner.board, &owner.rules, project, use_connected_track_width))?;
        let mut cell = RouterCell::new(iface, |iface| Router::new(iface.borrow_dependent()));
        cell.with_dependent_mut(|_, router| router.sync_world());
        let state = ToolState {
            start_item: None,
            start_snap: V2::default(),
            end_item: None,
            end_snap: V2::default(),
            mouse: V2::default(),
            active_layer: F_CU,
            original_active_layer: F_CU,
        };
        Ok(RouterTool { cell, state })
    }

    fn with<R>(&mut self, f: impl for<'a> FnOnce(&'a KicadIface<'a>, &mut Router<'a>, &mut ToolState) -> R) -> R {
        let state = &mut self.state;
        self.cell.with_dependent_mut(|cell, router| f(cell.borrow_dependent(), router, state))
    }

    pub fn set_mode(&mut self, mode: PnsMode) {
        self.with(|_, router, _| router.settings_mut().set_mode(mode));
    }

    /// See `KicadIface::set_custom_track_width`.
    pub fn set_custom_track_width(&self, width: Option<i32>) {
        self.cell.borrow_owner().borrow_dependent().set_custom_track_width(width);
    }

    pub fn routing_in_progress(&mut self) -> bool {
        self.with(|_, router, _| router.routing_in_progress())
    }

    /// The board changes of the routes that were committed since the last call, oldest first.
    pub fn take_changes(&self) -> Vec<BoardChange> {
        self.cell.borrow_owner().borrow_dependent().take_commits().into_iter().flatten().collect()
    }

    /// A click with the routing tool on `layer` as the active layer: `updateStartItem`, then `performRouting` up to
    /// its event loop. `net`, when it is not null, limits the start item to that net.
    pub fn start(&mut self, at: V2, net: NetHandle, layer: PcbLayerId) -> Result<(), RouteFailure> {
        self.with(|iface, router, state| {
            state.active_layer = layer;
            state.mouse = at;
            let top_layer = iface.get_pns_layer_from_board_layer(layer.0);
            state.start_item = pick_single_item(router, at, net, -1, top_layer, false, &[]);
            state.start_snap = snap_to_item(router, state.start_item, at);
            prepare_interactive(iface, router, state, at)
        })
    }

    /// A mouse motion while routing: `updateEndItem` and `ROUTER::Move`.
    pub fn move_to(&mut self, to: V2) {
        self.with(|iface, router, state| {
            state.mouse = to;
            update_end_item(iface, router, state);
            router.move_to(state.end_snap, state.end_item);
        });
    }

    /// A click while routing: the route is fixed up to `at`. Returns true when the route ends there; the tool then
    /// commits it, as `performRouting` does after its loop.
    pub fn fix(&mut self, at: V2) -> bool {
        let finished = self.with(|iface, router, state| {
            state.mouse = at;
            update_end_item(iface, router, state);
            let need_layer_switch = router.is_placing_via();
            if router.fix_route(state.end_snap, state.end_item, false, false) {
                return true;
            }
            if need_layer_switch {
                switch_layer_on_via_placement(iface, router, state);
            } else {
                update_sizes_after_router_event(iface, router, router.get_current_layer(), state.end_snap);
            }
            state.active_layer = PcbLayerId(iface.get_board_layer_from_pns_layer(router.get_current_layer()));
            update_end_item(iface, router, state);
            router.move_to(state.end_snap, state.end_item);
            state.start_item = None;
            false
        });
        if finished {
            self.commit_and_finish();
        }
        finished
    }

    /// `finishInteractive` or a double click: the route ends at the last mouse position, and the tool commits it.
    pub fn finish(&mut self) {
        self.with(|_, router, state| router.fix_route(state.end_snap, state.end_item, true, false));
        self.commit_and_finish();
    }

    /// The escape key: the tool commits what is fixed and drops the head, as `performRouting` does after its loop.
    pub fn cancel(&mut self) {
        self.commit_and_finish();
    }

    fn commit_and_finish(&mut self) {
        self.with(|_, router, state| {
            router.commit_routing();
            router.stop_routing();
            state.start_item = None;
            state.end_item = None;
            state.active_layer = state.original_active_layer;
        });
    }

    /// `routerUndoLastSegment`: the last fixed segment becomes head again. Returns the point the head now starts from,
    /// where KiCad warps the mouse.
    pub fn undo_segment(&mut self) -> Option<V2> {
        self.with(|iface, router, state| {
            let last = router.undo_last_segment();
            if let Some(last) = last {
                state.mouse = last;
            }
            update_end_item(iface, router, state);
            router.move_to(state.end_snap, state.end_item);
            last
        })
    }

    /// `ACT_SwitchPosture`.
    pub fn flip_posture(&mut self) {
        self.with(|iface, router, state| {
            router.flip_posture();
            update_end_item(iface, router, state);
            router.move_to(state.end_snap, state.end_item);
        });
    }

    /// `onLayerCommand` and `onViaCommand`.
    pub fn layer_event(&mut self, event: LayerEvent) {
        self.with(|iface, router, state| match event {
            LayerEvent::Via { .. } if router.is_placing_via() => {
                router.toggle_via_placement();
                state.active_layer = PcbLayerId(iface.get_board_layer_from_pns_layer(router.get_current_layer()));
                update_end_item(iface, router, state);
                router.move_to(state.end_snap, state.end_item);
            }
            LayerEvent::Via { .. } => handle_layer_switch(iface, router, state, event, true),
            LayerEvent::Direct(_) => handle_layer_switch(iface, router, state, event, false),
        });
    }

    /// The head as it would be fixed now: whether it reaches the last end point and, if not, where it stops and what
    /// blocks it.
    pub fn head_failure(&mut self) -> Option<RouteFailure> {
        self.with(|_, router, state| {
            let trace = router.placer_mut()?.traces();
            let world = router.get_world();
            let line = (trace.size() > 0).then(|| trace.get(world, 0).as_line().cloned()).flatten();
            let trace_end = line.as_ref().filter(|l| l.line.point_count() > 0).map_or(state.start_snap, |l| l.line.clast_point());
            if trace_end == state.end_snap {
                return None;
            }
            let blocking = line.as_ref().and_then(|l| blocking_item(router, l.blocking_obstacle, trace_end, state.end_snap, l.width));
            let reason = match router.failure_reason() {
                "" => "the route does not reach its end point",
                reason => reason,
            };
            Some(RouteFailure { reason: reason.to_string(), at: trace_end, blocking })
        })
    }

    /// A route from `from` to `to` as a click at each point does: the route counts only when its head reaches `to`
    /// and the fix there ends it. On failure nothing is committed.
    pub fn route_between(&mut self, from: V2, to: V2, net: NetHandle, layer: PcbLayerId) -> Result<(), RouteFailure> {
        self.start(from, net, layer)?;
        self.move_to(to);
        if let Some(failure) = self.head_failure() {
            self.abort();
            return Err(failure);
        }
        if !self.fix(to) {
            let at = self.with(|_, router, _| router.placer().map(|placer| placer.current_start()).unwrap_or(to));
            self.abort();
            return Err(RouteFailure::new("the route ends on no item of its net, or collides with a pad", at));
        }
        Ok(())
    }

    fn abort(&mut self) {
        self.with(|_, router, state| {
            router.stop_routing();
            state.start_item = None;
            state.end_item = None;
            state.active_layer = state.original_active_layer;
        });
    }
}

/// `ROUTER_TOOL::getStartLayer`: the active layer when the start item is on it, else the item's first layer.
fn start_layer(iface: &KicadIface<'_>, router: &Router<'_>, state: &ToolState) -> PcbLayerId {
    let tl = state.active_layer;
    match state.start_item {
        Some(id) => {
            let layers = router.get_world().item(id).layers();
            if layers.overlaps_layer(iface.get_pns_layer_from_board_layer(tl.0)) {
                tl
            } else {
                PcbLayerId(iface.get_board_layer_from_pns_layer(layers.start()))
            }
        }
        None => tl,
    }
}

/// `ROUTER_TOOL::prepareInteractive`.
fn prepare_interactive(iface: &KicadIface<'_>, router: &mut Router<'_>, state: &mut ToolState, start_position: V2) -> Result<(), RouteFailure> {
    let pcb_layer = start_layer(iface, router, state);
    let pns_layer = iface.get_pns_layer_from_board_layer(pcb_layer.0);
    if !pcb_layer.is_copper() {
        return Err(RouteFailure::new("Tracks on Copper layers only.", state.start_snap));
    }
    state.original_active_layer = state.active_layer;
    state.active_layer = pcb_layer;

    let mut sizes = router.sizes().clone();
    iface.set_start_layer_from_pcbnew(pcb_layer);
    let start_item = state.start_item.map(|id| router.get_world().item(id));
    iface.import_sizes(router.get_world(), &mut sizes, start_item, V2D::from(start_position));
    sizes.add_layer_pair(iface.get_pns_layer_from_board_layer(F_CU.0), iface.get_pns_layer_from_board_layer(B_CU.0));
    router.update_sizes(&sizes);

    if !router.start_routing(state.start_snap, state.start_item, pns_layer) {
        return Err(RouteFailure::new(router.failure_reason(), state.start_snap));
    }
    state.end_item = None;
    state.end_snap = state.start_snap;
    Ok(())
}

/// `TOOL_BASE::updateEndItem` with the mouse at `state.mouse`: the item of a routed net there, snapped, else the
/// point itself.
fn update_end_item(iface: &KicadIface<'_>, router: &Router<'_>, state: &mut ToolState) {
    let nets = router.get_current_nets();
    if router.settings().mode() != PnsMode::MarkObstacles && nets.first().is_none_or(|net| net.is_null()) {
        state.end_item = None;
        state.end_snap = state.mouse;
        return;
    }

    let layer = if router.is_placing_via() { -1 } else { router.get_current_layer() };
    let top_layer = iface.get_pns_layer_from_board_layer(state.active_layer.0);
    let avoid: Vec<ItemId> = state.start_item.into_iter().collect();
    let end_item = nets.iter().find_map(|net| pick_single_item(router, state.mouse, *net, layer, top_layer, false, &avoid));
    state.end_item = end_item;
    state.end_snap = snap_to_item(router, end_item, state.mouse);
}

/// `ROUTER_TOOL::switchLayerOnViaPlacement`.
fn switch_layer_on_via_placement(iface: &KicadIface<'_>, router: &mut Router<'_>, state: &mut ToolState) {
    let active_layer = iface.get_pns_layer_from_board_layer(state.active_layer.0);
    let current_layer = router.get_current_layer();
    if current_layer != active_layer {
        router.switch_layer(active_layer);
    }
    let new_layer = router.sizes().paired_layer(current_layer).unwrap_or_else(|| router.sizes().get_layer_top());
    router.switch_layer(new_layer);
    update_sizes_after_router_event(iface, router, new_layer, state.end_snap);
}

/// `ROUTER_TOOL::updateSizesAfterRouterEvent`; `target_layer` is a router layer.
fn update_sizes_after_router_event(iface: &KicadIface<'_>, router: &mut Router<'_>, target_layer: i32, pos: V2) {
    let nets = router.get_current_nets();
    let mut sizes = router.sizes().clone();
    let bds = iface.design_settings();
    let rules = iface.rules();
    let target = PcbLayerId(iface.get_board_layer_from_pns_layer(target_layer));
    let net_of = |net: NetHandle| net_code(net);
    let track_a = ToolItem::Track { layer: target, net: nets.first().map_or(-1, |n| net_of(*n)), pos };
    let use_net_class_track = iface.uses_net_class_track();

    let constraint = rules.eval_tool(DrcConstraintType::Clearance, track_a, None, target);
    if constraint.value.min() >= bds.min_clearance {
        sizes.clearance = constraint.value.min();
        sizes.clearance_source = constraint.name.clone();
    } else {
        sizes.clearance = bds.min_clearance;
        sizes.clearance_source = "board minimum clearance".to_string();
    }

    if use_net_class_track || !sizes.track_width_is_explicit {
        let constraint = rules.eval_tool(DrcConstraintType::TrackWidth, track_a, None, target);
        if !constraint.is_null() {
            let width = sizes.track_width;
            if use_net_class_track || width < bds.track_min_width || width < constraint.value.min() || width > constraint.value.max() {
                sizes.track_width = bds.track_min_width.max(constraint.value.opt());
            }
            sizes.width_source = if sizes.track_width == constraint.value.opt() {
                constraint.name.clone()
            } else if sizes.track_width == bds.track_min_width {
                "board minimum track width".to_string()
            } else {
                "existing track".to_string()
            };
        }
    }

    if nets.len() >= 2 && (use_net_class_track || !sizes.track_width_is_explicit) {
        let track_b = ToolItem::Track { layer: target, net: net_of(nets[1]), pos };
        let constraint = rules.eval_tool(DrcConstraintType::TrackWidth, track_a, Some(track_b), target);
        if !constraint.is_null() {
            let width = sizes.diff_pair_width;
            if use_net_class_track || width < bds.track_min_width || width < constraint.value.min() || width > constraint.value.max() {
                sizes.diff_pair_width = bds.track_min_width.max(constraint.value.opt());
            }
            sizes.diff_pair_width_source = if sizes.diff_pair_width == constraint.value.opt() {
                constraint.name.clone()
            } else {
                "board minimum track width".to_string()
            };
        }

        let constraint = rules.eval_tool(DrcConstraintType::DiffPairGap, track_a, Some(track_b), target);
        if !constraint.is_null() {
            let gap = sizes.diff_pair_gap;
            if use_net_class_track || gap < bds.min_clearance || gap < constraint.value.min() || gap > constraint.value.max() {
                sizes.diff_pair_gap = bds.min_clearance.max(constraint.value.opt());
            }
            sizes.diff_pair_gap_source = if sizes.diff_pair_gap == constraint.value.opt() {
                constraint.name.clone()
            } else {
                "board minimum clearance".to_string()
            };
        }
    }

    router.update_sizes(&sizes);
}

/// `ROUTER_TOOL::handleLayerSwitch` while a route is in progress; the route layer pair is F.Cu and B.Cu.
fn handle_layer_switch(iface: &KicadIface<'_>, router: &mut Router<'_>, state: &mut ToolState, event: LayerEvent, force_via: bool) {
    if router.get_state() != RouterState::RouteTrack {
        return;
    }
    let board = iface.board();
    let enabled_layers = Lset::all_cu_mask(board.copper_layer_count);
    let mut current_layer = PcbLayerId(iface.get_board_layer_from_pns_layer(router.get_current_layer()));
    let mut target_layer = None;
    let (pair_top, pair_bottom) = (F_CU, B_CU);

    if let LayerEvent::Direct(layer) = event {
        if !enabled_layers.contains(layer) {
            return;
        }
        target_layer = Some(layer);
    }

    if let Some(target) = target_layer {
        if target == current_layer {
            return;
        }
        let pns_target = iface.get_pns_layer_from_board_layer(target.0);
        if !force_via && router.switch_layer(pns_target) {
            update_end_item(iface, router, state);
            update_sizes_after_router_event(iface, router, pns_target, state.end_snap);
            router.move_to(state.end_snap, state.end_item);
            return;
        }
    }

    let bds = iface.design_settings();
    let mut sizes = router.sizes().clone();
    let mut via_type = ViaType::Through;

    if let LayerEvent::Via { via_type: event_type, select_layer } = event {
        via_type = event_type;
        if let Some(selected) = select_layer {
            if !selected.is_copper() || (via_type != ViaType::Through && selected == current_layer) {
                return;
            }
            target_layer = Some(selected);
        }
    }

    sizes.clear_layer_pairs();

    if via_type != ViaType::Through
        && matches!(target_layer, Some(target) if (target == B_CU && current_layer == F_CU) || (target == F_CU && current_layer == B_CU))
    {
        via_type = ViaType::Through;
    }

    let target_layer = match target_layer {
        Some(target) => target,
        None if via_type == ViaType::Through => match router.get_nearest_ratnest_anchor() {
            None => {
                current_layer = pair_top;
                pair_bottom
            }
            Some((_, other_end_layers, other_end_item)) => {
                let other_end_layer = PcbLayerId(iface.get_board_layer_from_pns_layer(other_end_layers.start()));
                let paired_layer = router.sizes().paired_layer(router.get_current_layer());
                let all_copper_layers = PnsLayerRange::new(
                    iface.get_pns_layer_from_board_layer(F_CU.0),
                    iface.get_pns_layer_from_board_layer(B_CU.0),
                );
                let item = router.get_world().item(other_end_item);
                let other_end_is_through = other_end_layers == all_copper_layers
                    || (item.has_hole() && item.hole().is_some_and(|hole| router.get_world().item(hole).layers() == all_copper_layers));
                if other_end_is_through {
                    if current_layer == pair_bottom { pair_top } else if current_layer == pair_top { pair_bottom } else { pair_top }
                } else if let Some(paired) = paired_layer.filter(|_| current_layer == other_end_layer) {
                    PcbLayerId(iface.get_board_layer_from_pns_layer(paired))
                } else {
                    other_end_layer
                }
            }
        },
        None => {
            let target = if current_layer == pair_top || current_layer == pair_bottom {
                current_layer = pair_top;
                pair_bottom
            } else {
                pair_top
            };
            if current_layer == target {
                return;
            }
            target
        }
    };

    sizes.via_diameter = bds.vias_min_size;
    sizes.via_drill = bds.min_through_drill;

    if iface.uses_net_class_via() || via_type == ViaType::Microvia {
        let net = router.get_current_nets().first().map_or(-1, |n| net_code(*n));
        let via = ToolItem::Via { via_type, top: current_layer, bottom: target_layer, net };
        let constraint = iface.rules().eval_tool(DrcConstraintType::ViaDiameter, via, None, current_layer);
        if !constraint.is_null() {
            sizes.via_diameter = constraint.value.opt();
        }
        let constraint = iface.rules().eval_tool(DrcConstraintType::HoleSize, via, None, current_layer);
        if !constraint.is_null() {
            sizes.via_drill = constraint.value.opt();
        }
    } else {
        sizes.via_diameter = iface.current_via_size();
        sizes.via_drill = iface.current_via_drill();
    }

    sizes.via_type = via_type;
    sizes.add_layer_pair(iface.get_pns_layer_from_board_layer(current_layer.0), iface.get_pns_layer_from_board_layer(target_layer.0));
    router.update_sizes(&sizes);

    if !router.is_placing_via() {
        router.toggle_via_placement();
    }
    update_end_item(iface, router, state);
    router.move_to(state.end_snap, state.end_item);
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
