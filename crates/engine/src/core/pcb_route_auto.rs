use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::board_connected_item::{Item, ItemRef};
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::pad::Pad;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::track::BoardTrack;
use crate::router::pns_counters::{self, Counter};
use crate::router::pns_kicad_iface::{net_handle, BoardChange};
use crate::router::pns_routing_settings::PnsMode;
use crate::router::pns_via::ViaType;
use crate::router::router_tool::{LayerEvent, RouterTool};
use crate::router::time_limit;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId};
use super::job::Job;
use super::pcb_autoroute::selected_items;
use super::pcb_route_field::{self as field, Waypoint};
use super::pcb_route_pairs::{match_pairs, route_leg, skew_of};
use super::pcb_route_explain::explain;
use super::pcb_route_limits::{Limit, ViaBan, apart, apply_to_board, limit, narrowed, refuse};
use super::pcb_route_verify::{Remedy, breaches};
use super::pcb_route::{apply, command_tool, RouterInputs};
use super::CommandError;

pub(super) struct Worlds<'a> {
    pub(super) tool: RouterTool,
    inputs: &'a RouterInputs,
    base: Board,
    kept: Vec<BoardChange>,
    untouchable: HashSet<Kiid>,
    pub(super) rebuilt: bool,
}

impl<'a> Worlds<'a> {
    pub(super) fn new(tool: RouterTool, inputs: &'a RouterInputs, base: Board) -> Worlds<'a> {
        Worlds { tool, inputs, base, kept: Vec::new(), untouchable: HashSet::new(), rebuilt: false }
    }

    pub(super) fn keep(&mut self, changes: &[BoardChange]) -> Result<(), String> {
        if changes.iter().any(|change| replaces(change, &self.untouchable)) {
            self.tool.abort();
            self.rebuild()?;
            return Err("it would change a track that was there".to_string());
        }
        self.kept.extend_from_slice(changes);
        if self.tool.committed(changes) {
            return Ok(());
        }
        self.rebuild()
    }

    pub(super) fn clean(&mut self) -> Result<(), String> {
        self.tool.abort();
        if self.tool.idle() || self.tool.discard_commits() {
            return Ok(());
        }
        self.rebuild()
    }

    pub(super) fn forget(&mut self, changes: &[BoardChange]) -> Result<(), String> {
        self.tool.abort();
        self.kept.truncate(self.kept.len().saturating_sub(changes.len()));
        self.rebuild()
    }

    fn reset(&mut self, kept: Vec<BoardChange>) -> Result<(), String> {
        self.tool.abort();
        self.kept = kept;
        self.rebuild()
    }

    fn rebuild(&mut self) -> Result<(), String> {
        let mut board = self.base.clone();
        apply_to_board(&mut board, &self.kept);
        self.tool = self.inputs.build(&board).map_err(|error| error.to_string())?;
        self.tool.use_command_settings();
        self.rebuilt = true;
        Ok(())
    }
}

const WORK_PER_CONNECTION: u64 = 1_500_000;
const END_TRIM: i64 = 400_000;
const RIP_REACH: f64 = 1_000_000.0;
const RIPS_PER_NECK: usize = 2;
const LONG_CONNECTION: i64 = 20_000_000;
pub(super) const PAD_ERROR: i32 = 5_000;
const SITE_GRID: i32 = 250_000;
const SITE_STEPS: i32 = 8;
const SITE_SPACING: i32 = 750_000;
const SITES_PER_END: usize = 3;

pub(super) const AUTOROUTE: CommandDef = CommandDef {
    name: "board.autoroute",
    effects: &[],
    title: "Autoroute",
    description: "Routes the unrouted connections of the board, of the given nets, or of the given items, with KiCad's \
                  router, and keeps the board's design rules. Connections go shortest first. Each one is \
                  searched over the clearance field of the board: every signal layer, a via wherever one fits. The \
                  router lays the found path, so the track has the widths and clearances of the board's rules. Tracks \
                  and vias that were on the board before the call stay as they are, the same items, unless shove is set. \
                  The result is checked before it is kept: a route that would add a clearance, hole, edge, solder mask, \
                  disallow, length or skew violation, or cut a zone off from its net, is routed again without the layer or \
                  the vias that did it, or is reported as failed. The result does not depend on the machine or its load. All kept tracks are one undo step. \
                  The output gives the number routed, the vias placed, and for each connection that failed the net, the \
                  start point and the reason.",
    args: &[
        ArgDef::new("nets", ArgKind::Texts, "Net names: only connections of these nets are routed."),
        ArgDef::new("items", ArgKind::Ids, "Pads, footprints, tracks and vias: only connections that touch them are routed."),
        ArgDef::new("vias", ArgKind::Bool, "Try through vias: to change layers, and to pass under or over an obstacle.").default("true"),
        ArgDef::new("pairs", ArgKind::Bool, "Experimental. Route the two nets of a differential pair (names ending in +/-, P/N or _P/_N) together with KiCad's differential pair router, through generated waypoints and vias. A pair leg that cannot be placed costs seconds of search before its nets fall back to single routes.").default("false"),
        ArgDef::new("explain", ArgKind::Bool, "For each connection that failed, add the stage that gave up, the work spent, and whether the pad can be left on any layer and a via placed near either end.").default("false"),
        ArgDef::new("shove", ArgKind::Bool, "Retry the connections that still fail in shove mode. Shove mode may move, merge or replace tracks and vias that were on the board before the call, of any net.").default("false"),
        ArgDef::new("field", ArgKind::Bool, "Search each connection over the clearance field of the board (all layers, vias anywhere) and lay the found path with the router.").default("true"),
        ArgDef::new("via_cost", ArgKind::Integer, "The track length in nanometres that one via is worth to the field search: a longer way on one layer is taken up to this much before a via is placed.").default("30000000"),
        ArgDef::new("variants", ArgKind::Bool, "After the field search, try the fixed layer and via variants.").default("true"),
        ArgDef::new("timing", ArgKind::Bool, "Add the measured times of the stages and of the connections to the output. They differ from run to run; the rest of the output does not.").default("false"),
    ],
    kicad_actions: &["pcbnew.InteractiveRouter.Autoroute"],
    run: autoroute,
};

#[derive(Clone, Copy)]
pub(super) struct Connection {
    pub(super) net: i32,
    pub(super) source: ItemRef,
    pub(super) target: ItemRef,
    pub(super) from: V2,
    pub(super) to: V2,
    pub(super) length: i64,
}

#[derive(Clone, Copy)]
struct Hop {
    at: V2,
    to: PcbLayerId,
}

#[derive(Clone, Copy)]
struct Variant {
    layer: PcbLayerId,
    hops: [Option<Hop>; 2],
}

#[derive(Clone)]
pub(super) struct Layers {
    pub(super) source: Vec<PcbLayerId>,
    pub(super) target: Vec<PcbLayerId>,
    pub(super) middle: Vec<PcbLayerId>,
    pub(super) vias: bool,
}

pub(super) struct Entry {
    pub(super) of: Vec<usize>,
    pub(super) changes: Vec<BoardChange>,
}

fn replaces(change: &BoardChange, existing: &HashSet<Kiid>) -> bool {
    match change {
        BoardChange::Remove(uuid) => existing.contains(uuid),
        BoardChange::Modify(item) => existing.contains(&item.uuid()),
        _ => false,
    }
}

fn near(changes: &[BoardChange], at: V2) -> bool {
    changes.iter().any(|change| match change {
        BoardChange::Add { item: BoardTrack::Track(track), .. } => (crate::geom::seg::Seg::new(track.start, track.end).squared_distance(at) as f64).sqrt() < RIP_REACH + f64::from(track.width),
        BoardChange::Add { item: BoardTrack::Via(via), .. } => f64::from(via.pos.x - at.x).hypot(f64::from(via.pos.y - at.y)) < RIP_REACH + f64::from(via.width(crate::pcb::layer::F_CU)),
        _ => false,
    })
}

fn neck_point(neck: &Value) -> Option<V2> {
    Some(V2::new(neck["at"][0].as_i64()? as i32, neck["at"][1].as_i64()? as i32))
}

#[allow(clippy::too_many_arguments)]
fn reroute_around(worlds: &mut Worlds, board: &Board, plan: &Plan, layers: &[Layers], index: usize, neck: V2, log: &mut Vec<Entry>, stats: &mut FieldStats) -> Result<bool, String> {
    let ripped: Vec<usize> = log.iter().enumerate().rev().filter(|(_, entry)| entry.of.len() == 1 && near(&entry.changes, neck)).map(|(slot, _)| slot).take(RIPS_PER_NECK).collect();
    if ripped.is_empty() {
        return Ok(false);
    }
    let all = |log: &[Entry]| log.iter().flat_map(|entry| entry.changes.clone()).collect::<Vec<_>>();
    let before = all(log);
    let mut trial: Vec<Entry> = Vec::new();
    let mut again: Vec<usize> = Vec::new();
    for (slot, entry) in log.iter().enumerate() {
        if ripped.contains(&slot) {
            again.extend(&entry.of);
        } else {
            trial.push(Entry { of: entry.of.clone(), changes: entry.changes.clone() });
        }
    }
    worlds.reset(all(&trial))?;
    let name = |index: usize| plan.net_names[plan.connections[index].net as usize].clone();
    for next in std::iter::once(index).chain(again.clone()) {
        match try_connection(worlds, board, &plan.connections[next], &layers[next], plan, PnsMode::Walkaround, stats) {
            Ok(changes) => trial.push(Entry { of: vec![next], changes }),
            Err(why) => {
                stats.rips.push(json!({ "for": name(index), "ripped": again.iter().map(|&index| name(index)).collect::<Vec<_>>(), "kept": false, "stopped_at": name(next), "reason": why }));
                worlds.reset(before)?;
                return Ok(false);
            }
        }
    }
    stats.rips.push(json!({ "for": name(index), "ripped": again.iter().map(|&index| name(index)).collect::<Vec<_>>(), "kept": true }));
    stats.ripped += ripped.len();
    *log = trial;
    Ok(true)
}

fn connections(edges: &[crate::pcb::connectivity::UnconnectedEdge], nets: &Option<BTreeSet<i32>>, items: &[ItemRef]) -> Vec<Connection> {
    let mut found: Vec<Connection> = edges
        .iter()
        .filter(|edge| !matches!(edge.source, ItemRef::Zone(_) | ItemRef::Shape(_)) && !matches!(edge.target, ItemRef::Zone(_) | ItemRef::Shape(_)))
        .filter(|edge| nets.as_ref().is_none_or(|nets| nets.contains(&edge.net)))
        .filter(|edge| items.is_empty() || items.contains(&edge.source) || items.contains(&edge.target))
        .map(|edge| {
            let delta = edge.target_pos - edge.source_pos;
            let length = i64::from(delta.x).abs() + i64::from(delta.y).abs();
            Connection { net: edge.net, source: edge.source, target: edge.target, from: edge.source_pos, to: edge.target_pos, length }
        })
        .collect();
    let key = |c: &Connection| (c.length, c.net, c.from.x, c.from.y, c.to.x, c.to.y);
    found.sort_by_key(key);
    found
}

pub(super) fn layers_of(board: &Board, item: ItemRef) -> Vec<PcbLayerId> {
    let set = board.item_layer_set(item);
    board.enabled_layers.cu_stack().into_iter().filter(|layer| set.contains(*layer)).collect()
}

fn signal_layers(board: &Board) -> Vec<PcbLayerId> {
    let mut found: Vec<(usize, PcbLayerId)> = board
        .enabled_layers
        .cu_stack()
        .into_iter()
        .map(|layer| (board.tracks.iter().filter(|track| matches!(track, BoardTrack::Track(track) if track.layer == layer)).count(), layer))
        .filter(|&(tracks, layer)| tracks > 0 || !board.zones.iter().any(|zone| !zone.is_rule_area && zone.layers.contains(layer)))
        .collect();
    found.sort_by_key(|&(tracks, layer)| (tracks, layer.0));
    found.into_iter().map(|(_, layer)| layer).collect()
}

fn direct_variants(layers: &Layers) -> impl Iterator<Item = Variant> + '_ {
    layers.source.iter().filter(|layer| layers.target.contains(layer)).map(|&layer| Variant { layer, hops: [None, None] })
}

fn free_sites(tool: &mut RouterTool, ban: &ViaBan, near: V2, toward: V2, net: i32, diameter: i32, drill: i32, ends: &[&Pad]) -> Vec<V2> {
    let mut sites = Vec::new();
    for dx in -SITE_STEPS..=SITE_STEPS {
        for dy in -SITE_STEPS..=SITE_STEPS {
            let at = V2::new(near.x + dx * SITE_GRID, near.y + dy * SITE_GRID);
            let cost = f64::from(at.x - toward.x).hypot(f64::from(at.y - toward.y)) + f64::from(dx * SITE_GRID).hypot(f64::from(dy * SITE_GRID));
            sites.push((cost.round() as i64, at.x, at.y));
        }
    }
    sites.sort_unstable();
    let mut taken: Vec<V2> = Vec::new();
    for (_, x, y) in sites {
        let at = V2::new(x, y);
        let in_a_pad = ends.iter().any(|pad| pad.hit_test(at, diameter / 2, PAD_ERROR));
        if in_a_pad || taken.iter().any(|before| (before.x - at.x).abs().max((before.y - at.y).abs()) < SITE_SPACING) || !ban.clear(at) || !tool.via_free(at, net_handle(net), diameter, drill) {
            continue;
        }
        taken.push(at);
        if taken.len() == SITES_PER_END {
            break;
        }
    }
    taken
}

fn hop_variants(tool: &mut RouterTool, laid: &[BoardChange], board: &Board, connection: &Connection, layers: &Layers) -> Vec<Variant> {
    let (Some(&from_layer), Some(&to_layer)) = (layers.source.first(), layers.target.first()) else { return Vec::new() };
    tool.reset_sizes();
    tool.set_active_layer(from_layer);
    if tool.start(connection.from, net_handle(connection.net)).is_err() {
        tool.abort();
        return Vec::new();
    }
    let (_, diameter, drill) = tool.route_sizes();
    tool.abort();
    let ban = ViaBan::of(board, laid, diameter, drill, tool.hole_to_hole_min());
    let ends: Vec<&Pad> = [connection.source, connection.target]
        .into_iter()
        .filter_map(|item| match board.item(item) {
            Item::Pad(pad) => Some(pad),
            _ => None,
        })
        .collect();
    let near_end = free_sites(tool, &ban, connection.to, connection.from, connection.net, diameter, drill, &ends);
    let near_start = free_sites(tool, &ban, connection.from, connection.to, connection.net, diameter, drill, &ends);
    let mut found = Vec::new();
    if direct_variants(layers).next().is_none() {
        found.extend(near_end.iter().chain(&near_start).map(|&at| Variant { layer: from_layer, hops: [Some(Hop { at, to: to_layer }), None] }));
    }
    for (first, second) in [(0, 0), (1, 1), (0, 1), (1, 0)] {
        let (Some(&a), Some(&b)) = (near_start.get(first), near_end.get(second)) else { continue };
        if apart(a, b) < f64::from(drill + ban.gap) {
            continue;
        }
        found.extend(layers.middle.iter().filter(|&&middle| middle != from_layer && middle != to_layer).map(|&middle| Variant { layer: from_layer, hops: [Some(Hop { at: a, to: middle }), Some(Hop { at: b, to: to_layer })] }));
    }
    if connection.length > LONG_CONNECTION {
        found.sort_by_key(|variant| variant.hops[1].is_none());
    }
    found
}

fn start_variant(tool: &mut RouterTool, connection: &Connection, variant: &Variant) -> Result<(), String> {
    tool.set_active_layer(variant.layer);
    tool.start(connection.from, net_handle(connection.net)).map_err(|failure| failure.reason)
}

fn finish_variant(tool: &mut RouterTool, connection: &Connection, variant: &Variant) -> Result<(), String> {
    for hop in variant.hops.iter().flatten() {
        tool.move_to(hop.at);
        if let Some(failure) = tool.head_failure() {
            return Err(failure.reason);
        }
        tool.layer_event(LayerEvent::Via { via_type: ViaType::Through, select_layer: Some(hop.to) }).map_err(|failure| failure.reason)?;
        tool.fix(hop.at);
    }
    tool.route_to(connection.to).map_err(|failure| failure.reason)
}

fn in_the_way(nets: &[String], failure: &crate::router::router_tool::RouteFailure) -> String {
    use crate::router::pns_item::BoardItemKind;
    failure.blocking.map_or_else(String::new, |item| {
        let kind = match item.kind {
            BoardItemKind::Pad { .. } => "a pad",
            BoardItemKind::Zone { .. } => "a zone",
            BoardItemKind::Text => "a text",
            BoardItemKind::Other => "a track, via or shape",
        };
        let net = item.net.and_then(|net| net.0.checked_sub(2)).and_then(|code| nets.get(code)).filter(|name| !name.is_empty()).map_or("no net", |name| name.as_str());
        format!("; in the way: {kind} of {net} ({})", item.uuid)
    })
}

fn follow(tool: &mut RouterTool, nets: &[String], connection: &Connection, start_layer: PcbLayerId, points: &[Waypoint], on_target: &dyn Fn(V2) -> bool) -> Result<(), String> {
    tool.set_active_layer(start_layer);
    tool.start(connection.from, net_handle(connection.net)).map_err(|failure| failure.reason)?;
    let snap = |tool: &mut RouterTool, on: bool| {
        tool.change_settings(|settings| {
            settings.snap_to_pads = on;
            settings.snap_to_tracks = on;
        });
    };
    snap(tool, false);
    for point in points {
        tool.move_to(point.at);
        if let Some(failure) = tool.head_failure() {
            snap(tool, true);
            return Err(format!("{} at ({:.3}, {:.3}) mm, on the way to ({:.3}, {:.3}) mm{}", failure.reason, f64::from(failure.at.x) / 1e6, f64::from(failure.at.y) / 1e6, f64::from(point.at.x) / 1e6, f64::from(point.at.y) / 1e6, in_the_way(nets, &failure)));
        }
        if let Some(to) = point.via_to {
            tool.layer_event(LayerEvent::Via { via_type: ViaType::Through, select_layer: Some(to) }).map_err(|failure| failure.reason)?;
        }
        if tool.fix(point.at) {
            snap(tool, true);
            return if on_target(point.at) { Ok(()) } else { Err("the route ended before its end point".to_string()) };
        }
    }
    snap(tool, true);
    tool.route_to(connection.to).map_err(|failure| format!("{} at ({:.3}, {:.3}) mm, on the way to the end{}", failure.reason, f64::from(failure.at.x) / 1e6, f64::from(failure.at.y) / 1e6, in_the_way(nets, &failure)))
}

fn field_layers(layers: &Layers) -> Vec<PcbLayerId> {
    let mut found = layers.middle.clone();
    for end in [&layers.source, &layers.target] {
        if let [only] = end.as_slice() {
            if !found.contains(only) {
                found.push(*only);
            }
        }
    }
    found.sort_by_key(|layer| layer.0);
    found
}

#[derive(Default)]
pub(super) struct FieldStats {
    searched: usize,
    found: usize,
    laid: usize,
    vias: usize,
    tight: usize,
    ripped: usize,
    lay_ns: u64,
    neck: Option<Value>,
    rips: Vec<Value>,
    work: field::Work,
}

impl FieldStats {
    fn json(&self) -> Value {
        json!({
            "searched": self.searched, "found": self.found, "laid": self.laid, "vias_planned": self.vias, "through_tight_cells": self.tight, "ripped": self.ripped, "rips": self.rips,
            "cells_expanded": self.work.expanded, "tiles": self.work.tiles, "obstacles": self.work.obstacles, "cells_stamped": self.work.stamped,
        })
    }

    fn times(&self) -> Value {
        json!({ "stamp_ms": self.work.stamp_ns as f64 / 1e6, "search_ms": self.work.search_ns as f64 / 1e6, "lay_ms": self.lay_ns as f64 / 1e6 })
    }
}

fn field_route(worlds: &mut Worlds, board: &Board, connection: &Connection, layers: &Layers, plan: &Plan, stats: &mut FieldStats) -> Result<Vec<BoardChange>, String> {
    let route_layers = field_layers(layers);
    let Some(&first) = layers.source.iter().find(|layer| route_layers.contains(layer)) else { return Err("the start pad is on no signal layer".to_string()) };
    let tool = &mut worlds.tool;
    tool.reset_sizes();
    tool.set_mode(PnsMode::Walkaround);
    tool.set_active_layer(first);
    let started = tool.start(connection.from, net_handle(connection.net));
    let (width, diameter, drill) = tool.route_sizes();
    tool.abort();
    worlds.clean()?;
    started.map_err(|failure| failure.reason)?;
    let pad_of = |item: ItemRef| match board.item(item) {
        Item::Pad(pad) => Some(pad),
        _ => None,
    };
    let (source_pad, target_pad) = (pad_of(connection.source), pad_of(connection.target));
    let pads: Vec<(&Pad, i32)> = [source_pad, target_pad].into_iter().flatten().map(|pad| (pad, pad.bounding_radius(PAD_ERROR) + diameter)).collect();
    let ban = ViaBan::of(board, &worlds.kept, diameter, drill, worlds.tool.hole_to_hole_min());
    let no_via = |at: V2| !ban.clear(at) || pads.iter().any(|&(pad, reach)| (at.x - pad.pos.x).abs() <= reach && (at.y - pad.pos.y).abs() <= reach && pad.hit_test(at, diameter / 2, PAD_ERROR));
    let on_source = |at: V2| source_pad.is_some_and(|pad| pad.hit_test(at, 0, PAD_ERROR));
    let on_target = |at: V2| target_pad.is_some_and(|pad| pad.hit_test(at, 0, PAD_ERROR));
    let request = field::Request { no_via: &no_via, partner: None, net: net_handle(connection.net), from: connection.from, to: connection.to, source: layers.source.clone(), target: layers.target.clone(), layers: route_layers, width, diameter, drill, vias: layers.vias, via_cost: plan.via_cost };
    stats.searched += 1;
    stats.neck = None;
    let mut reasons: Vec<String> = Vec::new();
    for (attempt, (pitch, strict)) in field::ATTEMPTS.into_iter().enumerate() {
        let found = match field::search(&mut worlds.tool, &request, pitch, strict) {
            Ok(found) => found,
            Err(blocked) if attempt == 0 => {
                stats.work.add(blocked.work);
                let Some(neck) = blocked.neck else { return Err(blocked.reason) };
                let what = if neck.layer.is_some() { format!("a {} um track", width / 1000) } else { format!("a via of {} um with a {} um hole", diameter / 1000, drill / 1000) };
                let place = neck.layer.map_or_else(String::new, |layer| format!(" on {}", board.layer_name(layer)));
                let short = (999 - neck.slack) / 1000;
                let by = neck.blocker.map_or_else(String::new, |blocker| {
                    let name = usize::try_from(blocker.net).ok().and_then(|net| board.nets.get(net)).map_or("an item without a net", |name| name.as_str());
                    format!(": {name} is {} um away and the rules need {} um", blocker.gap / 1000, blocker.needed / 1000)
                });
                stats.neck = Some(json!({
                    "at": [neck.at.x, neck.at.y], "layer": neck.layer.map(|layer| board.layer_name(layer)), "via": neck.layer.is_none(), "short_nm": -neck.slack, "proven": neck.proven,
                    "blocker_net": neck.blocker.and_then(|blocker| usize::try_from(blocker.net).ok()).and_then(|net| board.nets.get(net)), "gap_nm": neck.blocker.map(|blocker| blocker.gap), "needed_nm": neck.blocker.map(|blocker| blocker.needed),
                }));
                return Err(format!(
                    "no path: the widest way to the end is {short} um too narrow for {what} at ({:.3}, {:.3}) mm{place}{by}{}",
                    f64::from(neck.at.x) / 1e6,
                    f64::from(neck.at.y) / 1e6,
                    if neck.proven { "" } else { "; not proven at this search pitch" }
                ));
            }
            Err(blocked) => {
                stats.work.add(blocked.work);
                let short = blocked.neck.map_or_else(String::new, |neck| format!(": the widest way is {} um short at ({:.3}, {:.3}) mm", (999 - neck.slack) / 1000, f64::from(neck.at.x) / 1e6, f64::from(neck.at.y) / 1e6));
                reasons.push(format!("at {} um{}: no path{short}", pitch / 1000, if strict { " with margin" } else { "" }));
                continue;
            }
        };
        stats.work.add(found.work);
        let near_end = |point: &Waypoint| point.via_to.is_none() && (on_target(point.at) || i64::from(point.at.x - connection.to.x).abs().max(i64::from(point.at.y - connection.to.y).abs()) < END_TRIM);
        let first = found.points.iter().take_while(|point| point.via_to.is_none() && on_source(point.at)).count();
        let kept = found.points.len() - found.points[first..].iter().rev().take_while(|point| near_end(point)).count();
        let started = std::time::Instant::now();
        for points in [&found.points[first..kept], &found.points[first..], &found.points[..]] {
            worlds.tool.reset_sizes();
            worlds.tool.set_mode(PnsMode::Walkaround);
            let outcome = follow(&mut worlds.tool, &board.nets, connection, found.start_layer, points, &on_target);
            worlds.tool.change_settings(|settings| {
                settings.snap_to_pads = true;
                settings.snap_to_tracks = true;
            });
            match outcome {
                Ok(()) => {
                    let changes = worlds.tool.take_changes();
                    worlds.keep(&changes)?;
                    stats.found += 1;
                    stats.laid += 1;
                    stats.vias += found.vias;
                    stats.tight += found.tight;
                    stats.lay_ns += started.elapsed().as_nanos() as u64;
                    return Ok(changes);
                }
                Err(why) => {
                    reasons.push(format!("at {} um{}: {why}", pitch / 1000, if strict { " with margin" } else { "" }));
                    worlds.clean()?;
                }
            }
        }
        stats.lay_ns += started.elapsed().as_nanos() as u64;
    }
    stats.found += 1;
    reasons.dedup();
    Err(format!("the router could not lay the path of the field search: {}", reasons.join("; ")))
}

const PAIR_TRIM: i64 = 1_000_000;

fn follow_pair(tool: &mut RouterTool, from: V2, to: V2, start_layer: PcbLayerId, points: &[Waypoint]) -> Result<(), String> {
    tool.reset_sizes();
    tool.set_mode(PnsMode::Walkaround);
    tool.set_diff_pair(true);
    tool.set_active_layer(start_layer);
    tool.start(from, crate::router::pns_item::NetHandle::NULL).map_err(|failure| failure.reason)?;
    let stopped = |tool: &mut RouterTool, at: V2| {
        let why = tool.head_failure().map_or("the pair does not fit".to_string(), |failure| format!("{} at ({:.3}, {:.3}) mm", failure.reason, f64::from(failure.at.x) / 1e6, f64::from(failure.at.y) / 1e6));
        format!("{why}, on the way to ({:.3}, {:.3}) mm", f64::from(at.x) / 1e6, f64::from(at.y) / 1e6)
    };
    for point in points {
        tool.move_to(point.at);
        if let Some(layer) = point.via_to {
            tool.layer_event(LayerEvent::Via { via_type: ViaType::Through, select_layer: Some(layer) }).map_err(|failure| failure.reason)?;
        }
        if !tool.pair_head_fixable() {
            return Err(stopped(tool, point.at));
        }
        if tool.fix(point.at) {
            return Err("the pair ended before its end".to_string());
        }
    }
    tool.move_to(to);
    if !tool.pair_head_fixable() {
        return Err(stopped(tool, to));
    }
    if !tool.fix(to) {
        return Err("the pair ends on no item of its two nets".to_string());
    }
    Ok(())
}

fn field_leg(worlds: &mut Worlds, board: &Board, plan: &Plan, leg: &super::pcb_route_pairs::PairLeg, stats: &mut FieldStats) -> Result<Vec<BoardChange>, String> {
    let (p, n) = (&plan.connections[leg.p], &plan.connections[leg.n]);
    let layers = &plan.layers_for[leg.p];
    let route_layers = field_layers(layers);
    let Some(&first) = layers.source.iter().find(|layer| route_layers.contains(layer)) else { return Err("the start pads are on no signal layer".to_string()) };
    let tool = &mut worlds.tool;
    tool.reset_sizes();
    tool.set_mode(PnsMode::Walkaround);
    tool.set_diff_pair(true);
    tool.set_active_layer(first);
    let started = tool.start(p.from, crate::router::pns_item::NetHandle::NULL);
    let (_, via, drill) = tool.route_sizes();
    let (width, gap, via_gap) = tool.pair_sizes();
    tool.abort();
    tool.set_diff_pair(false);
    worlds.clean()?;
    started.map_err(|failure| failure.reason)?;
    let middle = |a: V2, b: V2| V2::new(((i64::from(a.x) + i64::from(b.x)) / 2) as i32, ((i64::from(a.y) + i64::from(b.y)) / 2) as i32);
    let (from, to) = (middle(p.from, leg.n_from), middle(p.to, leg.n_to));
    let ends: Vec<&Pad> = [p.source, p.target, n.source, n.target]
        .into_iter()
        .filter_map(|item| match board.item(item) {
            Item::Pad(pad) => Some(pad),
            _ => None,
        })
        .collect();
    let pair_via = 2 * via + via_gap;
    let ban = ViaBan::of(board, &worlds.kept, pair_via, via + via_gap + drill, worlds.tool.hole_to_hole_min());
    let no_via = |at: V2| !ban.clear(at) || ends.iter().any(|pad| pad.hit_test(at, pair_via / 2, PAD_ERROR));
    let request = field::Request { no_via: &no_via, net: net_handle(p.net), partner: Some(net_handle(n.net)), from, to, source: layers.source.clone(), target: layers.target.clone(), layers: route_layers, width: 2 * width + gap, diameter: pair_via, drill: via + via_gap + drill, vias: plan.vias, via_cost: plan.via_cost };
    stats.searched += 1;
    let found = match field::search(&mut worlds.tool, &request, field::ATTEMPTS[0].0, false) {
        Ok(found) => found,
        Err(blocked) => {
            stats.work.add(blocked.work);
            return Err(match blocked.neck {
                Some(neck) => format!(
                    "no way for the pair as one track of {} um{}: {} um too narrow at ({:.3}, {:.3}) mm{}",
                    (2 * width + gap) / 1000,
                    if neck.layer.is_some() { String::new() } else { format!(", a via pair needs {} um", pair_via / 1000) },
                    (999 - neck.slack) / 1000,
                    f64::from(neck.at.x) / 1e6,
                    f64::from(neck.at.y) / 1e6,
                    neck.layer.map_or_else(String::new, |layer| format!(" on {}", board.layer_name(layer)))
                ),
                None => blocked.reason,
            });
        }
    };
    stats.work.add(found.work);
    stats.found += 1;
    let far = |point: &Waypoint, end: V2| point.via_to.is_some() || i64::from(point.at.x - end.x).abs().max(i64::from(point.at.y - end.y).abs()) >= PAIR_TRIM;
    let first_kept = found.points.iter().take_while(|point| !far(point, from)).count();
    let last_kept = found.points.len() - found.points[first_kept..].iter().rev().take_while(|point| !far(point, to)).count();
    let started = std::time::Instant::now();
    let outcome = follow_pair(&mut worlds.tool, p.from, p.to, found.start_layer, &found.points[first_kept..last_kept]);
    worlds.tool.set_diff_pair(false);
    stats.lay_ns += started.elapsed().as_nanos() as u64;
    match outcome {
        Ok(()) => {
            let changes = worlds.tool.take_changes();
            worlds.keep(&changes)?;
            stats.laid += 1;
            stats.vias += found.vias;
            Ok(changes)
        }
        Err(why) => {
            worlds.clean()?;
            Err(format!("the pair router could not lay the centre line of the field search: {why}"))
        }
    }
}

fn try_connection(worlds: &mut Worlds, board: &Board, connection: &Connection, layers: &Layers, plan: &Plan, mode: PnsMode, stats: &mut FieldStats) -> Result<Vec<BoardChange>, String> {
    let vias = layers.vias;
    let work_start = pns_counters::get(Counter::CollisionPairs);
    let mut reason = "the connection has no layer to route on".to_string();
    let mut by_field = None;
    if plan.field && mode == PnsMode::Walkaround {
        match field_route(worlds, board, connection, layers, plan, stats) {
            Ok(changes) => return Ok(changes),
            Err(why) => by_field = Some(why),
        }
    }
    if !plan.variants {
        return Err(by_field.unwrap_or(reason));
    }
    let mut queue: VecDeque<Variant> = direct_variants(layers).collect();
    let mut hops_left = vias;
    loop {
        let Some(variant) = queue.pop_front() else {
            if !std::mem::take(&mut hops_left) {
                break;
            }
            queue.extend(hop_variants(&mut worlds.tool, &worlds.kept, board, connection, layers));
            worlds.clean()?;
            continue;
        };
        if pns_counters::get(Counter::CollisionPairs) - work_start > WORK_PER_CONNECTION {
            return Err(by_field.unwrap_or_else(|| format!("{reason}; the search budget is spent")));
        }
        worlds.tool.reset_sizes();
        worlds.tool.set_mode(mode);
        let attempt = start_variant(&mut worlds.tool, connection, &variant).and_then(|()| finish_variant(&mut worlds.tool, connection, &variant));
        match attempt {
            Ok(()) => {
                let changes = worlds.tool.take_changes();
                worlds.keep(&changes)?;
                return Ok(changes);
            }
            Err(why) => {
                reason = why;
                worlds.clean()?;
            }
        }
    }
    Err(by_field.unwrap_or(reason))
}

fn octile_length(from: V2, to: V2) -> i64 {
    let (dx, dy) = (i64::from((to.x - from.x).abs()), i64::from((to.y - from.y).abs()));
    dx.max(dy) + dx.min(dy) * 41_421 / 100_000
}

fn vias_in(log: &[Entry]) -> usize {
    log.iter().flat_map(|entry| &entry.changes).filter(|change| matches!(change, BoardChange::Add { item: BoardTrack::Via(_), .. })).count()
}

pub(super) struct Plan {
    pub(super) connections: Vec<Connection>,
    pub(super) layers_for: Vec<Layers>,
    net_names: Vec<String>,
    vias: bool,
    pairs: bool,
    shove: bool,
    explain: bool,
    timing: bool,
    field: bool,
    variants: bool,
    via_cost: i64,
    pub(super) file: PathBuf,
}

impl Plan {
    pub(super) fn len(&self) -> usize {
        self.connections.len()
    }

    pub(super) fn read(design: &Design, args: &Args) -> Result<Plan, CommandError> {
        let no_board = || CommandError::Refused("the design has no board".to_string());
        let board = design.board.as_ref().map(|(_, board)| &**board).ok_or_else(no_board)?;
        let nets = match args.opt_texts("nets") {
            Some(names) => {
                let mut codes = BTreeSet::new();
                for name in names {
                    let code = board.find_net_by_name(name).ok_or_else(|| CommandError::argument("nets", format!("the board has no net {name:?}")))?;
                    codes.insert(code);
                }
                Some(codes)
            }
            None => None,
        };
        let items = selected_items(board, args.opt_ids("items").unwrap_or(&[]))?;
        let edges = ConnectivityData::build(&mut board.clone()).unconnected_edges();
        let connections = connections(&edges, &nets, &items);
        let middle = signal_layers(board);
        let layers_for = connections.iter().map(|connection| Layers { source: layers_of(board, connection.source), target: layers_of(board, connection.target), middle: middle.clone(), vias: args.bool("vias") }).collect();
        Ok(Plan { connections, layers_for, net_names: board.nets.clone(), vias: args.bool("vias"), pairs: args.bool("pairs"), shove: args.bool("shove"), explain: args.bool("explain"), timing: args.bool("timing"), field: args.bool("field"), variants: args.bool("variants"), via_cost: args.int("via_cost").clamp(0, 200_000_000), file: design.file(DocId::Board).to_path_buf() })
    }
}

#[derive(Debug)]
pub(super) struct Routed {
    changes: Vec<BoardChange>,
    output: Value,
}

fn autoroute(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let plan = Plan::read(commit.design(), args)?;
    let inputs = RouterInputs::of(commit.design(), commit.project(), None, None);
    let base = commit.design().pcb().clone();
    let tool = if plan.shove {
        Some(command_tool(commit)?)
    } else {
        drop(commit.take_route_tool());
        None
    };
    let (routed, tool) = route(&plan, &base, &inputs, tool, &Job::default())?;
    keep(commit, routed)?;
    if let Some(tool) = tool {
        commit.give_route_tool(tool);
    }
    Ok(())
}

pub(super) fn keep(commit: &mut Commit, routed: Routed) -> Result<(), CommandError> {
    apply(commit, routed.changes)?;
    commit.output(routed.output);
    Ok(())
}

struct Laid {
    log: Vec<Entry>,
    failed: BTreeMap<usize, String>,
    passes: Vec<Value>,
    spent: BTreeMap<usize, [u64; 2]>,
    stages: BTreeMap<usize, Vec<String>>,
    necks: BTreeMap<usize, Value>,
    field: FieldStats,
    per_connection: Value,
    tool: Option<RouterTool>,
}

fn build_world(plan: &Plan, base_board: &Board, inputs: &RouterInputs) -> Result<(RouterTool, Board), CommandError> {
    let mut board = base_board.clone();
    if !plan.shove {
        for track in board.tracks.iter_mut() {
            match track {
                BoardTrack::Track(track) => track.locked = true,
                BoardTrack::Via(via) => via.locked = true,
            }
        }
    }
    let mut tool = inputs.build(&board)?;
    tool.use_command_settings();
    Ok((tool, board))
}

fn lay(plan: &Plan, base_board: &Board, inputs: &RouterInputs, tool: Option<RouterTool>, limits: &BTreeMap<usize, Limit>, before: Option<Laid>, progress: Option<&Job>, job: &Job) -> Result<Laid, CommandError> {
    let Plan { connections, net_names, pairs, shove, .. } = plan;
    let layers = narrowed(plan, limits);
    let mut field_stats = FieldStats::default();
    let mut necks: BTreeMap<usize, Value> = BTreeMap::new();
    let cancelled = || job.cancelled();
    let step = || {
        if let Some(progress) = progress {
            progress.step();
        }
    };

    let (tool, world_board) = match tool {
        Some(tool) => (tool, base_board.clone()),
        None => build_world(plan, base_board, inputs)?,
    };
    let mut main = Worlds::new(tool, inputs, world_board);
    if !*shove {
        main.untouchable = base_board.tracks.iter().map(BoardTrack::uuid).collect();
    }
    let mut log: Vec<Entry> = Vec::new();
    let mut failed: BTreeMap<usize, String> = BTreeMap::new();
    let mut passes = Vec::new();
    let mut spent: BTreeMap<usize, [u64; 2]> = BTreeMap::new();
    let mut stages: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    if let Some(before) = before {
        (log, failed, spent, stages, necks, field_stats) = (before.log, before.failed, before.spent, before.stages, before.necks, before.field);
        main.reset(log.iter().flat_map(|entry| entry.changes.clone()).collect()).map_err(CommandError::Refused)?;
    }

    let mut done: BTreeSet<usize> = log.iter().flat_map(|entry| entry.of.iter().copied()).chain(failed.keys().copied()).collect();
    let mut times: Vec<u64> = Vec::new();
    let mut pair_notes = Vec::new();
    if *pairs {
        for leg in match_pairs(connections, net_names) {
            if cancelled() {
                break;
            }
            if done.contains(&leg.p) || done.contains(&leg.n) {
                continue;
            }
            if [leg.p, leg.n].iter().any(|index| limits.get(index).is_some_and(|limit| limit.no_pair || limit.refused || limit.no_vias || !limit.banned.is_empty())) {
                continue;
            }
            let by_field = if plan.field { field_leg(&mut main, base_board, plan, &leg, &mut field_stats) } else { Err(String::new()) };
            let routed = match by_field {
                Ok(changes) => Ok(changes),
                Err(why) if plan.variants => route_leg(&mut main, base_board, connections, &leg, PnsMode::Walkaround).map_err(|plans| format!("{why}; {plans}")),
                Err(why) => Err(why),
            };
            match routed {
                Ok(changes) if !lands(&changes, &connections[leg.p], &connections[leg.n], &leg) => {
                    main.forget(&changes).map_err(CommandError::Refused)?;
                    pair_notes.push(json!({ "pair": [net_names[connections[leg.p].net as usize], net_names[connections[leg.n].net as usize]], "reason": "the pair ended on pads other than the open connections" }));
                }
                Ok(changes) => {
                    pair_notes.push(json!({ "pair": [net_names[connections[leg.p].net as usize], net_names[connections[leg.n].net as usize]], "skew_nm": skew_of(&changes, connections[leg.p].net, connections[leg.n].net) }));
                    done.insert(leg.p);
                    done.insert(leg.n);
                    log.push(Entry { of: vec![leg.p, leg.n], changes });
                }
                Err(reason) => pair_notes.push(json!({ "pair": [net_names[connections[leg.p].net as usize], net_names[connections[leg.n].net as usize]], "reason": reason })),
            }
        }
    }
    for index in (0..connections.len()).filter(|index| !done.contains(index)) {
        if cancelled() {
            break;
        }
        let limit = limits.get(&index);
        let before = pns_counters::get(Counter::CollisionPairs);
        let started = std::time::Instant::now();
        let routed = match limit {
            Some(limit) if limit.refused || layers[index].source.is_empty() || layers[index].target.is_empty() => Err(limit.because.clone()),
            _ => try_connection(&mut main, base_board, &connections[index], &layers[index], plan, PnsMode::Walkaround, &mut field_stats)
                .map_err(|reason| limit.map_or_else(|| reason.clone(), |limit| format!("{}; {reason}", limit.because))),
        };
        spent.entry(index).or_default()[0] += pns_counters::get(Counter::CollisionPairs) - before;
        match routed {
            Ok(changes) => log.push(Entry { of: vec![index], changes }),
            Err(reason) => {
                let neck = field_stats.neck.take();
                let rerouted = match neck.as_ref().and_then(neck_point) {
                    Some(at) if limit.is_none() => reroute_around(&mut main, base_board, plan, &layers, index, at, &mut log, &mut field_stats).map_err(CommandError::Refused)?,
                    _ => false,
                };
                if !rerouted {
                    stages.entry(index).or_default().push(format!("walkaround: {reason}"));
                    failed.insert(index, reason);
                    if let Some(neck) = neck {
                        necks.insert(index, neck);
                    }
                }
            }
        }
        times.push(started.elapsed().as_nanos() as u64);
        step();
    }
    times.sort_unstable();
    let quantile = |part: usize| times.get((times.len() * part / 100).min(times.len().saturating_sub(1))).map_or(0.0, |&ns| ns as f64 / 1e6);
    let per_connection = json!({ "median_ms": quantile(50), "p95_ms": quantile(95), "max_ms": quantile(100) });
    passes.push(json!({ "pass": "walkaround", "routed": log.iter().map(|entry| entry.of.len()).sum::<usize>(), "failed": failed.len(), "pairs": pair_notes }));

    if *shove && !failed.is_empty() {
        let waiting: Vec<usize> = failed.keys().copied().filter(|index| !limits.get(index).is_some_and(|limit| limit.refused)).collect();
        let mut routed = 0;
        for index in waiting {
            if cancelled() {
                break;
            }
            let before = pns_counters::get(Counter::CollisionPairs);
            let tried = try_connection(&mut main, base_board, &connections[index], &layers[index], plan, PnsMode::Shove, &mut field_stats);
            spent.entry(index).or_default()[1] += pns_counters::get(Counter::CollisionPairs) - before;
            match tried {
                Ok(changes) => {
                    log.push(Entry { of: vec![index], changes });
                    failed.remove(&index);
                    routed += 1;
                }
                Err(reason) => stages.entry(index).or_default().push(format!("shove: {reason}")),
            }
        }
        passes.push(json!({ "pass": "shove", "routed": routed }));
    }
    let keeps_its_world = *shove && !main.rebuilt;
    let tool = keeps_its_world.then_some(main.tool).and_then(|mut tool| tool.idle().then_some(tool));
    Ok(Laid { log, failed, passes, spent, stages, necks, field: field_stats, per_connection, tool })
}

pub(super) fn route(plan: &Plan, base_board: &Board, inputs: &RouterInputs, tool: Option<RouterTool>, job: &Job) -> Result<(Routed, Option<RouterTool>), CommandError> {
    let _deterministic = time_limit::deterministic();
    let Plan { connections, layers_for, net_names, explain: explains, .. } = plan;
    job.begin(connections.len());
    let mut limits: BTreeMap<usize, Limit> = BTreeMap::new();
    let mut laid = lay(plan, base_board, inputs, tool, &limits, None, Some(job), job)?;
    loop {
        let found = breaches(plan, base_board, inputs, &laid.log);
        let Some(first) = found.iter().map(|&(at, _)| at).min() else { break };
        laid.tool = None;
        if job.cancelled() {
            laid.log.truncate(first);
            continue;
        }
        if found.iter().any(|(_, breach)| breach.remedy == Remedy::Refuse) {
            refuse(&mut laid.log, &mut laid.failed, connections, &found);
            continue;
        }
        let mut limited = BTreeSet::new();
        for (at, breach) in &found {
            if limited.insert(*at) {
                limit(&mut limits, &laid.log[*at], breach);
            }
        }
        let again = laid.log[first..].iter().flat_map(|entry| entry.of.iter().copied()).min().unwrap_or(0);
        laid.log.truncate(first);
        laid.failed.retain(|&index, _| index < again);
        laid.stages.retain(|&index, _| index < again);
        laid.necks.retain(|&index, _| index < again);
        laid = lay(plan, base_board, inputs, None, &limits, Some(laid), None, job)?;
        laid.tool = None;
    }
    let Laid { log, failed, passes, spent, stages, necks, field: field_stats, per_connection, tool } = laid;
    let cancelled = || job.cancelled();

    let vias_placed = vias_in(&log);
    let routed: usize = log.iter().map(|entry| entry.of.len()).sum();
    let changes: Vec<BoardChange> = log.into_iter().flat_map(|entry| entry.changes).collect();
    let explained = if *explains && !failed.is_empty() { explain(inputs, base_board, &changes, connections, &failed) } else { BTreeMap::new() };
    let failures: Vec<Value> = failed
        .iter()
        .map(|(&index, reason)| {
            let connection = &connections[index];
            let work = spent.get(&index).copied().unwrap_or_default();
            let mut entry = json!({ "net": net_names[connection.net as usize], "at": [connection.from.x, connection.from.y], "to": [connection.to.x, connection.to.y], "reason": reason });
            if let Some(neck) = necks.get(&index) {
                entry["neck"] = neck.clone();
            }
            if *explains {
                entry["stages"] = json!(stages.get(&index).cloned().unwrap_or_default());
                entry["collision_pairs"] = json!({ "walkaround": work[0], "shove": work[1] });
                entry["escape"] = explained.get(&index).cloned().unwrap_or(Value::Null);
            }
            entry
        })
        .collect();
    let floor_length: i64 = connections.iter().map(|connection| octile_length(connection.from, connection.to)).sum();
    let floor_vias = layers_for.iter().filter(|layers| !layers.source.iter().any(|layer| layers.target.contains(layer))).count();
    let mut output = json!({ "routed": routed, "connections": connections.len(), "vias": vias_placed, "failed": failures, "passes": passes, "field": field_stats.json(), "floor": { "length_nm": floor_length, "vias": floor_vias }, "cancelled": cancelled() });
    if plan.timing {
        output["timing"] = json!({ "stages": field_stats.times(), "per_connection": per_connection });
    }
    Ok((Routed { changes, output }, tool))
}

fn lands(changes: &[BoardChange], p: &Connection, n: &Connection, leg: &super::pcb_route_pairs::PairLeg) -> bool {
    let ends = |net: i32, a: V2, b: V2| {
        let points: Vec<V2> = changes
            .iter()
            .filter_map(|change| match change {
                BoardChange::Add { item: BoardTrack::Track(track), .. } if track.net == net => Some([track.start, track.end]),
                _ => None,
            })
            .flatten()
            .collect();
        points.contains(&a) && points.contains(&b)
    };
    ends(p.net, p.from, p.to) && ends(n.net, leg.n_from, leg.n_to)
}
