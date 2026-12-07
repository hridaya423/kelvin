use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};

use crate::geom::seg::Seg;
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::board_connected_item::ItemRef;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::track::BoardTrack;
use crate::project::layer_pairs::LayerPair;
use crate::router::pns_counters::{self, Counter};
use crate::router::pns_kicad_iface::{net_handle, BoardChange};
use crate::router::pns_routing_settings::PnsMode;
use crate::router::pns_via::ViaType;
use crate::router::router_tool::{LayerEvent, RouterTool};
use crate::router::time_limit;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::pcb_autoroute::selected_items;
use super::pcb_route_pairs::{match_pairs, route_leg, skew_of};
use super::pcb_route::{apply, command_tool, finish_command, RouterInputs};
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

    pub(super) fn keep(&mut self, changes: &[BoardChange]) {
        self.kept.extend_from_slice(changes);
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

const CORRIDOR: i64 = 1_500_000;
const BLOCKERS_PER_RIPUP: usize = 3;
const WORK_PER_CONNECTION: u64 = 1_500_000;
const WORK_FOR_RIPUP: u64 = 60_000_000;
const WAYPOINT_BACKOFF: i64 = 1_800_000;

pub(super) const AUTOROUTE: CommandDef = CommandDef {
    name: "board.autoroute",
    effects: &[],
    title: "Autoroute",
    description: "Routes the unrouted connections of the board, of the given nets, or of the given items, with KiCad's \
                  push-and-shove router, and keeps the board's design rules. Connections go shortest first. Each one is \
                  tried on every copper layer that both of its ends share, and then with a through via at its start; a \
                  connection that fails is retried after other connections are ripped up and routed again around it \
                  (`ripup` rounds), and last in shove mode, which may move tracks that the run laid and tracks that were \
                  already there. The result does not depend on the machine or its load. All kept tracks are one undo step. \
                  The output gives the number routed, the vias placed, and for each connection that failed the net, the \
                  start point and the reason.",
    args: &[
        ArgDef::new("nets", ArgKind::Texts, "Net names: only connections of these nets are routed."),
        ArgDef::new("items", ArgKind::Ids, "Pads, footprints, tracks and vias: only connections that touch them are routed."),
        ArgDef::new("vias", ArgKind::Bool, "Try a through via at the start of a connection.").default("true"),
        ArgDef::new("ripup", ArgKind::Integer, "Rounds of rip-up and reroute for connections that failed.").default("2"),
        ArgDef::new("pairs", ArgKind::Bool, "Experimental. Route the two nets of a differential pair (names ending in +/-, P/N or _P/_N) together with KiCad's differential pair router, through generated waypoints and vias. A pair leg that cannot be placed costs seconds of search before its nets fall back to single routes.").default("false"),
        ArgDef::new("explain", ArgKind::Bool, "For each connection that failed, add the stage that gave up, the work spent, and whether the pad can be left on any layer and a via placed near either end.").default("false"),
        ArgDef::new("shove", ArgKind::Bool, "Retry the connections that still fail in shove mode.").default("true"),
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
struct Variant {
    layer: PcbLayerId,
    via_to: Option<PcbLayerId>,
    back: bool,
}

struct Entry {
    connection: usize,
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

fn variants(board: &Board, connection: &Connection, vias: bool) -> Vec<Variant> {
    let source = layers_of(board, connection.source);
    let target = layers_of(board, connection.target);
    let mut found: Vec<Variant> = source.iter().filter(|layer| target.contains(layer)).map(|&layer| Variant { layer, via_to: None, back: false }).collect();
    if vias {
        for &layer in &source {
            for &other in target.iter().filter(|&&other| other != layer) {
                found.push(Variant { layer, via_to: Some(other), back: false });
            }
        }
        let copper = board.enabled_layers.cu_stack();
        for &layer in &source {
            for &other in copper.iter().filter(|&&other| other != layer) {
                found.push(Variant { layer, via_to: Some(other), back: true });
            }
        }
    }
    found
}

fn waypoint(connection: &Connection) -> Option<V2> {
    let (dx, dy) = (f64::from(connection.to.x - connection.from.x), f64::from(connection.to.y - connection.from.y));
    let length = dx.hypot(dy);
    if length < (WAYPOINT_BACKOFF * 2) as f64 {
        return None;
    }
    let back = WAYPOINT_BACKOFF as f64 / length;
    Some(V2::new((f64::from(connection.to.x) - dx * back).round() as i32, (f64::from(connection.to.y) - dy * back).round() as i32))
}

fn start_variant(tool: &mut RouterTool, connection: &Connection, variant: &Variant) -> Result<(), String> {
    tool.set_active_layer(variant.layer);
    if let Some(other) = variant.via_to {
        tool.set_layer_pair(LayerPair::new(variant.layer, other));
        tool.layer_event(LayerEvent::Via { via_type: ViaType::Through, select_layer: None }).map_err(|failure| failure.reason)?;
    }
    tool.start(connection.from, net_handle(connection.net)).map_err(|failure| failure.reason)
}

fn finish_variant(tool: &mut RouterTool, connection: &Connection, variant: &Variant) -> Result<(), String> {
    if variant.back {
        let Some(point) = waypoint(connection) else { return Err("the connection is too short for two vias".to_string()) };
        tool.move_to(point);
        if let Some(failure) = tool.head_failure() {
            return Err(failure.reason);
        }
        tool.layer_event(LayerEvent::Via { via_type: ViaType::Through, select_layer: None }).map_err(|failure| failure.reason)?;
        tool.fix(point);
    }
    tool.route_to(connection.to).map_err(|failure| failure.reason)
}

fn try_connection(worlds: &mut Worlds, connection: &Connection, variants: &[Variant], mode: PnsMode) -> Result<Vec<BoardChange>, String> {
    let work_start = pns_counters::get(Counter::CollisionPairs);
    let mut reason = "the connection has no layer to route on".to_string();
    for variant in variants {
        if pns_counters::get(Counter::CollisionPairs) - work_start > WORK_PER_CONNECTION {
            return Err(format!("{reason}; the search budget is spent"));
        }
        worlds.tool.reset_sizes();
        worlds.tool.set_mode(mode);
        let attempt = start_variant(&mut worlds.tool, connection, variant).and_then(|()| finish_variant(&mut worlds.tool, connection, variant));
        match attempt {
            Ok(()) => {
                let changes = worlds.tool.take_changes();
                worlds.keep(&changes);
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

fn replay(board: &Board, log: &[Entry], skip: &BTreeSet<usize>) -> Board {
    let mut scratch = board.clone();
    for entry in log.iter().filter(|entry| !skip.contains(&entry.connection)) {
        apply_to_board(&mut scratch, &entry.changes);
    }
    scratch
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

fn track_segments(entry: &Entry) -> impl Iterator<Item = Seg> + '_ {
    entry.changes.iter().filter_map(|change| match change {
        BoardChange::Add { item: BoardTrack::Track(track), .. } => Some(Seg::new(track.start, track.end)),
        BoardChange::Add { item: BoardTrack::Via(via), .. } => Some(Seg::new(via.pos, via.pos)),
        _ => None,
    })
}

fn blockers(log: &[Entry], connections: &[Connection], failed: usize) -> Vec<usize> {
    let line = Seg::new(connections[failed].from, connections[failed].to);
    let mut scored: Vec<(usize, usize)> = log
        .iter()
        .filter(|entry| connections[entry.connection].net != connections[failed].net)
        .filter(|entry| !entry.pair && entry.changes.iter().all(|change| matches!(change, BoardChange::Add { .. })))
        .filter_map(|entry| {
            let near = track_segments(entry).filter(|seg| seg.squared_distance_seg(&line) <= CORRIDOR * CORRIDOR).count();
            (near > 0).then_some((near, entry.connection))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().take(BLOCKERS_PER_RIPUP).map(|(_, connection)| connection).collect()
}

fn vias_in(log: &[Entry]) -> usize {
    log.iter().flat_map(|entry| &entry.changes).filter(|change| matches!(change, BoardChange::Add { item: BoardTrack::Via(_), .. })).count()
}

fn autoroute(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let _deterministic = time_limit::deterministic();
    let board = commit.design().pcb();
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
    let edges = commit.design().connectivity().ok_or_else(|| CommandError::Refused("the design has no board".to_string()))?.unconnected_edges();
    let board = commit.design().pcb();
    let connections = connections(&edges, &nets, &items);
    let net_names = board.nets.clone();
    let vias = args.bool("vias");
    let ripup = args.int("ripup").clamp(0, 8) as usize;
    let shove = args.bool("shove");
    let variants_of: Vec<Vec<Variant>> = connections.iter().map(|connection| variants(board, connection, vias)).collect();
    let base = board.clone();
    let base_board = &base;
    let job = commit.job();
    if let Some(job) = &job {
        job.begin(connections.len());
    }
    let cancelled = || job.as_ref().is_some_and(|job| job.cancelled());
    let step = || {
        if let Some(job) = &job {
            job.step();
        }
    };

    let inputs = RouterInputs::of(commit.design(), commit.project(), None, None);
    let mut main = Worlds::new(command_tool(commit)?, &inputs, base.clone());
    let mut log: Vec<Entry> = Vec::new();
    let mut failed: BTreeMap<usize, String> = BTreeMap::new();
    let mut passes = Vec::new();
    let mut diverged = false;
    let mut spent: BTreeMap<usize, [u64; 3]> = BTreeMap::new();
    let mut stages: BTreeMap<usize, Vec<String>> = BTreeMap::new();

    let mut done: BTreeSet<usize> = BTreeSet::new();
    let mut pair_notes = Vec::new();
    if args.bool("pairs") {
        for leg in match_pairs(&connections, &net_names) {
            match route_leg(&mut main, base_board, &connections, &leg, PnsMode::Walkaround) {
                Ok(changes) if !lands(&changes, &connections[leg.p], &connections[leg.n], &leg) => {
                    main.forget(&changes).map_err(CommandError::Refused)?;
                    pair_notes.push(json!({ "pair": [net_names[connections[leg.p].net as usize], net_names[connections[leg.n].net as usize]], "reason": "the pair ended on pads other than the open connections" }));
                }
                Ok(changes) => {
                    pair_notes.push(json!({ "pair": [net_names[connections[leg.p].net as usize], net_names[connections[leg.n].net as usize]], "skew_nm": skew_of(&changes, connections[leg.p].net, connections[leg.n].net) }));
                    done.insert(leg.p);
                    done.insert(leg.n);
                    log.push(Entry { connection: leg.p, changes, pair: true });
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
        let routed = try_connection(&mut main, &connections[index], &variants_of[index], PnsMode::Walkaround);
        spent.entry(index).or_default()[0] += pns_counters::get(Counter::CollisionPairs) - before;
        match routed {
            Ok(changes) => log.push(Entry { connection: index, changes, pair: false }),
            Err(reason) => {
                stages.entry(index).or_default().push(format!("walkaround: {reason}"));
                failed.insert(index, reason);
            }
        }
        step();
    }
    passes.push(json!({ "pass": "walkaround", "routed": done.len() + log.iter().filter(|entry| !entry.pair).count(), "failed": failed.len(), "pairs": pair_notes }));

    let ripup_start = pns_counters::get(Counter::CollisionPairs);
    'rounds: for round in 0..ripup {
        if failed.is_empty() {
            break;
        }
        let mut accepted = 0;
        let waiting: Vec<usize> = failed.keys().copied().collect();
        for index in waiting {
            if pns_counters::get(Counter::CollisionPairs) - ripup_start > WORK_FOR_RIPUP {
                break 'rounds;
            }
            let chosen = blockers(&log, &connections, index);
            if chosen.is_empty() {
                continue;
            }
            let skip: BTreeSet<usize> = chosen.iter().copied().collect();
            let scratch = replay(&base, &log, &skip);
            let mut trial = Worlds::new(inputs.build(&scratch).map_err(|error| CommandError::Refused(error.to_string()))?, &inputs, scratch);
            trial.tool.use_command_settings();
            diverged = true;
            let before = pns_counters::get(Counter::CollisionPairs);
            let tried = try_connection(&mut trial, &connections[index], &variants_of[index], PnsMode::Walkaround);
            spent.entry(index).or_default()[1] += pns_counters::get(Counter::CollisionPairs) - before;
            let Ok(first) = tried else { continue };
            let mut entries = vec![Entry { connection: index, changes: first, pair: false }];
            let mut order = chosen.clone();
            order.sort_by_key(|&connection| (connections[connection].length, connection));
            let mut all = true;
            for connection in order {
                match try_connection(&mut trial, &connections[connection], &variants_of[connection], PnsMode::Walkaround) {
                    Ok(changes) => entries.push(Entry { connection, changes, pair: false }),
                    Err(_) => {
                        all = false;
                        break;
                    }
                }
            }
            if !all {
                continue;
            }
            log.retain(|entry| !skip.contains(&entry.connection));
            log.extend(entries);
            failed.remove(&index);
            accepted += 1;
        }
        passes.push(json!({ "pass": "ripup", "round": round + 1, "routed": accepted }));
        if accepted == 0 {
            break;
        }
    }

    let mut final_tool = None;
    if shove && !failed.is_empty() {
        let mut shoving = if diverged {
            let scratch = replay(&base, &log, &BTreeSet::new());
            let mut worlds = Worlds::new(inputs.build(&scratch).map_err(|error| CommandError::Refused(error.to_string()))?, &inputs, scratch);
            worlds.tool.use_command_settings();
            worlds
        } else {
            main
        };
        let waiting: Vec<usize> = failed.keys().copied().collect();
        let mut routed = 0;
        for index in waiting {
            if cancelled() {
                break;
            }
            let before = pns_counters::get(Counter::CollisionPairs);
            let tried = try_connection(&mut shoving, &connections[index], &variants_of[index], PnsMode::Shove);
            spent.entry(index).or_default()[2] += pns_counters::get(Counter::CollisionPairs) - before;
            match tried {
                Ok(changes) => {
                    log.push(Entry { connection: index, changes, pair: false });
                    failed.remove(&index);
                    routed += 1;
                }
                Err(reason) => stages.entry(index).or_default().push(format!("shove: {reason}")),
            }
        }
        passes.push(json!({ "pass": "shove", "routed": routed }));
        final_tool = (!diverged && !shoving.rebuilt).then_some(shoving.tool);
    } else if !diverged && !main.rebuilt {
        final_tool = Some(main.tool);
    }

    let vias_placed = vias_in(&log);
    let log_for_explain: Vec<BoardChange> = if args.bool("explain") && !failed.is_empty() { log.iter().flat_map(|entry| entry.changes.clone()).collect() } else { Vec::new() };
    let routed = attempted - failed.len();
    let changes: Vec<BoardChange> = log.into_iter().flat_map(|entry| entry.changes).collect();
    match final_tool {
        Some(tool) => finish_command(commit, tool, changes)?,
        None => apply(commit, changes)?,
    }
    let explained = if args.bool("explain") && !failed.is_empty() { explain(&inputs, &base, &log_for_explain, &connections, &failed) } else { BTreeMap::new() };
    let failures: Vec<Value> = failed
        .iter()
        .map(|(&index, reason)| {
            let connection = &connections[index];
            let work = spent.get(&index).copied().unwrap_or_default();
            let mut entry = json!({ "net": net_names[connection.net as usize], "at": [connection.from.x, connection.from.y], "to": [connection.to.x, connection.to.y], "reason": reason });
            if args.bool("explain") {
                entry["stages"] = json!(stages.get(&index).cloned().unwrap_or_default());
                entry["collision_pairs"] = json!({ "walkaround": work[0], "ripup": work[1], "shove": work[2] });
                entry["escape"] = explained.get(&index).cloned().unwrap_or(Value::Null);
            }
            entry
        })
        .collect();
    commit.output(json!({ "routed": routed, "connections": connections.len(), "vias": vias_placed, "failed": failures, "passes": passes, "cancelled": cancelled() }));
    Ok(())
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
