use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde_json::{json, Value};

use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::board_connected_item::{Item, ItemRef};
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
use super::design::Design;
use super::job::Job;
use super::pcb_autoroute::selected_items;
use super::pcb_route_pairs::{match_pairs, route_leg, skew_of};
use super::pcb_route::{apply, command_tool, RouterInputs};
use super::CommandError;

pub(super) struct Worlds<'a> {
    pub(super) tool: RouterTool,
    inputs: &'a RouterInputs,
    base: Board,
    kept: Vec<BoardChange>,
    pub(super) rebuilt: bool,
}

impl<'a> Worlds<'a> {
    pub(super) fn new(tool: RouterTool, inputs: &'a RouterInputs, base: Board) -> Worlds<'a> {
        Worlds { tool, inputs, base, kept: Vec::new(), rebuilt: false }
    }

    pub(super) fn keep(&mut self, changes: &[BoardChange]) -> Result<(), String> {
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
const LONG_CONNECTION: i64 = 20_000_000;
const PAD_ERROR: i32 = 5_000;
const SITE_GRID: i32 = 250_000;
const SITE_STEPS: i32 = 8;
const SITE_SPACING: i32 = 750_000;
const SITES_PER_END: usize = 3;

pub(super) const AUTOROUTE: CommandDef = CommandDef {
    name: "board.autoroute",
    effects: &[],
    title: "Autoroute",
    description: "Routes the unrouted connections of the board, of the given nets, or of the given items, with KiCad's \
                  push-and-shove router, and keeps the board's design rules. Connections go shortest first. Each one is \
                  tried on every copper layer that both of its ends share, then with vias at free sites near its ends, \
                  outside the pads (one to the other layer, or two over a signal layer). Tracks \
                  and vias that were already there stay where they are, unless `shove` is on. The result does not depend on the machine or its load. All kept tracks are one undo step. \
                  The output gives the number routed, the vias placed, and for each connection that failed the net, the \
                  start point and the reason.",
    args: &[
        ArgDef::new("nets", ArgKind::Texts, "Net names: only connections of these nets are routed."),
        ArgDef::new("items", ArgKind::Ids, "Pads, footprints, tracks and vias: only connections that touch them are routed."),
        ArgDef::new("vias", ArgKind::Bool, "Try through vias: to change layers, and to pass under or over an obstacle.").default("true"),
        ArgDef::new("pairs", ArgKind::Bool, "Experimental. Route the two nets of a differential pair (names ending in +/-, P/N or _P/_N) together with KiCad's differential pair router, through generated waypoints and vias. A pair leg that cannot be placed costs seconds of search before its nets fall back to single routes.").default("false"),
        ArgDef::new("explain", ArgKind::Bool, "For each connection that failed, add the stage that gave up, the work spent, and whether the pad can be left on any layer and a via placed near either end.").default("false"),
        ArgDef::new("shove", ArgKind::Bool, "Retry the connections that still fail in shove mode, which may move tracks and vias that were already there, of any net.").default("false"),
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
struct Layers {
    source: Vec<PcbLayerId>,
    target: Vec<PcbLayerId>,
    middle: Vec<PcbLayerId>,
}

struct Entry {
    changes: Vec<BoardChange>,
    pair: bool,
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

fn free_sites(tool: &mut RouterTool, near: V2, toward: V2, net: i32, diameter: i32, drill: i32, ends: &[&Pad]) -> Vec<V2> {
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
        if in_a_pad || taken.iter().any(|before| (before.x - at.x).abs().max((before.y - at.y).abs()) < SITE_SPACING) || !tool.via_free(at, net_handle(net), diameter, drill) {
            continue;
        }
        taken.push(at);
        if taken.len() == SITES_PER_END {
            break;
        }
    }
    taken
}

fn hop_variants(tool: &mut RouterTool, board: &Board, connection: &Connection, layers: &Layers) -> Vec<Variant> {
    let (Some(&from_layer), Some(&to_layer)) = (layers.source.first(), layers.target.first()) else { return Vec::new() };
    tool.reset_sizes();
    tool.set_active_layer(from_layer);
    if tool.start(connection.from, net_handle(connection.net)).is_err() {
        tool.abort();
        return Vec::new();
    }
    let (_, diameter, drill) = tool.route_sizes();
    tool.abort();
    let ends: Vec<&Pad> = [connection.source, connection.target]
        .into_iter()
        .filter_map(|item| match board.item(item) {
            Item::Pad(pad) => Some(pad),
            _ => None,
        })
        .collect();
    let near_end = free_sites(tool, connection.to, connection.from, connection.net, diameter, drill, &ends);
    let near_start = free_sites(tool, connection.from, connection.to, connection.net, diameter, drill, &ends);
    let mut found = Vec::new();
    if direct_variants(layers).next().is_none() {
        found.extend(near_end.iter().chain(&near_start).map(|&at| Variant { layer: from_layer, hops: [Some(Hop { at, to: to_layer }), None] }));
    }
    for (first, second) in [(0, 0), (1, 1), (0, 1), (1, 0)] {
        let (Some(&a), Some(&b)) = (near_start.get(first), near_end.get(second)) else { continue };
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

fn try_connection(worlds: &mut Worlds, board: &Board, connection: &Connection, layers: &Layers, vias: bool, mode: PnsMode) -> Result<Vec<BoardChange>, String> {
    let work_start = pns_counters::get(Counter::CollisionPairs);
    let mut reason = "the connection has no layer to route on".to_string();
    let mut queue: VecDeque<Variant> = direct_variants(layers).collect();
    let mut hops_left = vias;
    loop {
        let Some(variant) = queue.pop_front() else {
            if !std::mem::take(&mut hops_left) {
                break;
            }
            queue.extend(hop_variants(&mut worlds.tool, board, connection, layers));
            worlds.clean()?;
            continue;
        };
        if pns_counters::get(Counter::CollisionPairs) - work_start > WORK_PER_CONNECTION {
            return Err(format!("{reason}; the search budget is spent"));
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
    Err(reason)
}

fn apply_to_board(board: &mut Board, changes: &[BoardChange]) {
    for change in changes {
        match change {
            BoardChange::Add { item, .. } => board.tracks.push(item.clone()),
            BoardChange::Remove(uuid) => board.tracks.retain(|track| track.uuid() != *uuid),
            BoardChange::Modify(item) => {
                if let Some(slot) = board.tracks.iter_mut().find(|track| track.uuid() == item.uuid()) {
                    *slot = item.clone();
                }
            }
            BoardChange::MoveFootprint { .. } => {}
        }
    }
}

fn vias_in(log: &[Entry]) -> usize {
    log.iter().flat_map(|entry| &entry.changes).filter(|change| matches!(change, BoardChange::Add { item: BoardTrack::Via(_), .. })).count()
}

pub(super) struct Plan {
    connections: Vec<Connection>,
    layers_for: Vec<Layers>,
    net_names: Vec<String>,
    vias: bool,
    pairs: bool,
    shove: bool,
    explain: bool,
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
        let edges = design.connectivity().ok_or_else(no_board)?.unconnected_edges();
        let connections = connections(&edges, &nets, &items);
        let middle = signal_layers(board);
        let layers_for = connections.iter().map(|connection| Layers { source: layers_of(board, connection.source), target: layers_of(board, connection.target), middle: middle.clone() }).collect();
        Ok(Plan { connections, layers_for, net_names: board.nets.clone(), vias: args.bool("vias"), pairs: args.bool("pairs"), shove: args.bool("shove"), explain: args.bool("explain") })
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
    let tool = command_tool(commit)?;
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

pub(super) fn route(plan: &Plan, base_board: &Board, inputs: &RouterInputs, tool: RouterTool, job: &Job) -> Result<(Routed, Option<RouterTool>), CommandError> {
    let _deterministic = time_limit::deterministic();
    let Plan { connections, layers_for, net_names, vias, pairs, shove, explain: explains } = plan;
    let (vias, shove) = (*vias, *shove);
    job.begin(connections.len());
    let cancelled = || job.cancelled();
    let step = || job.step();

    let mut main = Worlds::new(tool, inputs, base_board.clone());
    let mut log: Vec<Entry> = Vec::new();
    let mut failed: BTreeMap<usize, String> = BTreeMap::new();
    let mut passes = Vec::new();
    let mut spent: BTreeMap<usize, [u64; 2]> = BTreeMap::new();
    let mut stages: BTreeMap<usize, Vec<String>> = BTreeMap::new();

    let mut done: BTreeSet<usize> = BTreeSet::new();
    let mut pair_notes = Vec::new();
    if *pairs {
        for leg in match_pairs(connections, net_names) {
            match route_leg(&mut main, base_board, connections, &leg, PnsMode::Walkaround) {
                Ok(changes) if !lands(&changes, &connections[leg.p], &connections[leg.n], &leg) => {
                    main.forget(&changes).map_err(CommandError::Refused)?;
                    pair_notes.push(json!({ "pair": [net_names[connections[leg.p].net as usize], net_names[connections[leg.n].net as usize]], "reason": "the pair ended on pads other than the open connections" }));
                }
                Ok(changes) => {
                    pair_notes.push(json!({ "pair": [net_names[connections[leg.p].net as usize], net_names[connections[leg.n].net as usize]], "skew_nm": skew_of(&changes, connections[leg.p].net, connections[leg.n].net) }));
                    done.insert(leg.p);
                    done.insert(leg.n);
                    log.push(Entry { changes, pair: true });
                }
                Err(reason) => pair_notes.push(json!({ "pair": [net_names[connections[leg.p].net as usize], net_names[connections[leg.n].net as usize]], "reason": reason })),
            }
        }
    }
    let mut attempted = done.len();
    for index in (0..connections.len()).filter(|index| !done.contains(index)) {
        if cancelled() {
            break;
        }
        attempted += 1;
        let before = pns_counters::get(Counter::CollisionPairs);
        let routed = try_connection(&mut main, base_board, &connections[index], &layers_for[index], vias, PnsMode::Walkaround);
        spent.entry(index).or_default()[0] += pns_counters::get(Counter::CollisionPairs) - before;
        match routed {
            Ok(changes) => log.push(Entry { changes, pair: false }),
            Err(reason) => {
                stages.entry(index).or_default().push(format!("walkaround: {reason}"));
                failed.insert(index, reason);
            }
        }
        step();
    }
    passes.push(json!({ "pass": "walkaround", "routed": done.len() + log.iter().filter(|entry| !entry.pair).count(), "failed": failed.len(), "pairs": pair_notes }));

    let mut final_tool = if shove && !failed.is_empty() {
        let mut shoving = main;
        let waiting: Vec<usize> = failed.keys().copied().collect();
        let mut routed = 0;
        for index in waiting {
            if cancelled() {
                break;
            }
            let before = pns_counters::get(Counter::CollisionPairs);
            let tried = try_connection(&mut shoving, base_board, &connections[index], &layers_for[index], vias, PnsMode::Shove);
            spent.entry(index).or_default()[1] += pns_counters::get(Counter::CollisionPairs) - before;
            match tried {
                Ok(changes) => {
                    log.push(Entry { changes, pair: false });
                    failed.remove(&index);
                    routed += 1;
                }
                Err(reason) => stages.entry(index).or_default().push(format!("shove: {reason}")),
            }
        }
        passes.push(json!({ "pass": "shove", "routed": routed }));
        (!shoving.rebuilt).then_some(shoving.tool)
    } else {
        (!main.rebuilt).then_some(main.tool)
    };

    let vias_placed = vias_in(&log);
    let log_for_explain: Vec<BoardChange> = if *explains && !failed.is_empty() { log.iter().flat_map(|entry| entry.changes.clone()).collect() } else { Vec::new() };
    let routed = attempted - failed.len();
    let changes: Vec<BoardChange> = log.into_iter().flat_map(|entry| entry.changes).collect();
    let tool = final_tool.and_then(|mut tool| tool.idle().then_some(tool));
    let explained = if *explains && !failed.is_empty() { explain(inputs, base_board, &log_for_explain, connections, &failed) } else { BTreeMap::new() };
    let failures: Vec<Value> = failed
        .iter()
        .map(|(&index, reason)| {
            let connection = &connections[index];
            let work = spent.get(&index).copied().unwrap_or_default();
            let mut entry = json!({ "net": net_names[connection.net as usize], "at": [connection.from.x, connection.from.y], "to": [connection.to.x, connection.to.y], "reason": reason });
            if *explains {
                entry["stages"] = json!(stages.get(&index).cloned().unwrap_or_default());
                entry["collision_pairs"] = json!({ "walkaround": work[0], "shove": work[1] });
                entry["escape"] = explained.get(&index).cloned().unwrap_or(Value::Null);
            }
            entry
        })
        .collect();
    let output = json!({ "routed": routed, "connections": connections.len(), "vias": vias_placed, "failed": failures, "passes": passes, "cancelled": cancelled() });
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

const ESCAPE_REACH: f64 = 800_000.0;
const VIA_REACH: i32 = 1_500_000;
const VIA_GRID: i32 = 250_000;

fn explain(inputs: &RouterInputs, base: &Board, kept: &[BoardChange], connections: &[Connection], failed: &BTreeMap<usize, String>) -> BTreeMap<usize, Value> {
    let mut board = base.clone();
    apply_to_board(&mut board, kept);
    let Ok(mut tool) = inputs.build(&board) else { return BTreeMap::new() };
    tool.use_command_settings();
    let copper = board.enabled_layers.cu_stack();
    let mut found = BTreeMap::new();
    for &index in failed.keys() {
        let connection = &connections[index];
        let net = net_handle(connection.net);
        let layers = layers_of(&board, connection.source);
        tool.reset_sizes();
        tool.set_active_layer(layers.first().copied().unwrap_or(copper[0]));
        let started = tool.start(connection.from, net).is_ok();
        let (width, diameter, drill) = tool.route_sizes();
        tool.abort();
        if !started {
            found.insert(index, json!({ "pad_start": false }));
            continue;
        }
        let mut ends = Vec::new();
        for (at, item) in [(connection.from, connection.source), (connection.to, connection.target)] {
            let pad_layers = layers_of(&board, item);
            let mut free_layers = Vec::new();
            for &layer in &pad_layers {
                let open = (0..8).any(|k| {
                    let angle = f64::from(k) * std::f64::consts::FRAC_PI_4;
                    let to = V2::new((f64::from(at.x) + ESCAPE_REACH * angle.cos()).round() as i32, (f64::from(at.y) + ESCAPE_REACH * angle.sin()).round() as i32);
                    tool.segment_free(at, to, layer, net, width)
                });
                if open {
                    free_layers.push(layer.0);
                }
            }
            let mut via_sites = 0;
            let mut dx = -VIA_REACH;
            while dx <= VIA_REACH {
                let mut dy = -VIA_REACH;
                while dy <= VIA_REACH {
                    if tool.via_free(V2::new(at.x + dx, at.y + dy), net, diameter, drill) {
                        via_sites += 1;
                    }
                    dy += VIA_GRID;
                }
                dx += VIA_GRID;
            }
            ends.push(json!({ "escape_layers": free_layers, "pad_layers": pad_layers.iter().map(|layer| layer.0).collect::<Vec<_>>(), "via_sites": via_sites }));
        }
        found.insert(index, json!({ "start": ends[0], "end": ends[1] }));
    }
    found
}
