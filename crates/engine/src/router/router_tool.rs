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
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::layer::{Lset, PcbLayerId, B_CU, EDGE_CUTS, F_CU, MARGIN};
use crate::pcb::track::ViaType as BoardViaType;
use crate::project::layer_pairs::{LayerPair, LayerPairSettings};
use crate::project::project_file::ProjectFile;

use super::pns_router::{DM_ANY, DM_FREE_ANGLE, RouterState};
use super::pns_item::{BoardItemRef, ItemId, ItemKey, ItemRef, NetHandle, ANY_T, ARC_T, MK_LOCKED, SEGMENT_T, SOLID_T, VIA_T};
use super::pns_drag_algo::DragAlgo;
use super::pns_placement_algo::Placer;
use super::pns_itemset::ItemSet;
use super::pns_link_holder::LinkHolder;
use super::pns_kicad_iface::{net_code, BoardChange, KicadIface, KicadIfaceError, Preview, SizeChoice, ToolItem};
use super::pns_layerset::PnsLayerRange;
use super::pns_router::{Router, RouterIface, RouterMode};
use super::pns_routing_settings::PnsMode;
use super::pns_segment::Segment;
use super::pns_tool_base::{pick_single_item, snap_to_item, ToolBase};
use super::pns_via::ViaType;

mod field;
mod meter;

pub use field::FieldProbe;
pub use meter::{RouteMeter, RouteNear, RouteNet};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerEvent {
    Next,
    Prev,
    Toggle,
    Direct(PcbLayerId),
    Via { via_type: ViaType, select_layer: Option<PcbLayerId> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolStatus {
    pub routing: bool,
    pub corner_mode: CornerMode,
    pub active_layer: PcbLayerId,
    pub start: V2,
    pub end: V2,
    pub placing_via: bool,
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
    layer_pairs: LayerPairSettings,
    highlight: Vec<NetHandle>,
    dragged_footprints: Vec<Kiid>,
    drag_start: V2,
    dirty: bool,
}

pub struct RouterTool {
    base: ToolBase,
    state: ToolState,
}

impl RouterTool {
    pub fn new(
        board: &Board,
        project: Option<&ProjectFile>,
        rules_path: Option<&Path>,
        use_connected_track_width: bool,
        size_choice: Option<SizeChoice>,
        layer_pairs: LayerPairSettings,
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
            dirty: false,
            start_with_via: false,
            layer_pairs,
            highlight: Vec::new(),
            dragged_footprints: Vec::new(),
            drag_start: V2::default(),
        };
        let mut tool = RouterTool { base, state };
        tool.change_settings(|settings| {
            settings.snap_to_pads = true;
            settings.snap_to_tracks = true;
        });
        Ok(tool)
    }

    fn with<R: Send>(&mut self, f: impl for<'a> FnOnce(&'a KicadIface<'a>, &mut Router<'a>, &mut ToolState) -> R) -> R {
        let state = &mut self.state;
        self.base.with(|iface, router| f(iface, router, state))
    }

    fn iface(&self) -> &KicadIface<'_> {
        self.base.iface()
    }

    pub fn set_mode(&mut self, mode: PnsMode) {
        self.with(|_, router, _| router.settings_mut().set_mode(mode));
    }

    pub fn change_settings(&mut self, change: impl FnOnce(&mut super::pns_routing_settings::RoutingSettings)) {
        self.with(|_, router, _| change(router.settings_mut()));
    }

    pub fn settings(&mut self) -> super::pns_routing_settings::RoutingSettings {
        self.with(|_, router, _| router.settings().clone())
    }

    pub fn set_diff_pair(&mut self, diff_pair: bool) {
        let mode = if diff_pair { RouterMode::RouteDiffPair } else { RouterMode::RouteSingle };
        self.with(|_, router, _| router.set_mode(mode));
    }

    pub fn highlight(&self) -> Vec<i32> {
        self.state.highlight.iter().map(|net| net_code(*net)).collect()
    }

    pub fn size_choice(&self) -> SizeChoice {
        self.iface().size_choice().clone()
    }

    pub fn layer_pairs(&self) -> LayerPairSettings {
        self.state.layer_pairs.clone()
    }

    pub fn set_layer_pairs(&mut self, pairs: &[crate::project::layer_pairs::LayerPairInfo]) {
        self.state.layer_pairs.set_layer_pairs(pairs);
    }

    pub fn set_layer_pair(&mut self, pair: LayerPair) {
        self.state.layer_pairs.set_current_layer_pair(pair);
    }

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
            ToolStatus { routing, corner_mode: router.settings().get_corner_mode(), active_layer: state.active_layer, start, end, placing_via: router.is_placing_via() }
        })
    }

    pub fn take_changes(&self) -> Vec<BoardChange> {
        self.iface().take_commits().into_iter().flatten().collect()
    }

    pub fn world_digest(&mut self) -> u64 {
        self.with(|_, router, _| router.get_world().digest(super::pns_node::World::ROOT))
    }

    pub fn discard_commits(&mut self) -> bool {
        let changes = self.take_changes();
        let mut added = Vec::new();
        for change in &changes {
            match change {
                BoardChange::Add { item, .. } => added.push(match item {
                    crate::pcb::track::BoardTrack::Track(track) => track.uuid,
                    crate::pcb::track::BoardTrack::Via(via) => via.uuid,
                }),
                _ => return false,
            }
        }
        self.with(|_, router, _| {
            let world = router.get_world_mut();
            for uuid in added {
                for id in world.find_items_by_uuid(super::pns_node::World::ROOT, uuid) {
                    world.remove(super::pns_node::World::ROOT, id);
                }
            }
        });
        true
    }

    pub fn committed(&mut self, changes: &[BoardChange]) -> bool {
        self.iface().committed(changes)
    }

    pub fn idle(&mut self) -> bool {
        !self.routing_in_progress() && !self.iface().has_commits() && !self.state.dirty
    }

    pub fn dirty(&self) -> bool {
        self.state.dirty
    }

    pub fn use_command_settings(&mut self) {
        self.change_settings(|current| *current = RouterTool::command_settings());
    }

    pub fn route_sizes(&mut self) -> (i32, i32, i32) {
        self.with(|_, router, _| {
            let sizes = router.sizes();
            (sizes.track_width, sizes.via_diameter, sizes.via_drill)
        })
    }

    pub fn via_free(&mut self, at: V2, net: NetHandle, diameter: i32, drill: i32) -> bool {
        self.with(|iface, router, _| {
            let layers = PnsLayerRange::new(iface.get_pns_layer_from_board_layer(F_CU.0), iface.get_pns_layer_from_board_layer(B_CU.0));
            let via = super::pns_via::Via::new(at, layers, diameter, drill, net, ViaType::Through);
            router.get_world().check_colliding(super::pns_node::World::ROOT, ItemRef::from(&via), ANY_T).is_none()
        })
    }

    pub fn segment_free(&mut self, from: V2, to: V2, layer: PcbLayerId, net: NetHandle, width: i32) -> bool {
        self.with(|iface, router, _| {
            let mut segment = Segment::new(Seg::new(from, to), net);
            segment.set_width(width);
            segment.base.set_layer(iface.get_pns_layer_from_board_layer(layer.0));
            router.get_world().check_colliding(super::pns_node::World::ROOT, ItemRef::from(&segment), ANY_T).is_none()
        })
    }

    pub fn hole_to_hole_min(&mut self) -> i32 {
        self.with(|iface, _, _| iface.hole_to_hole_min())
    }

    pub fn reset_sizes(&mut self) {
        self.with(|_, router, _| router.update_sizes(&super::pns_sizes_settings::SizesSettings::default()));
    }

    pub fn reset_session(&mut self, size_choice: SizeChoice, layer_pairs: LayerPairSettings, settings: super::pns_routing_settings::RoutingSettings) {
        self.reset_sizes();
        *self.iface().size_choice() = size_choice;
        self.state.layer_pairs = layer_pairs;
        self.change_settings(|current| *current = settings);
        self.set_diff_pair(false);
    }

    pub fn command_settings() -> super::pns_routing_settings::RoutingSettings {
        let mut settings = super::pns_routing_settings::RoutingSettings::default();
        settings.snap_to_pads = true;
        settings.snap_to_tracks = true;
        settings
    }

    pub fn set_active_layer(&mut self, layer: PcbLayerId) {
        self.with(|_, _, state| state.active_layer = layer);
    }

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

    pub fn start_drag(&mut self, at: V2, items: &[Kiid], free_angle: bool, warp_cursor: bool) -> Result<(), RouteFailure> {
        self.with(|iface, router, state| {
            let board = iface.board();
            let Some(first) = items.first() else {
                return Err(RouteFailure::new("Nothing to drag.", at));
            };
            let footprints: Vec<&Footprint> = items.iter().filter_map(|uuid| board.footprints.iter().find(|f| f.uuid == *uuid).map(|f| &**f)).collect();
            let first_is_footprint = footprints.first().is_some_and(|footprint| footprint.uuid == *first);
            if !first_is_footprint && !iface.knows_track(*first) {
                return Err(RouteFailure::new("Only tracks, vias and footprints can be dragged.", at));
            }
            state.dirty = true;
            for id in router.get_world().find_items_by_uuid(super::pns_node::World::ROOT, *first) {
                router.get_world_mut().base_mut(id).unmark(MK_LOCKED);
            }
            let mut to_drag = ItemSet::new();
            if !first_is_footprint {
                for uuid in items {
                    for id in router.get_world().find_items_by_uuid(super::pns_node::World::ROOT, *uuid) {
                        if router.get_world().item(id).of_kind(SEGMENT_T | VIA_T | ARC_T) {
                            to_drag.add(id);
                        }
                    }
                }
            } else {
                if footprints.len() != items.len() {
                    return Err(RouteFailure::new("Footprints can be dragged only with other footprints.", at));
                }
                for footprint in &footprints {
                    let parts = footprint
                        .pads
                        .iter()
                        .map(|pad| pad.uuid)
                        .chain(footprint.zones.iter().map(|zone| zone.uuid))
                        .chain(footprint.drawings.iter().filter(|drawing| matches!(drawing.layer(), EDGE_CUTS | MARGIN) || drawing.layer().is_copper()).map(Drawing::uuid));
                    for uuid in parts {
                        for id in router.get_world().find_items_by_uuid(super::pns_node::World::ROOT, uuid) {
                            to_drag.add(id);
                        }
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
            match footprints.as_slice() {
                [footprint] if first_is_footprint => {
                    if warp_cursor {
                        start = footprint.pos;
                    }
                }
                _ if closest.is_some() => start = snap_to_item(router, closest, at),
                _ => {}
            }

            state.mouse = at;
            let mode = if free_angle { DM_ANY | DM_FREE_ANGLE } else { DM_ANY };
            if !router.start_dragging_set(start, to_drag, mode) {
                state.start_item = None;
                return Err(RouteFailure::new(router.failure_reason(), start));
            }
            state.dragged_footprints = if first_is_footprint { footprints.iter().map(|footprint| footprint.uuid).collect() } else { Vec::new() };
            state.drag_start = start;
            state.highlight = closest.map(|id| router.get_world().item(id).net()).filter(|net| !net.is_null()).into_iter().collect();
            router.move_to(start, None);
            Ok(())
        })
    }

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

    pub fn break_track(&mut self, at: V2, item: Kiid) -> Result<bool, RouteFailure> {
        self.with(|iface, router, state| {
            let found = router
                .get_world()
                .find_items_by_uuid(super::pns_node::World::ROOT, item)
                .into_iter()
                .find(|id| router.get_world().item(*id).of_kind(SEGMENT_T | ARC_T));
            let Some(id) = found else { return Err(RouteFailure::new("Nothing to break.", at)) };
            state.start_item = Some(id);
            state.start_snap = snap_to_item(router, Some(id), at);
            router.break_segment_or_arc(id, state.start_snap);
            state.start_item = None;
            Ok(iface.has_commits())
        })
    }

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

    pub fn finish(&mut self) {
        self.with(|_, router, state| {
            if router.routing_in_progress() {
                router.fix_route(state.end_snap, state.end_item, true, false);
            }
        });
        self.commit_and_finish();
    }

    pub fn cancel(&mut self) {
        self.commit_and_finish();
    }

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
            state.dragged_footprints.clear();
            state.active_layer = state.original_active_layer;
        });
    }

    pub fn footprint_drag(&self) -> Option<(&[Kiid], V2)> {
        let state = &self.state;
        (!state.dragged_footprints.is_empty()).then(|| (state.dragged_footprints.as_slice(), state.end_snap - state.drag_start))
    }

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

    pub fn change_sizes(&mut self, change: impl FnOnce(&mut SizeChoice)) {
        self.with(|iface, router, state| {
            change(&mut iface.size_choice());
            on_track_via_size_changed(iface, router, state);
        });
    }

    pub fn step_sizes(&mut self, via: bool, forward: bool) -> String {
        self.with(|iface, router, state| {
            let routing_track = router.get_state() == RouterState::RouteTrack;
            if via {
                iface.size_choice().step_via_size(forward);
            } else if router.mode() == RouterMode::RouteDiffPair {
                iface.size_choice().step_diff_pair(forward);
            } else {
                iface.size_choice().step_track_width(forward, routing_track);
            }
            on_track_via_size_changed(iface, router, state);
            iface.size_choice().describe()
        })
    }

    pub fn pair_head_fixable(&mut self) -> bool {
        self.with(|_, router, _| matches!(router.placer(), Some(Placer::DiffPair(placer)) if placer.head_fixable()))
    }

    pub fn pair_fixed_end(&mut self) -> Option<(V2, V2)> {
        self.with(|_, router, _| match router.placer() {
            Some(Placer::DiffPair(placer)) => placer.fixed_end(),
            _ => None,
        })
    }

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

    pub fn abort(&mut self) {
        self.with(|_, router, state| {
            router.stop_routing();
            state.start_item = None;
            state.end_item = None;
            state.highlight.clear();
            state.active_layer = state.original_active_layer;
        });
    }
}

fn idle_layer_event(iface: &KicadIface<'_>, state: &mut ToolState, event: LayerEvent) {
    let enabled = Lset::all_cu_mask(iface.board().copper_layer_count);
    let toggled = |state: &ToolState| {
        let pair = state.layer_pairs.current_layer_pair();
        if state.active_layer == pair.layer_a { pair.layer_b } else { pair.layer_a }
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

fn cycled_layer(enabled: Lset, current: PcbLayerId, next: bool) -> Option<PcbLayerId> {
    let layers = enabled.ui_order();
    if layers.len() < 2 {
        return None;
    }
    let index = layers.iter().position(|&layer| layer == current).unwrap_or(0);
    let target = if next { (index + 1) % layers.len() } else { (index + layers.len() - 1) % layers.len() };
    Some(layers[target])
}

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
        iface.get_pns_layer_from_board_layer(state.layer_pairs.current_layer_pair().layer_a.0),
        iface.get_pns_layer_from_board_layer(state.layer_pairs.current_layer_pair().layer_b.0),
    );
    router.update_sizes(&sizes);

    if let Some(net) = state.start_item.map(|id| router.get_world().item(id).net()).filter(|net| !net.is_null()) {
        if router.mode() == RouterMode::RouteDiffPair {
            let coupled = router.get_rule_resolver().map_or(NetHandle::NULL, |resolver| resolver.dp_coupled_net(net));
            state.highlight = if coupled.is_null() { Vec::new() } else { vec![net, coupled] };
        } else {
            state.highlight = vec![net];
        }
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
    if check_snap(router, state, end_item) {
        state.end_item = end_item;
        state.end_snap = snap_to_item(router, end_item, state.mouse);
    } else {
        state.end_item = None;
        state.end_snap = state.mouse;
    }
}

fn check_snap(router: &Router<'_>, state: &ToolState, item: Option<ItemId>) -> bool {
    let Some(id) = item else { return false };
    if state.start_item.is_some() && router.get_state() == RouterState::DragSegment {
        if let Some(DragAlgo::Dragger(dragger)) = router.get_dragger() {
            if dragger.get_original_line().contains_link(id) {
                return false;
            }
        }
    }
    let item = router.get_world().item(id);
    if item.of_kind(VIA_T | SEGMENT_T | ARC_T) {
        router.settings().snap_to_tracks
    } else if item.of_kind(SOLID_T) {
        router.settings().snap_to_pads
    } else {
        false
    }
}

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
    let (pair_top, pair_bottom) = (state.layer_pairs.current_layer_pair().layer_a, state.layer_pairs.current_layer_pair().layer_b);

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
