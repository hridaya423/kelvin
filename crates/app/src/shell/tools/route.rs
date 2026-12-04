// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (ROUTER_TOOL::MainLoop and performRouting: a click starts a route,
// motion moves the head, a click fixes it, a double click or the finish key ends it, escape ends it with what is fixed)
// over the routing steps of the engine, and of pcbnew/router/router_preview_item.cpp (the preview of the head, its
// clearance and its vias).

use std::collections::VecDeque;

use kelvin_engine::action::grid_helper::GridHelperGrids;
use kelvin_engine::core::{Call, CommandError};
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::layer::PcbLayerId;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::router::pns_kicad_iface::{Preview, PreviewItem, PreviewShape};
use rune::{Color, Drag, El, LineCap, Mods, Phase, Shape, canvas};
use serde_json::{Value, json};

use super::super::keymap::Action;
use super::super::{BOARD, State};
use super::super::model::LayerId;
use super::grid::{self, Anchor, Snapper};
use super::{Active, editor, route_hud, screen, world};

mod autoroute;
mod scenes;
mod worker;
#[cfg(test)]
mod action_tests;
#[cfg(test)]
mod worker_tests;

pub use autoroute::{autoroute_selected, finish_by_hand, hand_over};
pub use scenes::{pair_dimensions_scene, scene, settings_scene, unrouted_pad};
pub use worker::Worker;
use crate::shell::palette::form::Creating;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Mode {
    MarkObstacles,
    Shove,
    #[default]
    Walkaround,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::MarkObstacles => "Highlight collisions",
            Mode::Shove => "Shove",
            Mode::Walkaround => "Walk around",
        }
    }

    fn of_name(name: &str) -> Mode {
        match name {
            "mark_obstacles" => Mode::MarkObstacles,
            "shove" => Mode::Shove,
            _ => Mode::Walkaround,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Mode::MarkObstacles => "mark_obstacles",
            Mode::Shove => "shove",
            Mode::Walkaround => "walkaround",
        }
    }

    fn next(self) -> Mode {
        match self {
            Mode::MarkObstacles => Mode::Shove,
            Mode::Shove => Mode::Walkaround,
            Mode::Walkaround => Mode::MarkObstacles,
        }
    }
}

#[derive(Default)]
pub struct Route {
    snapper: Snapper,
    cursor: Option<(V2, Option<Anchor>)>,
    routing: bool,
    dragging: bool,
    free_angle: bool,
    diff_pair: bool,
    moved: bool,
    prior_net: Option<i32>,
    highlighting: bool,
    start_with_via: bool,
    placing_via: bool,
    start: Option<V2>,
    queue: VecDeque<V2>,
    looping: bool,
    from_end: bool,
    autoroute: Option<Box<autoroute::AutorouteRun>>,
    original_layer: Option<LayerId>,
    preview: Preview,
    pub(super) hud: route_hud::Hud,
    corner_mode: String,
    drag_footprints: Vec<Kiid>,
    drag_origin: V2,
    dynamic_ratsnest: super::inline_drag::Lines,
    pub(super) shades: Vec<Vec<V2>>,
    pending: Option<Value>,
    sent_at: f64,
    starting: Option<(V2, std::time::Instant)>,
    warmed: Option<u64>,
}

impl Route {
    #[cfg(test)]
    pub fn dynamic_ratsnest_lines(&self) -> usize {
        self.dynamic_ratsnest.len()
    }

    pub fn drag_footprints(&self) -> &[Kiid] {
        &self.drag_footprints
    }

    pub fn routing(&self) -> bool {
        self.routing
    }

    pub fn placing_via(&self) -> bool {
        self.placing_via
    }

    pub fn start_point(&self) -> Option<V2> {
        self.start
    }

    pub fn hud_shown(&self) -> bool {
        self.routing && !self.dragging && self.hud.shown()
    }

    #[cfg(test)]
    pub fn cursor_point(&self) -> Option<V2> {
        self.cursor.map(|(cursor, _)| cursor)
    }

    pub fn dragging(&self) -> bool {
        self.dragging
    }

    pub fn free_angle(&self) -> bool {
        self.free_angle
    }

    pub fn diff_pair(&self) -> bool {
        self.diff_pair
    }

    pub fn looping(&self) -> bool {
        self.looping
    }

    pub fn from_end(&self) -> bool {
        self.from_end
    }
}

pub fn start(s: &mut State, diff_pair: bool) {
    settle_start(s);
    if !matches!(s.ui.view, super::super::View::Board) || s.engine.is_none() {
        return;
    }
    if !matches!(s.tools.active, Some(Active::Route(_))) {
        if s.tools.active.is_some() {
            return;
        }
        s.tools.select.cancel();
        s.tools.active = Some(Active::Route(Route::default()));
    }
    if route(s).is_some_and(|r| r.routing) {
        return;
    }
    if let Some(r) = route(s) {
        r.diff_pair = diff_pair;
    }
    if let Some(point) = s.ui.pointer {
        moved(s, point, Mods::default());
        begin(s);
    }
}

pub fn route_selected(s: &mut State, from_end: bool) {
    if !matches!(s.ui.view, super::super::View::Board) || s.engine.is_none() || s.tools.active.is_some() {
        return;
    }
    let mut shown = s.shown_selection();
    shown.sort_by_key(|id| s.selection_order.iter().position(|other| other == id).unwrap_or(usize::MAX));
    let items: Vec<String> = shown.iter().map(Kiid::to_string).collect();
    if items.is_empty() {
        return;
    }
    let Some(engine) = s.engine.as_ref() else { return };
    let answer = match engine.query("board.route_selected_anchors", &json!({ "items": items })) {
        Ok(answer) => answer,
        Err(error) => {
            let words = s.command_error_words("board.route_selected_anchors", &error);
            s.toast("Not done", words, false);
            return;
        }
    };
    let queue: VecDeque<V2> = answer["anchors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|anchor| Some(V2::new(i32::try_from(anchor["at"][0].as_i64()?).ok()?, i32::try_from(anchor["at"][1].as_i64()?).ok()?)))
        .collect();
    if queue.is_empty() {
        s.toast("Route Selected", "The selection has no unrouted connection.", false);
        return;
    }
    s.tools.select.cancel();
    s.set_selection(Default::default());
    s.tools.active = Some(Active::Route(Route { queue, looping: true, from_end, original_layer: Some(s.doc.active_layer), ..Route::default() }));
    advance(s);
}

fn advance(s: &mut State) {
    loop {
        let Some(r) = route(s) else { return };
        let Some(next) = r.queue.pop_front() else {
            r.looping = false;
            let run = r.autoroute.take();
            s.tools.active = None;
            if let Some(run) = run {
                autoroute::autoroute_continue(s, *run);
            }
            return;
        };
        let (original, from_end) = (r.original_layer, r.from_end);
        let cursor = editor(s).mirror(s, next);
        if let Some(r) = route(s) {
            r.cursor = Some((cursor, None));
        }
        if let Some(layer) = original {
            s.doc.active_layer = layer;
        }
        begin(s);
        if route(s).is_some_and(|r| r.routing) {
            if from_end {
                step(s, "route.continue_from_end", json!({}));
            }
            return;
        }
    }
}

pub fn cancel_current_item(s: &mut State) {
    if route(s).is_some_and(|r| r.looping && r.routing) {
        step(s, "route.cancel", json!({}));
    }
}

pub fn routable(s: &State, ids: &[Kiid]) -> bool {
    let Some(board) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, b)| b) else { return false };
    let items: Vec<&BoardTrack> = ids.iter().filter_map(|id| board.tracks.iter().find(|t| t.uuid() == *id)).collect();
    if items.is_empty() || items.len() != ids.len() {
        return false;
    }
    items.len() == 1 || items.iter().all(|item| matches!(item, BoardTrack::Track(track) if track.mid.is_none()))
}

fn only_footprints(s: &State, ids: &[Kiid]) -> bool {
    let Some(board) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, b)| b) else { return false };
    !ids.is_empty() && ids.iter().all(|id| board.footprints.iter().any(|footprint| footprint.uuid == *id))
}

fn break_target(s: &State) -> Option<Kiid> {
    let board = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, b)| b)?;
    let plain = |id: Kiid| matches!(board.tracks.iter().find(|t| t.uuid() == id), Some(BoardTrack::Track(_)));
    let ids: Vec<Kiid> = s.selected.iter().copied().collect();
    match ids[..] {
        [id] if plain(id) => Some(id),
        [] => s.ui.pointer.and_then(|point| super::meander::track_at(s, editor(s).mirror(s, world(s, point)))).filter(|id| plain(*id)),
        _ => None,
    }
}

pub fn steppable(s: &State) -> Option<Vec<Kiid>> {
    if s.ui.view != super::super::View::Board || s.tools.active.is_some() {
        return None;
    }
    let board = s.engine.as_ref()?.design().board.as_ref().map(|(_, board)| &**board)?;
    let selection = s.shown_selection();
    (!selection.is_empty() && selection.iter().all(|id| board.tracks.iter().any(|track| track.uuid() == *id))).then_some(selection)
}

fn step_selection(s: &mut State, a: Action) {
    let Some(selection) = steppable(s) else { return };
    let (what, direction) = match a {
        Action::RouteWidthNext => ("track_width", "up"),
        Action::RouteWidthPrev => ("track_width", "down"),
        Action::RouteViaSizeNext => ("via_size", "up"),
        _ => ("via_size", "down"),
    };
    s.engine_call(Call { command: "board.step_sizes".into(), args: json!({ "selection": selection.iter().map(Kiid::to_string).collect::<Vec<_>>(), "what": what, "direction": direction }) });
}

pub fn breakable(s: &State) -> bool {
    break_target(s).is_some()
}

pub fn break_track(s: &mut State) {
    let Some(point) = s.ui.pointer else { return };
    if !matches!(s.ui.view, super::super::View::Board) || s.engine.is_none() || s.tools.active.is_some() {
        return;
    }
    let Some(id) = break_target(s) else { return };
    if track_locked(s, id) {
        super::break_card::ask(s, id, point);
        return;
    }
    break_at(s, id, point);
}

fn track_locked(s: &State, id: Kiid) -> bool {
    let board = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, b)| b);
    board.is_some_and(|board| board.tracks.iter().any(|t| t.uuid() == id && matches!(t, BoardTrack::Track(t) if t.locked)))
}

pub fn first_long_track(s: &State) -> Option<Kiid> {
    let board = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, b)| b)?;
    board.tracks.iter().find_map(|t| match t {
        BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 8_000_000 => Some(t.uuid),
        _ => None,
    })
}

pub fn break_at(s: &mut State, id: Kiid, point: [f32; 2]) {
    s.tools.select.cancel();
    s.tools.active = Some(Active::Route(Route::default()));
    moved(s, point, Mods::default());
    let cursor = route(s).and_then(|r| r.cursor).map(|(cursor, _)| cursor);
    if let Some(cursor) = cursor {
        step(s, "route.break_track", json!({ "at": self::at(s, cursor), "item": id.to_string() }));
    }
    s.tools.active = None;
}

pub fn drag(s: &mut State, point: [f32; 2], free_angle: bool) -> bool {
    if !matches!(s.ui.view, super::super::View::Board) || s.engine.is_none() || s.tools.active.is_some() {
        return false;
    }
    let hover = s.shown_selection().is_empty();
    if hover {
        super::select::select_point_trimmed(s, point, super::select::Modifiers::default(), super::edit::drag_candidate, super::inline_drag::neighboring_segment);
        if s.tools.select.clarify.is_some() {
            return false;
        }
    }
    let ids: Vec<Kiid> = s.selected.iter().copied().collect();
    let shown = s.shown_selection();
    let ids = if only_footprints(s, &shown) && !routable(s, &ids) { shown } else { ids };
    let started = (routable(s, &ids) || only_footprints(s, &ids)) && {
        s.tools.select.cancel();
        s.tools.active = Some(Active::Route(Route { dragging: true, free_angle, ..Route::default() }));
        moved(s, point, Mods::default());
        let at = route(s).and_then(|r| r.cursor).map(|(cursor, _)| cursor);
        let layer = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone());
        match (at, layer) {
            (Some(at), Some(layer)) => {
                let items: Vec<String> = ids.iter().map(Kiid::to_string).collect();
                let mode = s.tools.router_mode.name();
                let footprints = if only_footprints(s, &ids) { ids.clone() } else { Vec::new() };
                let warp = s.ui.common.input_warp_mouse_on_move;
                let anchor = footprints.first().filter(|_| warp && footprints.len() == 1).and_then(|id| s.engine.as_ref()?.design().pcb().footprints.iter().find(|f| f.uuid == *id)).map(|f| f.pos);
                if let Some(r) = route(s) {
                    r.drag_footprints = footprints;
                    r.drag_origin = anchor.unwrap_or(at);
                }
                step(s, "route.drag", json!({ "at": self::at(s, at), "items": items, "layer": layer, "free_angle": free_angle, "mode": mode, "warp_cursor": warp }))
            }
            _ => false,
        }
    };
    if !started {
        if matches!(s.tools.active, Some(Active::Route(_))) {
            s.tools.active = None;
        }
        if hover {
            s.set_selection(Default::default());
        }
        return false;
    }
    if let Some(r) = route(s) {
        r.moved = false;
    }
    super::inline_drag::sync_block(s);
    true
}

pub fn open_settings(s: &mut State) {
    let Some(current) = s.engine.as_mut().and_then(|engine| engine.route_settings().ok()) else { return };
    let creating = Creating { command: "route.set_settings", base: json!({}), layer: PcbLayerId(0), net: 0, flat: true };
    crate::dialogs::open_new(s, &crate::dialogs::pcb::ROUTER_SETTINGS, creating);
    if let Some(form) = s.palette.form.as_mut() {
        crate::dialogs::pcb::fill_router_settings(form, &current);
    }
    crate::shell::palette::form::check(s);
}

pub fn settings_settled(s: &mut State, command: &str, settings: Value) {
    if let Some(mode) = settings["mode"].as_str() {
        s.tools.router_mode = Mode::of_name(mode);
    }
    if route(s).is_some_and(|r| r.routing) {
        step(s, command, settings);
    } else if let Some(Err(error)) = s.engine.as_mut().map(|engine| engine.route_step(command, &settings)) {
        let words = s.command_error_words(command, &error);
        s.toast("Router settings", words, false);
    }
}

pub fn open_pair_dimensions(s: &mut State) {
    let Some(sizes) = s.engine.as_ref().map(|engine| engine.route_sizes().custom_diff_pair) else { return };
    let creating = Creating { command: "route.set_sizes", base: crate::dialogs::pcb::pair_dimensions_base(), layer: PcbLayerId(0), net: 0, flat: true };
    crate::dialogs::open_new(s, &crate::dialogs::pcb::PAIR_DIMENSIONS, creating);
    if let Some(form) = s.palette.form.as_mut() {
        crate::dialogs::pcb::fill_pair_dimensions(form, sizes.width, sizes.gap, sizes.via_gap);
    }
    crate::shell::palette::form::check(s);
}

pub fn action(s: &mut State, a: Action) -> bool {
    settle_start(s);
    if a == Action::RouteAutoWidth {
        if let Err(error) = session_step(s, "route.set_sizes", json!({ "choice": "auto_toggle" }), "Track and via sizes") {
            let words = s.command_error_words("route.set_sizes", &error);
            s.toast("Track and via sizes", words, false);
        }
        return true;
    }
    if matches!(a, Action::RouteWidthNext | Action::RouteWidthPrev | Action::RouteViaSizeNext | Action::RouteViaSizePrev) && s.tools.active.is_none() {
        step_selection(s, a);
        return true;
    }
    let routing = route(s).is_some_and(|r| r.routing);
    let (name, args) = match a {
        Action::RouteSingleTrack | Action::RouteDiffPair => {
            start(s, a == Action::RouteDiffPair);
            return true;
        }
        Action::DragTrack45 | Action::DragTrackFree => {
            if let Some(point) = s.ui.pointer {
                drag(s, point, a == Action::DragTrackFree);
            }
            return true;
        }
        Action::BreakTrack => {
            break_track(s);
            return true;
        }
        Action::RouteAutoroute => {
            autoroute_selected(s);
            return true;
        }
        Action::RouteSelected | Action::RouteSelectedFromEnd => {
            route_selected(s, a == Action::RouteSelectedFromEnd);
            return true;
        }
        Action::RouteCancelItem => {
            cancel_current_item(s);
            return true;
        }
        Action::RouteSettings => {
            open_settings(s);
            return true;
        }
        Action::RoutePairDimensions => {
            open_pair_dimensions(s);
            return true;
        }
        Action::RoutePlaceVia if !routing => {
            if let Some(r) = route(s) {
                r.start_with_via = true;
            }
            s.run(Action::LayerToggle);
            return true;
        }
        Action::RoutePlaceVia => ("route.place_via", json!({ "type": "through" })),
        Action::RoutePlaceBlindVia => ("route.place_via", json!({ "type": "blind" })),
        Action::RoutePlaceMicroVia => ("route.place_via", json!({ "type": "micro" })),
        Action::RouteSwitchPosture => ("route.flip_posture", json!({})),
        Action::RouteCornerNext => ("route.corner_mode", json!({ "mode": "next" })),
        Action::RouteCorner45 => ("route.corner_mode", json!({ "mode": "mitered_45" })),
        Action::RouteCorner90 => ("route.corner_mode", json!({ "mode": "mitered_90" })),
        Action::RouteCornerArc45 => ("route.corner_mode", json!({ "mode": "rounded_45" })),
        Action::RouteCornerArc90 => ("route.corner_mode", json!({ "mode": "rounded_90" })),
        Action::RouteUndoSegment => ("route.undo_segment", json!({})),
        Action::RouteAttemptFinish => ("route.attempt_finish", json!({})),
        Action::RouteContinueFromEnd => ("route.continue_from_end", json!({})),
        Action::RouteFinish => ("route.finish", json!({})),
        Action::RouteCustomSize => {
            super::size_card::open(s);
            return true;
        }
        Action::RouteSelectLayerVia | Action::RouteSelectLayerBlindVia | Action::RouteSelectLayerMicroVia => {
            super::via_card::open(s, match a {
                Action::RouteSelectLayerVia => "through",
                Action::RouteSelectLayerBlindVia => "blind",
                _ => "micro",
            });
            return true;
        }
        Action::RouteLayerPair => {
            super::pair_card::open(s);
            s.tools.sizes = None;
            return true;
        }
        Action::RouteLayerPairCycle => {
            super::pair_card::cycle(s);
            return true;
        }
        Action::RouteWidthNext => ("route.set_sizes", json!({ "choice": "track_width_next" })),
        Action::RouteWidthPrev => ("route.set_sizes", json!({ "choice": "track_width_prev" })),
        Action::RouteViaSizeNext => ("route.set_sizes", json!({ "choice": "via_size_next" })),
        Action::RouteViaSizePrev => ("route.set_sizes", json!({ "choice": "via_size_prev" })),
        Action::RouteModeShove | Action::RouteModeWalkaround | Action::RouteModeHighlight | Action::RouteModeCycle => {
            let mode = match a {
                Action::RouteModeShove => Mode::Shove,
                Action::RouteModeWalkaround => Mode::Walkaround,
                Action::RouteModeHighlight => Mode::MarkObstacles,
                _ => s.tools.router_mode.next(),
            };
            s.tools.router_mode = mode;
            if !routing {
                return true;
            }
            ("route.set_mode", json!({ "mode": mode.name() }))
        }
        Action::LayerNext if routing => ("route.switch_layer", json!({ "direction": "next" })),
        Action::LayerPrev if routing => ("route.switch_layer", json!({ "direction": "prev" })),
        Action::LayerTop if routing => ("route.switch_layer", json!({ "layer": "F.Cu" })),
        Action::LayerBottom if routing => ("route.switch_layer", json!({ "layer": "B.Cu" })),
        Action::LayerToggle if routing => ("route.switch_layer", json!({ "direction": "toggle" })),
        _ => return false,
    };
    if route(s).is_some() {
        step(s, name, args);
    }
    true
}

pub fn corner_mode(s: &State) -> Option<String> {
    match &s.tools.active {
        Some(Active::Route(r)) if !r.corner_mode.is_empty() => Some(r.corner_mode.clone()),
        Some(Active::Route(_)) => Some("mitered_45".to_owned()),
        _ => None,
    }
}

pub fn head_end(s: &State) -> Option<V2> {
    match &s.tools.active {
        Some(Active::Route(r)) if r.routing => r.cursor.map(|(cursor, _)| cursor),
        _ => None,
    }
}

pub fn routing_now(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Route(r)) if r.routing)
}

pub fn place_via_on(s: &mut State, via_type: &str, layer: &str) {
    step(s, "route.place_via", json!({ "type": via_type, "layer": layer }));
}

pub fn session_step(s: &mut State, name: &str, args: Value, title: &str) -> Result<(), CommandError> {
    run_pending_move(s);
    let engine = s.engine.as_mut().ok_or_else(|| CommandError::Refused("no board is open".to_owned()))?;
    let step = engine.route_step(name, &args)?;
    let preview = engine.route_preview().unwrap_or_default();
    if route(s).is_some_and(|r| r.routing) {
        if let Some(pcb) = s.pcb.as_mut() {
            pcb.hide(&mut s.canvases[BOARD].scene, &preview.hidden);
        }
        if let Some(r) = route(s) {
            r.preview = preview;
        }
    }
    refresh_hud(s);
    let shown_in_card = s.tools.pair_card && name == "route.set_layer_pair";
    if let Some(note) = step.note.filter(|_| !shown_in_card) {
        s.toast(title.to_owned(), note, false);
    }
    Ok(())
}

fn route(s: &mut State) -> Option<&mut Route> {
    match &mut s.tools.active {
        Some(Active::Route(r)) => Some(r),
        _ => None,
    }
}

fn at(s: &State, point: V2) -> Value {
    let p = editor(s).mirror(s, point);
    json!([p.x, p.y])
}

pub fn run_pending_move(s: &mut State) {
    settle_start(s);
    if let Some(args) = route(s).and_then(|r| r.pending.take()) {
        step(s, "route.move", args);
    }
}

fn send_move(s: &mut State, args: Value) {
    let now = s.ui.now;
    let Some(engine) = s.engine.as_mut() else { return };
    if engine.route_lent() {
        if let Some(r) = route(s) {
            r.pending = Some(args);
        }
        return;
    }
    let (Some(loan), Some(waker)) = (engine.lend_route_tool(), s.waker.clone()) else {
        step(s, "route.move", args);
        return;
    };
    s.tools.router.get_or_insert_with(|| Worker::spawn(waker)).send(loan, vec![("route.move", args)]);
    if let Some(r) = route(s) {
        r.sent_at = now;
    }
}

pub fn take_moved(s: &mut State) -> bool {
    let Some(engine) = s.engine.as_mut() else { return false };
    let Some(result) = engine.take_route_back() else { return false };
    came_back(s, result);
    true
}

fn settle_start(s: &mut State) {
    if route(s).is_none_or(|r| r.starting.is_none()) {
        return;
    }
    match s.engine.as_mut().and_then(|engine| engine.wait_route_back()) {
        Some(result) => came_back(s, result),
        None => {
            if let Some(r) = route(s) {
                r.starting = None;
            }
        }
    }
}

fn start_lent(s: &mut State, args: Value, cursor: V2) -> bool {
    if route(s).is_none_or(|r| r.dragging || r.looping) || s.loads_wait {
        return false;
    }
    let magnetic = magnetic(s);
    let (Some(engine), Some(waker)) = (s.engine.as_mut(), s.waker.clone()) else { return false };
    let Some(loan) = engine.lend_route_start() else { return false };
    s.tools.router.get_or_insert_with(|| Worker::spawn(waker)).send(loan, vec![("route.set_magnetic", magnetic), ("route.start", args)]);
    if let Some(r) = route(s) {
        r.starting = Some((cursor, std::time::Instant::now()));
    }
    true
}

fn magnetic(s: &State) -> Value {
    json!({ "pads": s.ui.pcbnew.editing_magnetic_pads != grid::NO_EFFECT, "tracks": s.ui.pcbnew.editing_magnetic_tracks != grid::NO_EFFECT })
}

pub fn keep_warm(s: &mut State) {
    let realtime = s.waker.is_some() && !s.loads_wait;
    let Some(engine) = s.engine.as_mut() else { return };
    match &mut s.tools.active {
        Some(Active::Route(r)) => {
            let revision = engine.revision();
            if realtime && !r.routing && r.starting.is_none() && !r.dragging && !r.looping && r.warmed != Some(revision) {
                engine.warm_route_tool();
                r.warmed = Some(revision);
            }
        }
        _ => engine.cool_route_tool(),
    }
}

fn came_back(s: &mut State, result: Result<kelvin_engine::core::RouteStep, CommandError>) {
    let Some(engine) = s.engine.as_mut() else { return };
    let preview = engine.route_preview().unwrap_or_default();
    let now = s.ui.now;
    if let Some((cursor, sent)) = route(s).and_then(|r| r.starting.take()) {
        eprintln!("kelvin: route start shown {:.1} ms after the input", sent.elapsed().as_secs_f64() * 1000.0);
        if shown(s, "route.start", result, preview)
            && let Some(r) = route(s)
        {
            r.start = r.routing.then_some(cursor);
        }
    } else if let Some(r) = route(s).filter(|r| r.routing) {
        eprintln!("kelvin: route move shown {:.1} ms after the pointer", (now - r.sent_at) * 1000.0);
        shown(s, "route.move", result, preview);
    } else if let Ok(applied) = result.as_ref().map(|step| &step.applied)
        && let Some(applied) = applied
    {
        s.refresh_after(&applied.diff);
    }
    if let Some(args) = route(s).and_then(|r| r.pending.take()) {
        send_move(s, args);
    }
}

fn step(s: &mut State, name: &str, args: Value) -> bool {
    settle_start(s);
    if name == "route.cancel" {
        if let Some(r) = route(s) {
            r.pending = None;
        }
    } else if name != "route.move" {
        run_pending_move(s);
    }
    let magnetic = magnetic(s);
    let Some(engine) = s.engine.as_mut() else { return false };
    if matches!(name, "route.start" | "route.drag") {
        let _ = engine.route_step("route.set_magnetic", &magnetic);
    }
    let result = engine.route_step(name, &args);
    let preview = engine.route_preview().unwrap_or_default();
    shown(s, name, result, preview)
}

fn shown(s: &mut State, name: &str, result: Result<kelvin_engine::core::RouteStep, CommandError>, preview: Preview) -> bool {
    if let Some(pcb) = s.pcb.as_mut() {
        pcb.hide(&mut s.canvases[BOARD].scene, &preview.hidden);
    }
    match result {
        Ok(step) => {
            if let Some(row) = s.doc.layers.iter().find(|l| l.name == step.layer) {
                s.doc.active_layer = row.id;
            }
            if let Some(r) = route(s) {
                r.routing = step.routing;
                r.placing_via = step.placing_via;
                r.corner_mode = step.corner_mode.to_owned();
                r.preview = preview;
            }
            highlight(s, &step.nets);
            if let Some(applied) = &step.applied {
                s.refresh_after(&applied.diff);
            }
            if let Some(note) = step.note {
                s.toast("Routing", note, false);
            }
            if !step.routing && route(s).is_some_and(|r| r.dragging) {
                s.tools.active = None;
            }
            if !step.routing && route(s).is_some_and(|r| r.looping) {
                advance(s);
            }
            refresh_hud(s);
            true
        }
        Err(error) => {
            if let Some(r) = route(s) {
                r.preview = preview;
            }
            refresh_hud(s);
            let words = s.command_error_words(name, &error);
            s.toast("Not routed", words, false);
            false
        }
    }
}

fn refresh_hud(s: &mut State) {
    let Some(r) = route(s) else { return };
    let mut hud = std::mem::take(&mut r.hud);
    hud.refresh(s);
    if let Some(r) = route(s) {
        r.hud = hud;
    }
}

fn highlight(s: &mut State, nets: &[i32]) {
    let current = s.net;
    let Some(r) = route(s) else { return };
    match nets.first().copied() {
        Some(net) => {
            if !r.highlighting {
                r.prior_net = (current == Some(net)).then_some(net);
                r.highlighting = true;
            }
            s.set_net(Some(net));
        }
        None if r.highlighting => {
            r.highlighting = false;
            let prior = r.prior_net.take();
            s.set_net(prior);
        }
        None => {}
    }
}

fn begin(s: &mut State) {
    let Some(&(cursor, _)) = route(s).and_then(|r| r.cursor.as_ref()) else { return };
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()) else { return };
    let via = route(s).is_some_and(|r| std::mem::take(&mut r.start_with_via));
    let diff_pair = route(s).is_some_and(|r| r.diff_pair);
    let mode = s.tools.router_mode.name();
    let args = json!({ "at": at(s, cursor), "layer": layer, "via": via, "mode": mode, "diff_pair": diff_pair });
    if start_lent(s, args.clone(), cursor) {
        return;
    }
    if step(s, "route.start", args)
        && let Some(r) = route(s)
    {
        r.start = r.routing.then_some(cursor);
    }
}

pub fn prime(s: &mut State, point: [f32; 2], mods: Mods) {
    if route(s).is_some_and(|r| r.routing || r.starting.is_some()) {
        return;
    }
    moved(s, point, mods);
    begin(s);
}

pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let mut snapper = route(s).map(|r| r.snapper.clone()).unwrap_or_default();
    let kind = if route(s).is_some_and(|r| r.placing_via) { GridHelperGrids::Vias } else { GridHelperGrids::Wires };
    let (cursor, anchor) = grid::best_snap_on(s, world(s, point), mods, &mut snapper, &|_| true, kind);
    let Some(r) = route(s) else { return false };
    r.snapper = snapper;
    r.cursor = Some((cursor, anchor));
    r.moved = r.dragging;
    let (routing, lent) = (r.routing || r.starting.is_some(), !r.dragging && !r.looping);
    if routing {
        let args = json!({ "at": at(s, cursor) });
        if lent && s.waker.is_some() && !s.loads_wait {
            send_move(s, args);
        } else {
            step(s, "route.move", args);
            refresh_shades(s, cursor);
        }
    }
    true
}

fn refresh_shades(s: &mut State, cursor: V2) {
    let Some(Active::Route(r)) = &s.tools.active else { return };
    if !r.dragging || r.drag_footprints.is_empty() {
        return;
    }
    let (from, to) = (editor(s).mirror(s, r.drag_origin), editor(s).mirror(s, cursor));
    let shades = super::courtyard::shades(s, &r.drag_footprints, (i64::from(to.x) - i64::from(from.x), i64::from(to.y) - i64::from(from.y)), false);
    let ratsnest = super::inline_drag::lines(s);
    let Some(Active::Route(r)) = &mut s.tools.active else { return };
    r.shades = shades;
    r.dynamic_ratsnest = ratsnest;
}

pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    match d.phase {
        Phase::Down => {}
        Phase::Move => {
            moved(s, [d.x, d.y], mods);
        }
        Phase::Up if d.cancelled() => {}
        Phase::Up => {
            moved(s, [d.x, d.y], mods);
            settle_start(s);
            let Some(r) = route(s) else { return };
            let Some(&(cursor, _)) = r.cursor.as_ref() else { return };
            if r.dragging {
                if r.moved {
                    step(s, "route.drag_fix", json!({ "at": at(s, cursor), "commit_anyway": mods.ctrl }));
                }
            } else if !r.routing {
                begin(s);
            } else if d.clicks >= 2 {
                step(s, "route.finish", json!({}));
            } else {
                step(s, "route.fix", json!({ "at": at(s, cursor) }));
            }
        }
    }
}

pub fn cancel(s: &mut State) {
    settle_start(s);
    if let Some(r) = route(s).filter(|r| r.looping) {
        r.queue.clear();
        r.autoroute = None;
        r.looping = false;
        if r.routing {
            step(s, "route.cancel", json!({}));
        }
        s.tools.active = None;
        return;
    }
    if route(s).is_some_and(|r| r.routing) {
        step(s, "route.cancel", json!({}));
        if route(s).is_some_and(|r| r.dragging) {
            s.tools.active = None;
        }
    } else {
        s.tools.active = None;
    }
}

fn color(s: &State, item: &PreviewItem, alpha: f32) -> Color {
    if item.collision {
        return s.theme.c.warning;
    }
    let c = match item.shape {
        PreviewShape::Via { .. } => s.theme.c.ink_muted,
        PreviewShape::Chain { .. } | PreviewShape::Solid { .. } => s.layer_color(LayerId(item.layer.0 as u8)),
    };
    Color { a: alpha, ..c }
}

fn circle(center: [f32; 2], radius: f32) -> Vec<[f32; 2]> {
    (0..32)
        .map(|k| {
            let a = k as f32 / 32.0 * std::f32::consts::TAU;
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        })
        .collect()
}

pub fn overlay(s: &State, r: &Route) -> Vec<El> {
    let c = &s.theme.c;
    let scale = super::canvas(s).points_per_nm as f32;
    let to_screen = |p: V2| screen(s, editor(s).mirror(s, p));
    let mut out = super::courtyard::overlay(s, &r.shades);
    out.extend(super::inline_drag::overlay(s, &r.dynamic_ratsnest));
    out.extend(grid::guides(s, &r.snapper));
    if let Some((_, Some(anchor))) = r.cursor {
        out.push(grid::marker(s, anchor));
    }
    if let Some(start) = r.start.filter(|_| r.routing && !r.dragging) {
        out.push(super::draw_marks::start_mark(s, to_screen(start)));
    }
    let routing = r.routing && !r.dragging;
    if routing {
        out.extend(route_hud::halos(s, &r.hud));
    }
    for (k, item) in r.preview.items.iter().enumerate() {
        let shows_clearance = item.clearance > 0;
        match &item.shape {
            PreviewShape::Chain { points, width } => {
                let points: Vec<[f32; 2]> = points.iter().map(|&p| to_screen(p)).collect();
                let mut shape = Shape::new();
                if shows_clearance {
                    shape = shape.stroke(points.clone(), (*width + 2 * item.clearance) as f32 * scale, color(s, item, 0.2));
                }
                shape = shape.stroke_with(points, false, (*width as f32 * scale).max(1.0), LineCap::Round, color(s, item, 0.8));
                out.push(canvas(shape).key(format!("route{k}")).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
            }
            PreviewShape::Solid { outlines } => {
                let mut shape = Shape::new();
                for outline in outlines {
                    shape = shape.fill(outline.iter().map(|&p| to_screen(p)).collect::<Vec<_>>(), color(s, item, 0.8));
                }
                out.push(canvas(shape).key(format!("route{k}")).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
            }
            PreviewShape::Via { center, diameter, drill } => {
                let p = to_screen(*center);
                let mut shape = Shape::new();
                if shows_clearance {
                    shape = shape.fill(circle(p, (*diameter / 2 + item.clearance) as f32 * scale), color(s, item, 0.2));
                }
                shape = shape.fill(circle(p, *diameter as f32 / 2.0 * scale), color(s, item, 0.8));
                shape = shape.fill(circle(p, *drill as f32 / 2.0 * scale), c.ground);
                out.push(canvas(shape).key(format!("route{k}")).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
            }
        }
    }
    if let Some((cursor, _)) = r.cursor.filter(|_| routing) {
        out.extend(route_hud::card(s, &r.hud, cursor, &r.preview.items));
    }
    out
}

#[cfg(test)]
mod settings_tests;
