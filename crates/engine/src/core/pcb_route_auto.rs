use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::geom::box2::Box2I;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::{board_edges_bbox, zone_bbox};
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
use super::commands::{CommandDef, zone_fill};
use super::commit::Commit;
use super::design::DocId;
use super::job::Job;
use super::pcb_autoroute::selected_items;
use super::pcb_route_close::{close_lengths, length_windows, lowered, read_spec};
use super::pcb_route_connect::{field_route, FieldStats};
use super::pcb_route_couple::{Group, groups, match_lengths, route_group};
use super::pcb_route_field::Bias;
use super::pcb_route_pairs::PairLeg;
use super::pcb_route_explain::explain;
use super::pcb_route_limits::{Limit, ViaBan, apart, apply_to_board, limit, narrowed, refuse};
use super::pcb_route_verify::{BaseFills, Remedy, breaches};
use super::pcb_route::{apply, command_tool, RouterInputs};
use super::CommandError;

pub(super) struct Worlds<'a> {
    pub(super) tool: RouterTool,
    inputs: &'a RouterInputs,
    base: Board,
    pub(super) kept: Vec<BoardChange>,
    untouchable: HashSet<Kiid>,
    pub(super) rebuilt: bool,
}

impl<'a> Worlds<'a> {
    pub(super) fn new(mut tool: RouterTool, inputs: &'a RouterInputs, base: Board) -> Worlds<'a> {
        tool.keep_vias_at_board_minimum();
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

    pub(super) fn reset(&mut self, kept: Vec<BoardChange>) -> Result<(), String> {
        self.tool.abort();
        self.kept = kept;
        self.rebuild()
    }

    pub(super) fn discard(&mut self) -> Result<(), String> {
        self.tool.abort();
        self.rebuild()
    }

    fn rebuild(&mut self) -> Result<(), String> {
        let mut board = self.base.clone();
        apply_to_board(&mut board, &self.kept);
        self.tool = self.inputs.build(&board).map_err(|error| error.to_string())?;
        self.tool.use_command_settings();
        self.tool.keep_vias_at_board_minimum();
        self.rebuilt = true;
        Ok(())
    }
}

const WORK_PER_CONNECTION: u64 = 1_500_000;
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
                  disallow, track or via size, length, skew, via count or differential pair violation, or cut a zone off from \
                  its net, is routed again without the layer or the vias that did it, or is reported as failed. A violation \
                  that moves to another item counts as added. When the call would add a skew violation, every net of that rule \
                  that it routed is reported as failed. A net that stays partly open is not held to a minimum \
                  length or via count. The result does not depend on the machine or its load. All kept tracks are one undo step. \
                  Zones that were filled are then filled again, so that they clear the new copper. No via is placed in the \
                  courtyard of an edge connector, a footprint with pads of KiCad's connect type: that is its contact area. \
                  The output gives the number routed, the vias placed, and for each connection that failed the net, the \
                  start point and the reason.",
    args: &[
        ArgDef::new("nets", ArgKind::Texts, "Net names: only connections of these nets are routed."),
        ArgDef::new("items", ArgKind::Ids, "Pads, footprints, tracks and vias: only connections that touch them are routed."),
        ArgDef::new("vias", ArgKind::Bool, "Try through vias: to change layers, and to pass under or over an obstacle.").default("true"),
        ArgDef::new("pairs", ArgKind::Bool, "Route the two nets of a differential pair (names ending in +/-, P/N or _P/_N) as a pair: coupled where it fits, each net alone with its own via at pad escapes, splits and necks, then the shorter net gets a meander until the lengths match. The output lists each pair with its coupled share, lengths, skew and vias.").default("false"),
        ArgDef::new("skew", ArgKind::Integer, "With pairs: the largest difference between the track lengths of a pair's two nets, in nanometres. Without it, the board's skew rule, else 150000."),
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
    pub(super) planes: Vec<PcbLayerId>,
    pub(super) vias: bool,
    pub(super) bias: Option<Bias>,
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

fn plane_layers(board: &Board, signal: &[PcbLayerId]) -> Vec<PcbLayerId> {
    let area = |bbox: Box2I| i64::from(bbox.width()) * i64::from(bbox.height());
    let whole = area(board_edges_bbox(board));
    let planes: Vec<PcbLayerId> = signal.iter().copied().filter(|&layer| whole > 0 && board.zones.iter().any(|zone| !zone.is_rule_area && zone.layers.contains(layer) && area(zone_bbox(zone)) >= whole / 2)).collect();
    if signal.len() - planes.len() < 2 {
        return Vec::new();
    }
    planes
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

#[derive(Clone)]
pub(super) struct Plan {
    pub(super) connections: Vec<Connection>,
    pub(super) layers_for: Vec<Layers>,
    net_names: Vec<String>,
    pub(super) vias: bool,
    pairs: bool,
    shove: bool,
    explain: bool,
    timing: bool,
    pub(super) field: bool,
    variants: bool,
    pub(super) via_cost: i64,
    pub(super) skew: Option<i64>,
    pub(super) file: PathBuf,
}

impl Plan {
    fn in_order(&self, order: &[usize]) -> Plan {
        Plan { connections: order.iter().map(|&index| self.connections[index]).collect(), layers_for: order.iter().map(|&index| self.layers_for[index].clone()).collect(), ..self.clone() }
    }

    pub(super) fn read(board: &Board, file: &std::path::Path, args: &Args) -> Result<Plan, CommandError> {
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
        let planes = plane_layers(board, &middle);
        let layers_for = connections.iter().map(|connection| Layers { source: layers_of(board, connection.source), target: layers_of(board, connection.target), middle: middle.clone(), planes: planes.clone(), vias: args.bool("vias"), bias: None }).collect();
        Ok(Plan { connections, layers_for, net_names: board.nets.clone(), vias: args.bool("vias"), pairs: args.bool("pairs"), shove: args.bool("shove"), explain: args.bool("explain"), timing: args.bool("timing"), field: args.bool("field"), variants: args.bool("variants"), via_cost: args.int("via_cost").clamp(0, 200_000_000), skew: args.opt_int("skew").map(|skew| skew.max(0)), file: file.to_path_buf() })
    }
}

#[derive(Debug)]
pub(super) struct Routed {
    changes: Vec<BoardChange>,
    output: Value,
}

fn autoroute(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let design = commit.design();
    let board = design.board.as_ref().ok_or_else(|| CommandError::Refused("the design has no board".to_string()))?;
    let plan = Plan::read(&board.1, design.file(DocId::Board), args)?;
    let inputs = RouterInputs::of(commit.design(), commit.project(), None, None);
    let base = commit.design().pcb().clone();
    let tool = if plan.shove {
        Some(command_tool(commit)?)
    } else {
        drop(commit.take_route_tool());
        None
    };
    let (routed, tool) = route(&plan, &base, &inputs, tool, &Job::default())?;
    let stale = !routed.changes.is_empty() && base.zones.iter().any(|zone| zone.is_filled && !zone.is_rule_area);
    keep(commit, routed)?;
    if stale {
        return zone_fill(commit, args);
    }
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
        for group in groups(connections, net_names) {
            if cancelled() {
                break;
            }
            let open: Vec<usize> = group.connections.iter().copied().filter(|index| !done.contains(index) && !limits.get(index).is_some_and(|limit| limit.refused) && !layers[*index].source.is_empty() && !layers[*index].target.is_empty()).collect();
            if open.is_empty() {
                continue;
            }
            let pair = group.nets.map(|net| net_names[net as usize].clone());
            match route_group(&mut main, base_board, plan, &layers, &Group { nets: group.nets, connections: open }, &mut field_stats) {
                Ok(entries) => {
                    for entry in entries {
                        done.extend(entry.of.iter().copied());
                        log.push(entry);
                        step();
                    }
                }
                Err(reason) => pair_notes.push(json!({ "pair": pair, "reason": reason })),
            }
            field_stats.neck = None;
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
                    necks.remove(&index);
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
    let spec = read_spec(plan, base_board, inputs);
    let plan = &plan.in_order(&spec.order(&plan.connections));
    let Plan { connections, layers_for, net_names, explain: explains, .. } = plan;
    job.begin(connections.len());
    let mut limits: BTreeMap<usize, Limit> = BTreeMap::new();
    let windows = length_windows(plan, &spec);
    let mut laid = lay(plan, base_board, inputs, tool, &limits, None, Some(job), job)?;
    let mut closed = BTreeSet::new();
    close_lengths(plan, base_board, inputs, &windows, &mut laid.log, &mut laid.failed, &mut closed, job);
    let mut fills = BaseFills::default();
    loop {
        let found = breaches(plan, base_board, inputs, &laid.log, &mut fills);
        let Some(first) = found.iter().map(|&(at, _)| at).min() else { break };
        laid.tool = None;
        if found.iter().any(|(_, breach)| breach.remedy == Remedy::Refuse) {
            refuse(&mut laid.log, &mut laid.failed, connections, &closed, &found);
            continue;
        }
        if job.cancelled() {
            laid.log.truncate(lowered(&laid.log, connections, &closed, first));
            continue;
        }
        let mut limited = BTreeSet::new();
        for (at, breach) in &found {
            if limited.insert(*at) {
                limit(&mut limits, &laid.log[*at], breach);
            }
        }
        let first = lowered(&laid.log, connections, &closed, first);
        let again = laid.log[first..].iter().flat_map(|entry| entry.of.iter().copied()).min().unwrap_or(0);
        laid.log.truncate(first);
        laid.failed.retain(|&index, _| index < again);
        laid.stages.retain(|&index, _| index < again);
        laid.necks.retain(|&index, _| index < again);
        laid = lay(plan, base_board, inputs, None, &limits, Some(laid), None, job)?;
        close_lengths(plan, base_board, inputs, &windows, &mut laid.log, &mut laid.failed, &mut closed, job);
        laid.tool = None;
    }
    let Laid { mut log, failed, passes, spent, stages, necks, field: field_stats, per_connection, tool } = laid;
    let cancelled = || job.cancelled();
    let pairs = if plan.pairs { match_lengths(plan, base_board, inputs, &spec, &mut log, job) } else { Vec::new() };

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
    let mut output = json!({ "routed": routed, "connections": connections.len(), "vias": vias_placed, "failed": failures, "passes": passes, "field": field_stats.json(), "floor": { "length_nm": floor_length, "vias": floor_vias }, "cancelled": cancelled(), "spec": spec.json() });
    if !pairs.is_empty() {
        output["pairs"] = json!(pairs);
    }
    if plan.timing {
        output["timing"] = json!({ "stages": field_stats.times(), "per_connection": per_connection });
    }
    Ok((Routed { changes, output }, tool))
}

pub(super) fn lands(changes: &[BoardChange], p: &Connection, n: &Connection, leg: &PairLeg) -> bool {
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
