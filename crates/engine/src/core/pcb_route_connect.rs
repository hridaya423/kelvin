use serde_json::{json, Value};

use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::board_connected_item::{Item, ItemRef};
use crate::pcb::layer::PcbLayerId;
use crate::pcb::pad::Pad;
use crate::pcb::track::BoardTrack;
use crate::router::pns_kicad_iface::{net_handle, BoardChange};
use crate::router::pns_routing_settings::PnsMode;
use crate::router::pns_via::ViaType;
use crate::router::router_tool::{LayerEvent, RouterTool};

use super::pcb_route_auto::{Connection, Layers, Plan, Worlds, PAD_ERROR};
use super::pcb_route_field::{self as field, Waypoint};
use super::pcb_route_limits::{ViaBan, written};

const END_TRIM: i64 = 400_000;
const PINCH_ROUNDS: usize = 4;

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

fn follow(tool: &mut RouterTool, nets: &[String], connection: &Connection, start_layer: PcbLayerId, points: &[Waypoint], on_target: &dyn Fn(V2) -> bool, stuck: &mut Option<V2>) -> Result<(), String> {
    tool.set_active_layer(start_layer);
    tool.start(connection.from, net_handle(connection.net)).map_err(|failure| failure.reason)?;
    let snap = |tool: &mut RouterTool, on: bool| {
        tool.change_settings(|settings| {
            settings.snap_to_pads = on;
            settings.snap_to_tracks = on;
        });
    };
    snap(tool, false);
    let mut last_via = None;
    for point in points {
        tool.move_to(point.at);
        if let Some(failure) = tool.head_failure() {
            snap(tool, true);
            stuck.get_or_insert(last_via.unwrap_or(point.at));
            return Err(format!("{} at ({:.3}, {:.3}) mm, on the way to ({:.3}, {:.3}) mm{}", failure.reason, f64::from(failure.at.x) / 1e6, f64::from(failure.at.y) / 1e6, f64::from(point.at.x) / 1e6, f64::from(point.at.y) / 1e6, in_the_way(nets, &failure)));
        }
        if let Some(to) = point.via_to {
            last_via = Some(point.at);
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
    pub(super) ripped: usize,
    lay_ns: u64,
    pub(super) neck: Option<Value>,
    pub(super) narrow: Option<(Option<PcbLayerId>, V2)>,
    pub(super) rips: Vec<Value>,
    work: field::Work,
    tiles: field::TileStore,
}

impl FieldStats {
    pub(super) fn json(&self) -> Value {
        json!({
            "searched": self.searched, "found": self.found, "laid": self.laid, "vias_planned": self.vias, "through_tight_cells": self.tight, "ripped": self.ripped, "rips": self.rips,
            "cells_expanded": self.work.expanded, "tiles": self.work.tiles, "obstacles": self.work.obstacles, "cells_stamped": self.work.stamped,
        })
    }

    pub(super) fn times(&self) -> Value {
        json!({ "stamp_ms": self.work.stamp_ns as f64 / 1e6, "search_ms": self.work.search_ns as f64 / 1e6, "lay_ms": self.lay_ns as f64 / 1e6 })
    }
}

pub(super) fn field_route(worlds: &mut Worlds, board: &Board, connection: &Connection, layers: &Layers, plan: &Plan, stats: &mut FieldStats) -> Result<Vec<BoardChange>, String> {
    let mut every = field_layers(layers);
    let quiet: Vec<PcbLayerId> = every.iter().copied().filter(|layer| !layers.planes.contains(layer) || layers.source == [*layer] || layers.target == [*layer]).collect();
    let shared: Vec<PcbLayerId> = layers.source.iter().copied().filter(|layer| layers.target.contains(layer) && !every.contains(layer)).collect();
    every.extend(shared);
    every.sort_by_key(|layer| layer.0);
    let first = route_on(worlds, board, connection, layers, quiet.clone(), plan, stats);
    if first.is_ok() || every == quiet {
        return first;
    }
    let neck = stats.neck.clone();
    let second = route_on(worlds, board, connection, layers, every, plan, stats);
    if second.is_ok() {
        return second;
    }
    stats.neck = neck;
    first
}

fn route_on(worlds: &mut Worlds, board: &Board, connection: &Connection, layers: &Layers, route_layers: Vec<PcbLayerId>, plan: &Plan, stats: &mut FieldStats) -> Result<Vec<BoardChange>, String> {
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
    let source_pad = source_pad.filter(|pad| pad.hit_test(connection.from, 0, PAD_ERROR));
    let target_pad = target_pad.filter(|pad| pad.hit_test(connection.to, 0, PAD_ERROR));
    let ban = ViaBan::of(board, &worlds.kept, diameter, drill, worlds.tool.hole_to_hole_min());
    let no_via = |at: V2| !ban.clear(at) || pads.iter().any(|&(pad, reach)| (at.x - pad.pos.x).abs() <= reach && (at.y - pad.pos.y).abs() <= reach && pad.hit_test(at, diameter / 2, PAD_ERROR));
    let on_source = |at: V2| source_pad.is_some_and(|pad| pad.hit_test(at, 0, PAD_ERROR));
    let on_target = |at: V2| target_pad.is_some_and(|pad| pad.hit_test(at, 0, PAD_ERROR));
    let by_the_end = |at: V2| on_target(at) || i64::from(at.x - connection.to.x).abs().max(i64::from(at.y - connection.to.y).abs()) < END_TRIM;
    let at_end = |at: V2| on_source(at) || by_the_end(at);
    let world = field::WorldStamp::of(&worlds.kept);
    let request = field::Request { world, no_via: &no_via, partner: None, net: net_handle(connection.net), from: connection.from, to: connection.to, source: layers.source.clone(), target: layers.target.clone(), layers: route_layers, width, diameter, drill, vias: layers.vias, via_cost: plan.via_cost, at_end: &at_end, bias: layers.bias.as_ref() };
    stats.searched += 1;
    stats.neck = None;
    let mut reasons: Vec<String> = Vec::new();
    let mut closed = Vec::new();
    let mut widest: Option<field::Neck> = None;
    let mut stuck = None;
    let (mut strict, mut rounds, mut guessed) = (false, 0, false);
    loop {
        let found = match field::search(&mut worlds.tool, &request, strict, &closed, &mut stats.tiles) {
            Ok(found) => found,
            Err(blocked) if !strict && !guessed => {
                stats.work.add(blocked.work);
                let Some(neck) = widest.or(blocked.neck) else { return Err(blocked.reason) };
                return Err(neck_report(board, &neck, (width, diameter, drill), stats));
            }
            Err(blocked) if !strict => {
                stats.work.add(blocked.work);
                strict = true;
                continue;
            }
            Err(blocked) => {
                stats.work.add(blocked.work);
                let short = blocked.neck.map_or_else(String::new, |neck| format!(": the widest way is {} um short at ({:.3}, {:.3}) mm", (999 - neck.slack) / 1000, f64::from(neck.at.x) / 1e6, f64::from(neck.at.y) / 1e6));
                reasons.push(format!("with margin: no path{short}"));
                break;
            }
        };
        stats.work.add(found.work);
        let near_end = |point: &Waypoint| point.via_to.is_none() && by_the_end(point.at);
        let first = found.points.iter().take_while(|point| point.via_to.is_none() && on_source(point.at)).count();
        let kept = found.points.len() - found.points[first..].iter().rev().take_while(|point| near_end(point)).count();
        let started = std::time::Instant::now();
        for points in [&found.points[first..kept], &found.points[first..], &found.points[..]] {
            worlds.tool.reset_sizes();
            worlds.tool.set_mode(PnsMode::Walkaround);
            let outcome = follow(&mut worlds.tool, &board.nets, connection, found.start_layer, points, &on_target, &mut stuck);
            worlds.tool.change_settings(|settings| {
                settings.snap_to_pads = true;
                settings.snap_to_tracks = true;
            });
            match outcome {
                Ok(()) => {
                    let changes = worlds.tool.take_changes();
                    if changes.iter().filter_map(written).any(|item| matches!(item, BoardTrack::Via(via) if no_via(via.pos))) {
                        reasons.push("the router moved a via to a place that takes none".to_string());
                        worlds.discard()?;
                        continue;
                    }
                    worlds.keep(&changes)?;
                    stats.found += 1;
                    stats.laid += 1;
                    stats.vias += found.vias;
                    stats.tight += found.tight;
                    stats.lay_ns += started.elapsed().as_nanos() as u64;
                    return Ok(changes);
                }
                Err(why) => {
                    reasons.push(if strict { format!("with margin: {why}") } else { why });
                    worlds.clean()?;
                }
            }
        }
        stats.lay_ns += started.elapsed().as_nanos() as u64;
        if strict {
            break;
        }
        rounds += 1;
        if found.band.is_empty() || rounds > PINCH_ROUNDS {
            strict = true;
            continue;
        }
        if found.pinches.is_empty() {
            guessed = true;
            closed.extend_from_slice(&found.band);
        }
        for pinch in &found.pinches {
            closed.push(pinch.cell);
            if widest.is_none_or(|neck| pinch.neck.slack > neck.slack) {
                widest = Some(pinch.neck);
            }
        }
    }
    stats.found += 1;
    stats.narrow = stuck.map(|at| (None, at));
    reasons.dedup();
    Err(format!("the router could not lay the path of the field search: {}", reasons.join("; ")))
}

fn neck_report(board: &Board, neck: &field::Neck, (width, diameter, drill): (i32, i32, i32), stats: &mut FieldStats) -> String {
    let what = if neck.layer.is_some() { format!("a {} um track", width / 1000) } else { format!("a via of {} um with a {} um hole", diameter / 1000, drill / 1000) };
    let place = neck.layer.map_or_else(String::new, |layer| format!(" on {}", board.layer_name(layer)));
    let short = (999 - neck.slack) / 1000;
    let by = neck.blocker.map_or_else(String::new, |blocker| {
        let name = usize::try_from(blocker.net).ok().and_then(|net| board.nets.get(net)).map_or("an item without a net", |name| name.as_str());
        format!(": {name} is {} um away and the rules need {} um", blocker.gap / 1000, blocker.needed / 1000)
    });
    stats.narrow = Some((neck.layer, neck.at));
    stats.neck = Some(json!({
        "at": [neck.at.x, neck.at.y], "layer": neck.layer.map(|layer| board.layer_name(layer)), "via": neck.layer.is_none(), "short_nm": -neck.slack, "proven": neck.proven,
        "blocker_net": neck.blocker.and_then(|blocker| usize::try_from(blocker.net).ok()).and_then(|net| board.nets.get(net)), "gap_nm": neck.blocker.map(|blocker| blocker.gap), "needed_nm": neck.blocker.map(|blocker| blocker.needed),
    }));
    format!(
        "no path: the widest way to the end is {short} um too narrow for {what} at ({:.3}, {:.3}) mm{place}{by}{}",
        f64::from(neck.at.x) / 1e6,
        f64::from(neck.at.y) / 1e6,
        if neck.proven { "" } else { "; not proven at this search pitch" }
    )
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

pub(super) fn field_leg(worlds: &mut Worlds, board: &Board, plan: &Plan, leg: &super::pcb_route_pairs::PairLeg, stats: &mut FieldStats) -> Result<Vec<BoardChange>, String> {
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
    let world = field::WorldStamp::of(&worlds.kept);
    let request = field::Request { world, no_via: &no_via, net: net_handle(p.net), partner: Some(net_handle(n.net)), from, to, source: layers.source.clone(), target: layers.target.clone(), layers: route_layers, width: 2 * width + gap, diameter: pair_via, drill: via + via_gap + drill, vias: plan.vias, via_cost: plan.via_cost, at_end: &|_| true, bias: None };
    stats.searched += 1;
    let found = match field::search(&mut worlds.tool, &request, false, &[], &mut stats.tiles) {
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
