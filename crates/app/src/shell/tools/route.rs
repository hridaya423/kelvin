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
use super::{Active, editor, screen, world};

mod autoroute;
mod worker;
#[cfg(test)]
mod action_tests;
#[cfg(test)]
mod worker_tests;

pub use autoroute::{autoroute_selected, finish_by_hand, hand_over};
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
    corner_mode: String,
    drag_footprints: Vec<Kiid>,
    drag_origin: V2,
    dynamic_ratsnest: super::inline_drag::Lines,
    pub(super) shades: Vec<Vec<V2>>,
    pending: Option<Value>,
    sent_at: f64,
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
        [] => s.ui.pointer.and_then(|point| super::meander::track_at(s, world(s, point))).filter(|id| plain(*id)),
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

pub fn unrouted_pad(s: &mut State) -> (Kiid, usize) {
    let track = {
        let board = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, board)| &**board).unwrap();
        board.tracks.iter().find_map(|t| match t {
            BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000 => Some(t.uuid),
            _ => None,
        })
    }
    .expect("the board has a horizontal track");
    s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [track.to_string()] }) }).unwrap();
    let design = s.engine.as_ref().unwrap().design();
    let edge = design.connectivity().unwrap().unconnected_edges().into_iter().next().expect("the deleted track left an unrouted connection");
    let board = design.board.as_ref().map(|(_, board)| &**board).unwrap();
    (board.item_uuid(edge.source), board.tracks.len())
}

pub fn scene(s: &mut State, kind: &str) {
    s.ui.view = super::super::View::Board;
    s.tools.router_mode = match kind {
        "shove" => Mode::Shove,
        "highlight" => Mode::MarkObstacles,
        _ => Mode::Walkaround,
    };
    s.tools.active = Some(Active::Route(Route { dragging: kind.starts_with("drag"), free_angle: kind == "drag-free", diff_pair: kind == "pair", ..Route::default() }));
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()) else { return };
    let mode = s.tools.router_mode.name();
    match kind {
        "idle" => {}
        "selected" => scene_selected(s),
        "autoroute" => scene_autoroute(s),
        "pair" => scene_pair(s, &layer, mode),
        "drag" | "drag-free" => scene_drag(s, kind == "drag-free", mode),
        "drag-footprint" => scene_drag_footprint(s, &layer, mode),
        _ => {
            let pairs = scene_pairs(s, kind == "highlight");
            let chosen = if kind == "shove" { pairs.iter().position(|&(a, b)| scene_shoves(s, a, b, &layer)) } else { Some(0).filter(|_| !pairs.is_empty()) };
            if let Some(&(start, head)) = chosen.and_then(|i| pairs.get(i)) {
                if step(s, "route.start", json!({ "at": [start.x, start.y], "layer": layer, "mode": mode })) {
                    step(s, "route.move", json!({ "at": [head.x, head.y] }));
                    if let Some(r) = route(s) {
                        r.cursor = Some((head, None));
                    }
                }
            }
        }
    }
}

fn scene_autoroute(s: &mut State) {
    s.tools.active = None;
    let (id, _) = unrouted_pad(s);
    let anchor = s.engine.as_ref().and_then(|engine| engine.query("board.route_selected_anchors", &json!({ "items": [id.to_string()] })).ok());
    let Some(anchor) = anchor else { return };
    let (at, other) = (anchor["anchors"][0]["at"].clone(), anchor["anchors"][0]["other"].clone());
    let net = s.engine.as_ref().and_then(|engine| {
        let design = engine.design();
        let edge = design.connectivity()?.unconnected_edges().into_iter().next()?;
        design.pcb().nets.get(edge.net as usize).cloned()
    });
    let failed = json!([{ "net": net.unwrap_or_default(), "at": at, "reason": "the track cannot reach the pad" }]);
    s.last_output = json!({ "routed": 3, "failed": failed });
    super::autoroute_card::report(s, 3, failed.as_array().map_or(&[], Vec::as_slice));
    finish_by_hand(s);
    if other.is_array() {
        step(s, "route.move", json!({ "at": other }));
    }
}

fn scene_selected(s: &mut State) {
    s.tools.active = None;
    let (id, _) = unrouted_pad(s);
    s.set_selection(std::collections::HashSet::from([id]));
    route_selected(s, false);
    let head = s.engine.as_ref().and_then(|engine| engine.query("board.route_selected_anchors", &json!({ "items": [id.to_string()] })).ok()).and_then(|answer| {
        let other = &answer["anchors"][0]["other"];
        Some([other[0].as_i64()?, other[1].as_i64()?])
    });
    if let Some(head) = head {
        step(s, "route.move", json!({ "at": head }));
    }
}

fn scene_pairs(s: &State, across: bool) -> Vec<(V2, V2)> {
    let Some(board) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, b)| b) else { return Vec::new() };
    let pads = || board.footprints.iter().flat_map(|f| f.pads.iter().map(move |p| (f.reference() == "P1", p))).filter(|(_, p)| p.net > 0);
    let squared = |a: V2, b: V2| i64::from(a.x - b.x) * i64::from(a.x - b.x) + i64::from(a.y - b.y) * i64::from(a.y - b.y);
    let mut out: Vec<(bool, i64, V2, V2)> = Vec::new();
    for (from_p1, from) in pads() {
        for (_, to) in pads() {
            let distance = squared(from.pos, to.pos);
            if (across && to.net == from.net) || (!across && (to.net != from.net || to.uuid == from.uuid)) {
                continue;
            }
            if (3_000_000i64 * 3_000_000..40_000_000i64 * 40_000_000).contains(&distance) {
                out.push((!from_p1, distance, from.pos, to.pos));
            }
        }
    }
    out.sort_by_key(|&(not_p1, distance, ..)| (not_p1, distance));
    out.into_iter().take(60).map(|(_, _, a, b)| (a, b)).collect()
}

fn scene_pair(s: &mut State, layer: &str, mode: &str) {
    let Some(start) = super::pair_fixture::add_pads(s) else { return };
    if step(s, "route.start", json!({ "at": [start.x, start.y], "layer": layer, "mode": mode, "diff_pair": true })) {
        step(s, "route.move", json!({ "at": [start.x + 14_000_000, start.y + 400_000] }));
    }
}

fn scene_shoves(s: &mut State, a: V2, b: V2, layer: &str) -> bool {
    let Some(engine) = s.engine.as_mut() else { return false };
    let started = engine.route_step("route.start", &json!({ "at": [a.x, a.y], "layer": layer, "mode": "shove" })).is_ok()
        && engine.route_step("route.move", &json!({ "at": [b.x, b.y] })).is_ok();
    let pushed = started && engine.route_preview().is_some_and(|p| !p.hidden.is_empty() && p.items.iter().any(|i| !i.head));
    let _ = engine.route_step("route.cancel", &json!({}));
    pushed
}

fn scene_drag(s: &mut State, free_angle: bool, mode: &str) {
    let Some((id, layer, at, to)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, board)| {
        board.tracks.iter().find_map(|t| match t {
            BoardTrack::Track(t) if t.mid.is_none() && V2::new(t.end.x - t.start.x, t.end.y - t.start.y).squared_euclidean_norm() > 8_000_000i64 * 8_000_000 => {
                let fraction = if free_angle { 0.0 } else { 0.5 };
                let at = V2::new(t.start.x + ((t.end.x - t.start.x) as f64 * fraction) as i32, t.start.y + ((t.end.y - t.start.y) as f64 * fraction) as i32);
                Some((t.uuid, board.layer_name(t.layer).to_string(), at, V2::new(at.x, at.y + 2_500_000)))
            }
            _ => None,
        })
    }) else {
        return;
    };
    if step(s, "route.drag", json!({ "at": [at.x, at.y], "items": [id.to_string()], "layer": layer, "free_angle": free_angle, "mode": mode })) {
        step(s, "route.move", json!({ "at": [to.x, to.y] }));
    }
}

fn scene_drag_footprint(s: &mut State, layer: &str, mode: &str) {
    let Some((id, at)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, board)| {
        board.footprints.iter().find_map(|footprint| {
            let joined = footprint.pads.iter().any(|pad| {
                board.tracks.iter().any(|t| matches!(t, BoardTrack::Track(t) if t.start == pad.pos || t.end == pad.pos))
            });
            joined.then_some((footprint.uuid, footprint.pos))
        })
    }) else {
        return;
    };
    s.set_selection(std::iter::once(id).collect());
    if step(s, "route.drag", json!({ "at": [at.x, at.y], "items": [id.to_string()], "layer": layer, "free_angle": false, "mode": mode })) {
        step(s, "route.move", json!({ "at": [at.x + 2_000_000, at.y + 1_500_000] }));
    }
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

pub fn settings_scene(s: &mut State, mode: &str) {
    s.ui.view = super::super::View::Board;
    open_settings(s);
    if let Some(form) = s.palette.form.as_mut() {
        form.choose("mode", mode);
    }
    crate::shell::palette::form::check(s);
}

pub fn pair_dimensions_scene(s: &mut State) {
    s.ui.view = super::super::View::Board;
    open_pair_dimensions(s);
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
    s.tools.router.get_or_insert_with(|| Worker::spawn(waker)).send(loan, args);
    if let Some(r) = route(s) {
        r.sent_at = now;
    }
}

pub fn take_moved(s: &mut State) -> bool {
    let Some(engine) = s.engine.as_mut() else { return false };
    let Some(result) = engine.take_route_back() else { return false };
    let preview = engine.route_preview().unwrap_or_default();
    let now = s.ui.now;
    if let Some(r) = route(s).filter(|r| r.routing) {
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
    true
}

fn step(s: &mut State, name: &str, args: Value) -> bool {
    if name == "route.cancel" {
        if let Some(r) = route(s) {
            r.pending = None;
        }
    } else if name != "route.move" {
        run_pending_move(s);
    }
    let (pads, tracks) = (s.ui.pcbnew.editing_magnetic_pads != grid::NO_EFFECT, s.ui.pcbnew.editing_magnetic_tracks != grid::NO_EFFECT);
    let Some(engine) = s.engine.as_mut() else { return false };
    if matches!(name, "route.start" | "route.drag") {
        let _ = engine.route_step("route.set_magnetic", &json!({ "pads": pads, "tracks": tracks }));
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
            true
        }
        Err(error) => {
            if let Some(r) = route(s) {
                r.preview = preview;
            }
            let words = s.command_error_words(name, &error);
            s.toast("Not routed", words, false);
            false
        }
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
    if step(s, "route.start", json!({ "at": at(s, cursor), "layer": layer, "via": via, "mode": mode, "diff_pair": diff_pair }))
        && let Some(r) = route(s)
    {
        r.start = r.routing.then_some(cursor);
    }
}

pub fn prime(s: &mut State, point: [f32; 2], mods: Mods) {
    if route(s).is_some_and(|r| r.routing) {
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
    let (routing, lent) = (r.routing, !r.dragging && !r.looping);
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
    out
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    #[test]
    fn only_one_item_or_plain_tracks_can_be_dragged_as_can_inline_drag_decides() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        let board = s.engine.as_ref().unwrap().design().pcb();
        let tracks: Vec<Kiid> = board.tracks.iter().filter_map(|t| match t { BoardTrack::Track(t) if t.mid.is_none() => Some(t.uuid), _ => None }).take(2).collect();
        let vias: Vec<Kiid> = board.tracks.iter().filter_map(|t| match t { BoardTrack::Via(v) => Some(v.uuid), _ => None }).take(2).collect();
        assert!(tracks.len() == 2 && vias.len() == 2, "the board has tracks and vias");
        assert!(routable(&s, &tracks), "several plain tracks");
        assert!(routable(&s, &vias[..1]), "one via");
        assert!(!routable(&s, &vias), "several vias are not a drag in KiCad");
        assert!(!routable(&s, &[tracks[0], vias[0]]), "a track with a via is not a drag in KiCad");
    }

    #[test]
    fn the_pair_dimensions_dialog_sets_the_custom_pair_of_the_router() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        pair_dimensions_scene(&mut s);
        let form = s.palette.form.as_mut().expect("the dialog opens");
        form.fill_length("width", 150_000);
        form.fill_length("gap", 220_000);
        form.toggle("via_gap_same", false);
        form.fill_length("via_gap", 300_000);
        crate::shell::palette::form::apply(&mut s);
        assert!(s.palette.form.is_none(), "OK closes the dialog");
        let pair = s.engine.as_ref().unwrap().route_sizes().custom_diff_pair;
        assert_eq!((pair.width, pair.gap, pair.via_gap), (150_000, 220_000, 300_000));
        open_pair_dimensions(&mut s);
        let values = s.palette.form.as_ref().unwrap().values();
        assert_eq!(values.get("gap").and_then(Value::as_i64), Some(220_000), "the dialog opens with the current pair");
    }

    #[test]
    fn the_pair_action_starts_a_route_whose_head_is_two_tracks() {
        let path = std::path::Path::new("D:/kelvin/ref/kicad/qa/data/pcbnew/skew_within_diff_pairs_drc.kicad_pcb");
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        scene(&mut s, "pair");
        let r = route(&mut s).expect("the routing tool is active");
        assert!(r.routing() && r.diff_pair(), "the pair route is in progress");
        assert!(r.preview.items.iter().filter(|item| item.head).count() >= 2, "the head holds two tracks");
    }

    #[test]
    fn break_track_splits_the_track_under_the_pointer_in_one_undo_step() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        let count = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, b)| b.tracks.len()).unwrap();
        let middle = s
            .engine
            .as_ref()
            .and_then(|e| e.design().board.as_ref())
            .and_then(|(_, board)| {
                board.tracks.iter().find_map(|t| match t {
                    BoardTrack::Track(t) if t.mid.is_none() && V2::new(t.end.x - t.start.x, 0).squared_euclidean_norm() > 8_000_000i64 * 8_000_000 && t.start.y == t.end.y => Some(V2::new((t.start.x + t.end.x) / 2, t.start.y)),
                    _ => None,
                })
            })
            .expect("the board has a long horizontal track");
        s.selected.clear();
        s.ui.pointer = Some(screen(&s, middle));
        assert!(breakable(&s), "a track under the pointer needs no selection");
        let before = count(&s);
        break_track(&mut s);
        assert_eq!(count(&s), before + 1);
        s.history_apply(false).unwrap();
        assert_eq!(count(&s), before, "one undo step");
    }

    #[test]
    fn the_width_keys_step_the_selected_tracks_through_the_size_list_when_no_tool_is_active() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        let width = |s: &State, id: Kiid| {
            let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| &**board).unwrap();
            board.tracks.iter().find_map(|track| match track {
                BoardTrack::Track(track) if track.uuid == id => Some(track.width),
                _ => None,
            })
        };
        let id = s.engine.as_ref().unwrap().design().board.as_ref().and_then(|(_, board)| board.tracks.iter().find_map(|track| matches!(track, BoardTrack::Track(_)).then(|| track.uuid()))).unwrap();
        s.engine_call(Call { command: "predefined_sizes.set".into(), args: json!({ "track_widths": [1_000_000, 1_200_000], "via_dimensions": [{ "diameter": 1_000_000, "drill": 500_000 }] }) });
        s.set_selection(std::iter::once(id).collect());
        assert!(steppable(&s).is_some());
        s.run(Action::RouteWidthNext);
        assert_eq!(width(&s, id), Some(1_000_000), "the key takes the first larger entry of the list");
        s.run(Action::RouteWidthNext);
        assert_eq!(width(&s, id), Some(1_200_000));
        s.run(Action::RouteWidthPrev);
        assert_eq!(width(&s, id), Some(1_000_000));
        s.history_apply(false).unwrap();
        assert_eq!(width(&s, id), Some(1_200_000), "one undo step for each press");
        s.set_selection(Default::default());
        assert!(steppable(&s).is_none(), "an empty selection steps nothing");
    }

    #[test]
    fn the_router_settings_dialog_shows_the_engine_options_and_applies_them_without_a_board_change() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        settings_scene(&mut s, "shove");
        let form = s.palette.form.as_mut().expect("the dialog opens");
        assert_eq!(form.values().get("mode").and_then(Value::as_str), Some("shove"));
        form.toggle("shove_vias", false);
        let revision = s.engine.as_ref().unwrap().revision();
        crate::shell::palette::form::apply(&mut s);
        assert!(s.palette.form.is_none(), "OK closes the dialog");
        assert_eq!(s.engine.as_ref().unwrap().revision(), revision, "the settings are not a board change");
        assert!(s.tools.router_mode == Mode::Shove);
        let read = s.engine.as_mut().unwrap().route_settings().unwrap();
        assert_eq!((read["mode"].as_str(), read["shove_vias"].as_bool()), (Some("shove"), Some(false)));
        open_settings(&mut s);
        let again = s.palette.form.as_ref().unwrap().values();
        assert_eq!((again.get("mode").and_then(Value::as_str), again.get("shove_vias").and_then(Value::as_bool)), (Some("shove"), Some(false)), "the dialog opens with the current options");
    }

    #[test]
    fn the_autoroute_action_routes_the_selected_pad_and_one_undo_step_takes_the_result_back() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        let track = {
            let board = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, board)| &**board).unwrap();
            board.tracks.iter().find_map(|t| match t {
                BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000 => Some(t.uuid),
                _ => None,
            })
        }
        .expect("the board has a horizontal track");
        s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [track.to_string()] }) }).unwrap();
        let (id, before) = {
            let design = s.engine.as_ref().unwrap().design();
            let edge = design.connectivity().unwrap().unconnected_edges().into_iter().next().expect("the deleted track left an unrouted connection");
            let board = design.board.as_ref().map(|(_, board)| &**board).unwrap();
            (board.item_uuid(edge.source), board.tracks.len())
        };
        s.set_selection(std::collections::HashSet::from([id]));
        assert!(crate::shell::palette::disabled(&s, &crate::shell::palette::Target::Command(Action::RouteAutoroute)).is_none());
        autoroute_selected(&mut s);
        let routed = s.last_output["routed"].as_u64().unwrap();
        let failed = s.last_output["failed"].as_array().unwrap().len() as u64;
        assert!(routed + failed >= 1, "the router tried the connection of the pad: {}", s.last_output);
        let after = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.tracks.len()).unwrap();
        assert_eq!(routed > 0, after > before);
        if routed > 0 {
            s.history_apply(false).unwrap();
            assert_eq!(s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.tracks.len()).unwrap(), before, "one undo step takes the routed tracks back");
        }
    }
    #[test]
    fn route_selected_starts_a_route_at_the_unrouted_end_and_escape_ends_the_whole_loop() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        let (id, _) = unrouted_pad(&mut s);
        s.set_selection(std::collections::HashSet::from([id]));
        assert!(s.shown_selection().len() == 1);
        s.run(Action::RouteSelected);
        assert!(route(&mut s).is_some_and(|r| r.routing && r.looping), "the first anchor starts a route");
        assert!(s.shown_selection().is_empty(), "the selection is cleared, as KiCad does");
        cancel(&mut s);
        assert!(s.tools.active.is_none(), "Escape ends the loop");
    }

    #[test]
    fn finishing_a_route_of_route_selected_goes_on_to_the_next_anchor_and_ends_with_the_last() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = crate::shell::View::Board;
        let (id, _) = unrouted_pad(&mut s);
        s.set_selection(std::collections::HashSet::from([id]));
        s.run(Action::RouteSelected);
        let queued = route(&mut s).map_or(0, |r| r.queue.len());
        for _ in 0..=queued {
            if route(&mut s).is_none() {
                break;
            }
            cancel_current_item(&mut s);
        }
        assert!(s.tools.active.is_none(), "skipping each item ends the loop after the last one");
    }
}
