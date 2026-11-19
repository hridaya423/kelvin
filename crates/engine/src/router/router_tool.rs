// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (ROUTER_TOOL: getStartLayer, prepareInteractive,
// finishInteractive, switchLayerOnViaPlacement, updateSizesAfterRouterEvent, handleLayerSwitch, onViaCommand,
// CustomTrackWidthDialog, onTrackViaSizeChanged, and the events of MainLoop and performRouting) and
// pcbnew/router/pns_tool_base.cpp (TOOL_BASE: Reset, updateStartItem, updateEndItem), without the event loop: each
// public method of `RouterTool` is one event of an interactive route.

use std::path::Path;

use crate::geom::direction45::CornerMode;
use crate::geom::seg::Seg;
use crate::geom::vector2d::V2D;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::libeval::drc_rule::DrcConstraintType;
use crate::pcb::board::Board;
use crate::pcb::layer::{Lset, PcbLayerId, B_CU, F_CU};
use crate::pcb::track::ViaType as BoardViaType;
use crate::project::project_file::ProjectFile;

use super::pns_router::{DM_ANY, DM_FREE_ANGLE, RouterState};
use super::pns_item::{BoardItemRef, ItemId, ItemKey, ItemRef, NetHandle, ANY_T, ARC_T, SEGMENT_T, VIA_T};
use super::pns_itemset::ItemSet;
use super::pns_kicad_iface::{net_code, BoardChange, KicadIface, KicadIfaceError, Preview, SizeChoice, ToolItem};
use super::pns_layerset::PnsLayerRange;
use super::pns_router::{Router, RouterIface};
use super::pns_routing_settings::PnsMode;
use super::pns_segment::Segment;
use super::pns_tool_base::{pick_single_item, snap_to_item, ToolBase};
use super::pns_via::ViaType;

/// Why a route did not reach its end, or why a router event was refused: the router's reason, the point where the
/// trace stops, and the board item that blocks it when one does.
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

/// A layer event of `handleLayerSwitch`: `layerNext`, `layerPrev`, `layerToggle`, a direct switch to a copper layer
/// (`layerDirectSwitchActions`), or a via command (`ACT_PlaceThroughVia` and the others) with its type and, for the
/// commands that ask, the chosen layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerEvent {
    Next,
    Prev,
    Toggle,
    Direct(PcbLayerId),
    Via { via_type: ViaType, select_layer: Option<PcbLayerId> },
}

/// What a caller sees of the tool after an event: whether a route is in progress, the active layer, and the start
/// and end of the head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolStatus {
    pub routing: bool,
    pub active_layer: PcbLayerId,
    pub start: V2,
    pub end: V2,
}

struct ToolState {
    start_item: Option<ItemId>,
    start_snap: V2,
    end_item: Option<ItemId>,
    end_snap: V2,
    mouse: V2,
    active_layer: PcbLayerId,
    original_active_layer: PcbLayerId,
    start_with_via: bool,
    route_layer_top: PcbLayerId,
    route_layer_bottom: PcbLayerId,
    /// `TOOL_BASE::highlightNets`: the nets that the editor highlights while the tool routes or drags.
    highlight: Vec<NetHandle>,
}

/// The interactive router of one board: KiCad's `ROUTER_TOOL` with its `PNS_KICAD_IFACE` and `ROUTER`, over a copy
/// of the board taken when the tool was made. KiCad syncs the world again after each change of the board
/// (`TA_MODEL_CHANGE`, `TA_UNDO_REDO_POST`); the owner of a tool makes a new one instead.
pub struct RouterTool {
    base: ToolBase,
    state: ToolState,
}

impl RouterTool {
    /// `TOOL_BASE::Reset`: a new interface and router over a copy of `board`, with a synced world. `size_choice`
    /// carries the board editor's size choice over from an earlier tool; without it the project's defaults apply.
    pub fn new(
        board: &Board,
        project: Option<&ProjectFile>,
        rules_path: Option<&Path>,
        use_connected_track_width: bool,
        size_choice: Option<SizeChoice>,
    ) -> Result<RouterTool, KicadIfaceError> {
        let base = ToolBase::new(board, project, rules_path, |board, rules| {
            let iface = KicadIface::new(board, rules, project, use_connected_track_width)?;
            if let Some(choice) = size_choice {
                *iface.size_choice() = choice;
            }
            Ok(iface)
        })?;
        let state = ToolState {
            start_item: None,
            start_snap: V2::default(),
            end_item: None,
            end_snap: V2::default(),
            mouse: V2::default(),
            active_layer: F_CU,
            original_active_layer: F_CU,
            start_with_via: false,
            route_layer_top: F_CU,
            route_layer_bottom: B_CU,
            highlight: Vec::new(),
        };
        Ok(RouterTool { base, state })
    }

    fn with<R: Send>(&mut self, f: impl for<'a> FnOnce(&'a KicadIface<'a>, &mut Router<'a>, &mut ToolState) -> R) -> R {
        let state = &mut self.state;
        self.base.with(|iface, router| f(iface, router, state))
    }

    fn iface(&self) -> &KicadIface<'_> {
        self.base.iface()
    }

    /// `ROUTER::SetMode` for single tracks with the routing mode (`ChangeRouterMode`).
    pub fn set_mode(&mut self, mode: PnsMode) {
        self.with(|_, router, _| router.settings_mut().set_mode(mode));
    }

    /// The board net codes that the editor highlights now (`highlightNets`): the net of the item a route or drag
    /// started on, until it ends.
    pub fn highlight(&self) -> Vec<i32> {
        self.state.highlight.iter().map(|net| net_code(*net)).collect()
    }

    /// The board editor's size choice, to keep for the next tool.
    pub fn size_choice(&self) -> SizeChoice {
        self.iface().size_choice().clone()
    }

    /// What the router displays: the head and the items that the move shoves, and the board items it hides.
    pub fn preview(&self) -> Preview {
        self.iface().preview()
    }

    pub fn routing_in_progress(&mut self) -> bool {
        self.with(|_, router, _| router.routing_in_progress())
    }

    pub fn status(&mut self) -> ToolStatus {
        self.with(|_, router, state| {
            let routing = router.routing_in_progress();
            let (start, end) = match router.placer() {
                Some(placer) if routing => (placer.current_start(), placer.current_end()),
                _ => (state.start_snap, state.end_snap),
            };
            ToolStatus { routing, active_layer: state.active_layer, start, end }
        })
    }

    /// The board changes of the routes that were committed since the last call, oldest first.
    pub fn take_changes(&self) -> Vec<BoardChange> {
        self.iface().take_commits().into_iter().flatten().collect()
    }

    /// `PCB_ACTIONS::layerChanged` while no route is in progress: the active layer of the next route.
    pub fn set_active_layer(&mut self, layer: PcbLayerId) {
        self.with(|_, _, state| state.active_layer = layer);
    }

    /// A click with the routing tool: `updateStartItem`, then `performRouting` up to its event loop. `net`, when it
    /// is not null, limits the start item to that net.
    pub fn start(&mut self, at: V2, net: NetHandle) -> Result<(), RouteFailure> {
        self.with(|iface, router, state| {
            state.mouse = at;
            let top_layer = iface.get_pns_layer_from_board_layer(state.active_layer.0);
            state.start_item = pick_single_item(router, at, net, -1, top_layer, false, &[]);
            state.start_snap = snap_to_item(router, state.start_item, at);
            let start_with_via = std::mem::take(&mut state.start_with_via);
            prepare_interactive(iface, router, state, at)?;

            let via_target_layer = iface.get_pns_layer_from_board_layer(state.original_active_layer.0);
            let start_reaches_via_target =
                state.start_item.is_some_and(|id| router.get_world().item(id).layers().overlaps_layer(via_target_layer));
            if start_with_via && !start_reaches_via_target {
                handle_layer_switch(iface, router, state, LayerEvent::Via { via_type: ViaType::Through, select_layer: None }, true)?;
            }
            Ok(())
        })
    }

    /// `ROUTER_TOOL::InlineDrag` up to its event loop, for the track segments, arcs and vias named by `items`: the
    /// router starts dragging at the point of the dragged items that is nearest `at`, snapped to that item. The
    /// motion, the end and the cancel are those of a route (`move_to`, `fix_drag`, `cancel`).
    pub fn start_drag(&mut self, at: V2, items: &[Kiid], free_angle: bool) -> Result<(), RouteFailure> {
        self.with(|iface, router, state| {
            let mut to_drag = ItemSet::new();
            for uuid in items {
                for id in router.get_world().find_items_by_uuid(super::pns_node::World::ROOT, *uuid) {
                    if router.get_world().item(id).of_kind(SEGMENT_T | VIA_T | ARC_T) {
                        to_drag.add(id);
                    }
                }
            }
            if to_drag.empty() {
                return Err(RouteFailure::new("Nothing to drag.", at));
            }

            let layer = iface.get_pns_layer_from_board_layer(state.active_layer.0);
            let closest = to_drag
                .items
                .iter()
                .filter_map(|entry| {
                    let item = entry.get(router.get_world());
                    item.shape(layer).map(|shape| (shape.squared_distance(at, false), entry.stored()))
                })
                .min_by_key(|(distance, _)| *distance)
                .and_then(|(_, id)| id);
            let mut start = at;
            state.start_item = closest;
            if closest.is_some() {
                start = snap_to_item(router, closest, at);
            }

            state.mouse = at;
            let mode = if free_angle { DM_ANY | DM_FREE_ANGLE } else { DM_ANY };
            if !router.start_dragging_set(start, to_drag, mode) {
                state.start_item = None;
                return Err(RouteFailure::new(router.failure_reason(), start));
            }
            state.highlight = closest.map(|id| router.get_world().item(id).net()).filter(|net| !net.is_null()).into_iter().collect();
            router.move_to(start, None);
            Ok(())
        })
    }

    /// The release of a drag, or a click: `FixRoute` at the end point, then the tool commits what the drag made. When
    /// the dragged track violates the rules the router refuses it, unless `force_commit` (a Ctrl click) says so;
    /// the result is whether it was committed.
    pub fn fix_drag(&mut self, at: V2, force_commit: bool) -> bool {
        let fixed = self.with(|iface, router, state| {
            if !router.routing_in_progress() {
                return false;
            }
            state.mouse = at;
            update_end_item(iface, router, state);
            router.fix_route(state.end_snap, state.end_item, false, force_commit)
        });
        self.commit_and_finish();
        fixed
    }

    /// A mouse motion while routing: `updateEndItem` and `ROUTER::Move`.
    pub fn move_to(&mut self, to: V2) {
        self.with(|iface, router, state| {
            if !router.routing_in_progress() {
                return;
            }
            state.mouse = to;
            update_end_item(iface, router, state);
            router.move_to(state.end_snap, state.end_item);
        });
    }

    /// A click while routing: the route is fixed up to `at`. Returns true when the route ends there; the tool then
    /// commits it, as `performRouting` does after its loop.
    pub fn fix(&mut self, at: V2) -> bool {
        let finished = self.with(|iface, router, state| {
            if !router.routing_in_progress() {
                return false;
            }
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
        self.with(|_, router, state| {
            if router.routing_in_progress() {
                router.fix_route(state.end_snap, state.end_item, true, false);
            }
        });
        self.commit_and_finish();
    }

    /// The escape key: the tool commits what is fixed and drops the head, as `performRouting` does after its loop.
    pub fn cancel(&mut self) {
        self.commit_and_finish();
    }

    /// `routerAttemptFinish`: the head follows the ratsnest line to the nearest unrouted item of its net. When the
    /// route reaches it, the tool commits it and returns true; else the head stays, and the result is the point it
    /// reached, where KiCad warps the mouse.
    pub fn attempt_finish(&mut self) -> Result<bool, RouteFailure> {
        let finished = self.with(|_, router, _| {
            if !router.routing_in_progress() {
                return Ok(false);
            }
            if router.finish() {
                return Ok(true);
            }
            let end = router.placer().map_or(V2::default(), |placer| placer.current_end());
            Err(RouteFailure::new(router.failure_reason(), end))
        })?;
        if finished {
            self.commit_and_finish();
        }
        Ok(finished)
    }

    /// `routerContinueFromEnd`: the fixed part is committed, and a new route starts at the nearest unrouted item of
    /// the net and runs back to where the head ended.
    pub fn continue_from_end(&mut self) -> Result<(), RouteFailure> {
        self.with(|iface, router, state| {
            if !router.routing_in_progress() {
                return Ok(());
            }
            match router.continue_from_end() {
                Some(start_item) => {
                    state.start_item = Some(start_item);
                    state.active_layer = PcbLayerId(iface.get_board_layer_from_pns_layer(router.get_current_layer()));
                    state.start_snap = router.placer().map_or(state.start_snap, |placer| placer.current_start());
                    update_end_item(iface, router, state);
                    Ok(())
                }
                None => Err(RouteFailure::new(router.failure_reason(), state.end_snap)),
            }
        })
    }

    fn commit_and_finish(&mut self) {
        self.with(|_, router, state| {
            router.commit_routing();
            router.stop_routing();
            state.start_item = None;
            state.end_item = None;
            state.highlight.clear();
            state.active_layer = state.original_active_layer;
        });
    }

    /// `routerUndoLastSegment`: the last fixed segment becomes head again. Returns the point the head now starts from,
    /// where KiCad warps the mouse.
    pub fn undo_segment(&mut self) -> Option<V2> {
        self.with(|iface, router, state| {
            if !router.routing_in_progress() {
                return None;
            }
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
            if !router.routing_in_progress() {
                return;
            }
            router.flip_posture();
            update_end_item(iface, router, state);
            router.move_to(state.end_snap, state.end_item);
        });
    }

    /// `handlePnSCornerModeChange`: `None` is `ACT_SwitchCornerModeToNext`.
    pub fn set_corner_mode(&mut self, mode: Option<CornerMode>) {
        self.with(|iface, router, state| {
            let next = match mode {
                Some(mode) => mode,
                None => match router.settings().get_corner_mode() {
                    CornerMode::Mitered45 => CornerMode::Rounded45,
                    CornerMode::Rounded45 => CornerMode::Mitered90,
                    CornerMode::Mitered90 => CornerMode::Rounded90,
                    CornerMode::Rounded90 => CornerMode::Mitered45,
                },
            };
            router.settings_mut().set_corner_mode(next);
            if router.routing_in_progress() {
                update_end_item(iface, router, state);
                router.move_to(state.end_snap, state.end_item);
            }
        });
    }

    /// `onLayerCommand` and `onViaCommand` while routing. Without a route in progress a via command arms a via at
    /// the start of the next route and toggles the active layer, and a layer command sets the active layer, as
    /// `MainLoop` does.
    pub fn layer_event(&mut self, event: LayerEvent) -> Result<(), RouteFailure> {
        self.with(|iface, router, state| {
            if !router.routing_in_progress() {
                idle_layer_event(iface, state, event);
                return Ok(());
            }
            match event {
                LayerEvent::Via { .. } if router.is_placing_via() => {
                    router.toggle_via_placement();
                    state.active_layer = PcbLayerId(iface.get_board_layer_from_pns_layer(router.get_current_layer()));
                    update_end_item(iface, router, state);
                    router.move_to(state.end_snap, state.end_item);
                    Ok(())
                }
                LayerEvent::Via { .. } => handle_layer_switch(iface, router, state, event, true),
                _ => handle_layer_switch(iface, router, state, event, false),
            }
        })
    }

    /// A change of the board editor's size choice (the size menu of the routing tool, `CustomTrackWidthDialog`),
    /// then `onTrackViaSizeChanged`: a route in progress takes the new sizes at once.
    pub fn change_sizes(&mut self, change: impl FnOnce(&mut SizeChoice)) {
        self.with(|iface, router, state| {
            change(&mut iface.size_choice());
            on_track_via_size_changed(iface, router, state);
        });
    }

    /// `TrackWidthInc`, `TrackWidthDec`, `ViaSizeInc` and `ViaSizeDec` with the routing tool active: steps the width or
    /// via size choice, then `onTrackViaSizeChanged`.
    pub fn step_sizes(&mut self, via: bool, forward: bool) -> String {
        self.with(|iface, router, state| {
            let routing_track = router.get_state() == RouterState::RouteTrack;
            if via {
                iface.size_choice().step_via_size(forward);
            } else {
                iface.size_choice().step_track_width(forward, routing_track);
            }
            on_track_via_size_changed(iface, router, state);
            iface.size_choice().describe()
        })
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

    /// After `start`: a mouse motion to `to` and a click there. The route counts only when its head reaches `to` and
    /// the fix there ends it; then the tool commits it. On failure nothing is committed and the route stops.
    pub fn route_to(&mut self, to: V2) -> Result<(), RouteFailure> {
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
            state.highlight.clear();
            state.active_layer = state.original_active_layer;
        });
    }
}

/// The layer and via events of `MainLoop` while no route is in progress.
fn idle_layer_event(iface: &KicadIface<'_>, state: &mut ToolState, event: LayerEvent) {
    let enabled = Lset::all_cu_mask(iface.board().copper_layer_count);
    let toggled = |state: &ToolState| {
        if state.active_layer == state.route_layer_top { state.route_layer_bottom } else { state.route_layer_top }
    };
    match event {
        LayerEvent::Direct(layer) if enabled.contains(layer) => state.active_layer = layer,
        LayerEvent::Direct(_) => {}
        LayerEvent::Toggle => state.active_layer = toggled(state),
        LayerEvent::Next | LayerEvent::Prev => {
            if let Some(layer) = cycled_layer(enabled, state.active_layer, event == LayerEvent::Next) {
                state.active_layer = layer;
            }
        }
        LayerEvent::Via { .. } => {
            state.start_with_via = true;
            state.active_layer = toggled(state);
        }
    }
}

/// `layerNext` and `layerPrev` in the copper UI order; every layer is visible.
fn cycled_layer(enabled: Lset, current: PcbLayerId, next: bool) -> Option<PcbLayerId> {
    let layers = enabled.ui_order();
    if layers.len() < 2 {
        return None;
    }
    let index = layers.iter().position(|&layer| layer == current).unwrap_or(0);
    let target = if next { (index + 1) % layers.len() } else { (index + layers.len() - 1) % layers.len() };
    Some(layers[target])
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
    iface.size_choice().temp_override_track_width = false;
    let start_item = state.start_item.map(|id| router.get_world().item(id));
    iface.import_sizes(router.get_world(), &mut sizes, start_item, V2D::from(start_position));
    sizes.add_layer_pair(
        iface.get_pns_layer_from_board_layer(state.route_layer_top.0),
        iface.get_pns_layer_from_board_layer(state.route_layer_bottom.0),
    );
    router.update_sizes(&sizes);

    if let Some(net) = state.start_item.map(|id| router.get_world().item(id).net()).filter(|net| !net.is_null()) {
        state.highlight = vec![net];
    }

    if !router.start_routing(state.start_snap, state.start_item, pns_layer) {
        let failure = RouteFailure::new(router.failure_reason(), state.start_snap);
        state.active_layer = state.original_active_layer;
        state.highlight.clear();
        return Err(failure);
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

/// `ROUTER_TOOL::onTrackViaSizeChanged`.
fn on_track_via_size_changed(iface: &KicadIface<'_>, router: &mut Router<'_>, state: &mut ToolState) {
    let mut sizes = router.sizes().clone();
    if !router.get_current_nets().is_empty() {
        let start_item = state.start_item.map(|id| router.get_world().item(id));
        iface.import_sizes(router.get_world(), &mut sizes, start_item, V2D::default());
    }
    router.update_sizes(&sizes);
    if router.routing_in_progress() {
        update_end_item(iface, router, state);
        router.move_to(state.end_snap, state.end_item);
    }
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
    let track_a = ToolItem::Track { layer: target, net: nets.first().map_or(-1, |n| net_code(*n)), pos };
    let (use_net_class_track, use_net_class_diff_pair) = {
        let choice = iface.size_choice();
        (choice.use_net_class_track(), choice.use_net_class_diff_pair())
    };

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

    if nets.len() >= 2 && (use_net_class_diff_pair || !sizes.track_width_is_explicit) {
        let track_b = ToolItem::Track { layer: target, net: net_code(nets[1]), pos };
        let constraint = rules.eval_tool(DrcConstraintType::TrackWidth, track_a, Some(track_b), target);
        if !constraint.is_null() {
            let width = sizes.diff_pair_width;
            if use_net_class_diff_pair || width < bds.track_min_width || width < constraint.value.min() || width > constraint.value.max() {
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
            if use_net_class_diff_pair || gap < bds.min_clearance || gap < constraint.value.min() || gap > constraint.value.max() {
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

fn board_via_type(via_type: ViaType) -> BoardViaType {
    match via_type {
        ViaType::Blind => BoardViaType::Blind,
        ViaType::Buried => BoardViaType::Buried,
        ViaType::Microvia => BoardViaType::Micro,
        ViaType::Through | ViaType::NotDefined => BoardViaType::Through,
    }
}

/// `ROUTER_TOOL::handleLayerSwitch` while a route is in progress.
fn handle_layer_switch(
    iface: &KicadIface<'_>,
    router: &mut Router<'_>,
    state: &mut ToolState,
    event: LayerEvent,
    force_via: bool,
) -> Result<(), RouteFailure> {
    let board = iface.board();
    let enabled_layers = Lset::all_cu_mask(board.copper_layer_count);
    let mut current_layer = PcbLayerId(iface.get_board_layer_from_pns_layer(router.get_current_layer()));
    let (pair_top, pair_bottom) = (state.route_layer_top, state.route_layer_bottom);

    let mut target_layer = match event {
        LayerEvent::Next | LayerEvent::Prev => match cycled_layer(enabled_layers, current_layer, event == LayerEvent::Next) {
            Some(layer) => Some(layer),
            None => return Ok(()),
        },
        LayerEvent::Toggle => Some(if current_layer == pair_top { pair_bottom } else { pair_top }),
        LayerEvent::Direct(layer) if !enabled_layers.contains(layer) => return Ok(()),
        LayerEvent::Direct(layer) => Some(layer),
        LayerEvent::Via { .. } => None,
    };

    if let Some(target) = target_layer {
        if target == current_layer {
            return Ok(());
        }
        let pns_target = iface.get_pns_layer_from_board_layer(target.0);
        if !force_via && router.switch_layer(pns_target) {
            update_end_item(iface, router, state);
            update_sizes_after_router_event(iface, router, pns_target, state.end_snap);
            router.move_to(state.end_snap, state.end_item);
            return Ok(());
        }
    }

    let bds = iface.design_settings();
    let mut sizes = router.sizes().clone();
    let mut via_type = ViaType::Through;

    if let (None, LayerEvent::Via { via_type: event_type, select_layer }) = (target_layer, event) {
        via_type = event_type;
        if let Some(selected) = select_layer {
            if !selected.is_copper() || (via_type != ViaType::Through && selected == current_layer) {
                return Ok(());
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
                let all_copper_layers =
                    PnsLayerRange::new(iface.get_pns_layer_from_board_layer(F_CU.0), iface.get_pns_layer_from_board_layer(B_CU.0));
                let world = router.get_world();
                let item = world.item(other_end_item);
                let other_end_is_through = other_end_layers == all_copper_layers
                    || (item.has_hole() && item.hole().is_some_and(|hole| hole.layers() == all_copper_layers));
                if other_end_is_through {
                    if current_layer == pair_bottom {
                        pair_top
                    } else if current_layer == pair_top {
                        pair_bottom
                    } else {
                        pair_top
                    }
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
                return Err(RouteFailure::new("Via needs 2 different layers.", state.end_snap));
            }
            target
        }
    };

    sizes.via_diameter = bds.vias_min_size;
    sizes.via_drill = bds.min_through_drill;

    let (use_net_class_via, current_via_size, current_via_drill) = {
        let choice = iface.size_choice();
        let default = &iface.rules().net_settings().default_net_class;
        (choice.use_net_class_via(), choice.current_via_size(default), choice.current_via_drill(default))
    };
    if use_net_class_via || via_type == ViaType::Microvia {
        let net = router.get_current_nets().first().map_or(-1, |n| net_code(*n));
        let via = ToolItem::Via { via_type: board_via_type(via_type), top: current_layer, bottom: target_layer, net };
        let constraint = iface.rules().eval_tool(DrcConstraintType::ViaDiameter, via, None, current_layer);
        if !constraint.is_null() {
            sizes.via_diameter = constraint.value.opt();
        }
        let constraint = iface.rules().eval_tool(DrcConstraintType::HoleSize, via, None, current_layer);
        if !constraint.is_null() {
            sizes.via_drill = constraint.value.opt();
        }
    } else {
        sizes.via_diameter = current_via_size;
        sizes.via_drill = current_via_drill;
    }

    sizes.via_type = via_type;
    sizes.add_layer_pair(iface.get_pns_layer_from_board_layer(current_layer.0), iface.get_pns_layer_from_board_layer(target_layer.0));
    router.update_sizes(&sizes);

    if !router.is_placing_via() {
        router.toggle_via_placement();
    }
    update_end_item(iface, router, state);
    router.move_to(state.end_snap, state.end_item);
    Ok(())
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
