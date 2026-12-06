use std::collections::BTreeSet;

use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::drc::dp_suffix::match_dp_suffix;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::track::BoardTrack;
use crate::project::layer_pairs::LayerPair;
use crate::router::pns_counters::{self, Counter};
use crate::router::pns_kicad_iface::BoardChange;
use crate::router::pns_routing_settings::PnsMode;
use crate::router::pns_via::ViaType;
use crate::router::router_tool::{LayerEvent, RouterTool};

use crate::router::pns_kicad_iface::net_handle;
use super::pcb_route_auto::{layers_of, Connection, Worlds};
use super::pcb_route_lattice::{lattice_route, Lattice};

const MATCH_REACH: i64 = 8_000_000;
const DISTANCES: [f64; 7] = [500_000.0, 700_000.0, 900_000.0, 1_200_000.0, 1_600_000.0, 2_000_000.0, 2_600_000.0];
const LATERALS: [f64; 5] = [0.0, -300_000.0, 300_000.0, -600_000.0, 600_000.0];
const GATES_PER_END: usize = 5;
const MIN_STEP: f64 = 500_000.0;
const WORK_PER_LEG: u64 = 80_000_000;
const WORK_FOR_GATES: u64 = 40_000_000;
const WORK_FOR_LATTICE: u64 = 120_000_000;
const LATTICE_COMBOS: usize = 12;

pub(super) struct PairLeg {
    pub p: usize,
    pub n: usize,
    pub n_from: V2,
    pub n_to: V2,
}

pub(super) fn match_pairs(connections: &[Connection], nets: &[String]) -> Vec<PairLeg> {
    let mut taken = BTreeSet::new();
    let mut legs = Vec::new();
    let distance = |a: V2, b: V2| i64::from((a.x - b.x).abs()) + i64::from((a.y - b.y).abs());
    for (p, conn) in connections.iter().enumerate() {
        let (polarity, partner, _) = match_dp_suffix(&nets[conn.net as usize]);
        if polarity != 1 {
            continue;
        }
        let mut best: Option<(i64, usize, bool)> = None;
        for (n, other) in connections.iter().enumerate() {
            if taken.contains(&n) || nets[other.net as usize] != partner {
                continue;
            }
            let straight = (distance(conn.from, other.from), distance(conn.to, other.to));
            let swapped = (distance(conn.from, other.to), distance(conn.to, other.from));
            for (ends, flipped) in [(straight, false), (swapped, true)] {
                if ends.0 <= MATCH_REACH && ends.1 <= MATCH_REACH && best.is_none_or(|(cost, ..)| ends.0 + ends.1 < cost) {
                    best = Some((ends.0 + ends.1, n, flipped));
                }
            }
        }
        if let Some((_, n, flipped)) = best {
            taken.insert(n);
            let other = &connections[n];
            let (n_from, n_to) = if flipped { (other.to, other.from) } else { (other.from, other.to) };
            legs.push(PairLeg { p, n, n_from, n_to });
        }
    }
    legs
}

fn midpoint(a: V2, b: V2) -> (f64, f64) {
    ((f64::from(a.x) + f64::from(b.x)) / 2.0, (f64::from(a.y) + f64::from(b.y)) / 2.0)
}

fn compass(x: f64, y: f64) -> (f64, f64) {
    let angle = (y.atan2(x) / std::f64::consts::FRAC_PI_4).round() * std::f64::consts::FRAC_PI_4;
    (angle.cos().round(), angle.sin().round())
}

fn point(x: f64, y: f64) -> V2 {
    V2::new(x.round() as i32, y.round() as i32)
}

fn approaches(from: V2, partner: V2) -> [(f64, f64); 2] {
    let (ax, ay) = (f64::from(partner.x - from.x), f64::from(partner.y - from.y));
    let (ux, uy) = compass(-ay, ax);
    [(ux, uy), (-ux, -uy)]
}

fn gate_candidates(a: V2, b: V2) -> Vec<V2> {
    let (mx, my) = midpoint(a, b);
    let (ax, ay) = (f64::from(b.x - a.x), f64::from(b.y - a.y));
    let length = ax.hypot(ay).max(1.0);
    let (vx, vy) = (ax / length, ay / length);
    let mut found = Vec::new();
    for distance in DISTANCES {
        for lateral in LATERALS {
            for (ux, uy) in approaches(a, b) {
                let norm = ux.hypot(uy).max(1.0);
                found.push(point(mx + ux / norm * distance + vx * lateral, my + uy / norm * distance + vy * lateral));
            }
        }
    }
    found
}

fn begin(tool: &mut RouterTool, from: V2, first: PcbLayerId, other: PcbLayerId, mode: PnsMode) -> Result<(), String> {
    tool.reset_sizes();
    tool.set_mode(mode);
    tool.set_diff_pair(true);
    tool.set_active_layer(first);
    if first.0 != 0 && first.0 != 2 || other.0 != 0 && other.0 != 2 {
        tool.set_layer_pair(LayerPair::new(first, other));
    }
    tool.start(from, crate::router::pns_item::NetHandle::NULL).map_err(|failure| failure.reason)
}

fn gate_fits(tool: &mut RouterTool, from: V2, first: PcbLayerId, other: PcbLayerId, at: V2, via: bool, mode: PnsMode) -> bool {
    let fits = begin(tool, from, first, other, mode).is_ok() && {
        tool.move_to(at);
        (!via || tool.layer_event(LayerEvent::Via { via_type: ViaType::Through, select_layer: None }).is_ok()) && tool.pair_head_fixable()
    };
    tool.abort();
    fits
}

fn gates(tool: &mut RouterTool, from: V2, partner: V2, first: PcbLayerId, other: PcbLayerId, via: bool, mode: PnsMode) -> Vec<V2> {
    let mut found = Vec::new();
    for at in gate_candidates(from, partner) {
        if found.len() == GATES_PER_END {
            break;
        }
        if gate_fits(tool, from, first, other, at, via, mode) {
            found.push(at);
        }
    }
    found
}

fn run_plan(tool: &mut RouterTool, conn: &Connection, plan: &[(V2, bool)], first: PcbLayerId, other: PcbLayerId, mode: PnsMode) -> Result<(), String> {
    begin(tool, conn.from, first, other, mode)?;
    for (index, &(waypoint, via)) in plan.iter().enumerate() {
        tool.move_to(waypoint);
        if via && let Err(failure) = tool.layer_event(LayerEvent::Via { via_type: ViaType::Through, select_layer: None }) {
            return Err(failure.reason);
        }
        if !tool.pair_head_fixable() {
            let reason = tool.head_failure().map_or("the pair does not fit".to_string(), |failure| format!("{} at ({:.2},{:.2})", failure.reason, f64::from(failure.at.x) / 1e6, f64::from(failure.at.y) / 1e6));
            return Err(format!("waypoint {index}: {reason}"));
        }
        if tool.fix(waypoint) {
            return Err("the pair ended before its end".to_string());
        }
    }
    tool.move_to(conn.to);
    if !tool.pair_head_fixable() {
        let reason = tool.head_failure().map_or("the pair does not fit".to_string(), |failure| format!("{} at ({:.2},{:.2})", failure.reason, f64::from(failure.at.x) / 1e6, f64::from(failure.at.y) / 1e6));
        return Err(format!("the end: {reason}"));
    }
    if !tool.fix(conn.to) {
        return Err("the pair ends on no item of its two nets".to_string());
    }
    Ok(())
}

pub(super) fn skew_of(changes: &[BoardChange], net_p: i32, net_n: i32) -> i64 {
    let length = |net: i32| -> f64 {
        changes
            .iter()
            .filter_map(|change| match change {
                BoardChange::Add { item: BoardTrack::Track(track), .. } if track.net == net => Some(f64::from(track.end.x - track.start.x).hypot(f64::from(track.end.y - track.start.y))),
                _ => None,
            })
            .sum()
    };
    (length(net_p) - length(net_n)).abs().round() as i64
}

struct Attempt {
    first: PcbLayerId,
    other: PcbLayerId,
    plan: Vec<(V2, bool)>,
}

struct Combo {
    first: PcbLayerId,
    other: PcbLayerId,
    mid: PcbLayerId,
    via_start: bool,
    via_end: bool,
    start: V2,
    end: V2,
}

struct Tally {
    reasons: std::collections::BTreeMap<String, usize>,
    tried: usize,
    total: usize,
    samples: Vec<String>,
}

fn chains(start: V2, end: V2) -> Vec<Vec<V2>> {
    let corner_a = point(f64::from(end.x), f64::from(start.y));
    let corner_b = point(f64::from(start.x), f64::from(end.y));
    vec![vec![start, end], vec![start, corner_a, end], vec![start, corner_b, end]]
}

fn spaced(from: V2, chain: &[V2]) -> bool {
    let mut previous = from;
    chain.iter().all(|&wp| {
        let far = f64::from(wp.x - previous.x).hypot(f64::from(wp.y - previous.y)) >= MIN_STEP;
        previous = wp;
        far
    })
}

fn run_attempts(worlds: &mut Worlds, conn: &Connection, attempts: Vec<Attempt>, mode: PnsMode, tally: &mut Tally) -> Result<Option<Vec<BoardChange>>, String> {
    let work_start = pns_counters::get(Counter::CollisionPairs);
    tally.total += attempts.len();
    for attempt in attempts {
        if pns_counters::get(Counter::CollisionPairs) - work_start > WORK_PER_LEG {
            *tally.reasons.entry("the search budget is spent".to_string()).or_default() += 1;
            break;
        }
        tally.tried += 1;
        match run_plan(&mut worlds.tool, conn, &attempt.plan, attempt.first, attempt.other, mode) {
            Ok(()) => {
                worlds.tool.set_diff_pair(false);
                let changes = worlds.tool.take_changes();
                worlds.keep(&changes);
                return Ok(Some(changes));
            }
            Err(why) => {
                worlds.clean()?;
                if tally.samples.len() < 6 {
                    let path: Vec<String> = attempt.plan.iter().map(|(wp, via)| format!("({:.2},{:.2}){}", f64::from(wp.x) / 1e6, f64::from(wp.y) / 1e6, if *via { "v" } else { "" })).collect();
                    tally.samples.push(format!("L{}->{} {} => {why}", attempt.first.0, attempt.other.0, path.join(" ")));
                }
                *tally.reasons.entry(why).or_default() += 1;
            }
        }
    }
    Ok(None)
}

pub(super) fn route_leg(worlds: &mut Worlds, board: &Board, connections: &[Connection], leg: &PairLeg, mode: PnsMode) -> Result<Vec<BoardChange>, String> {
    let conn = connections[leg.p];
    let copper = board.enabled_layers.cu_stack();
    let source = layers_of(board, conn.source);
    let target = layers_of(board, conn.target);
    let mut starts: Vec<PcbLayerId> = source.iter().copied().filter(|layer| target.contains(layer)).collect();
    starts.extend(source.iter().copied().filter(|layer| !target.contains(layer)));
    let mut combos: Vec<Combo> = Vec::new();
    for first in starts {
        let (counts, other, end_layer): (&[usize], Option<PcbLayerId>, PcbLayerId) = if target.contains(&first) {
            (&[0, 2], copper.iter().copied().find(|layer| *layer != first), first)
        } else {
            let other = target.iter().copied().find(|layer| *layer != first);
            (&[1], other, other.unwrap_or(first))
        };
        let Some(other) = other else { continue };
        for &count in counts {
            let flags: &[(bool, bool)] = match count {
                0 => &[(false, false)],
                1 => &[(true, false), (false, true)],
                _ => &[(true, true)],
            };
            for &(via_start, via_end) in flags {
                let gates_start = pns_counters::get(Counter::CollisionPairs);
                let starts_at = gates(&mut worlds.tool, conn.from, leg.n_from, first, other, via_start, mode);
                let ends_at = gates(&mut worlds.tool, conn.to, leg.n_to, end_layer, if end_layer == first { other } else { first }, via_end, mode);
                let mid = if via_start { other } else { first };
                for &start in &starts_at {
                    for &end in &ends_at {
                        if pns_counters::get(Counter::CollisionPairs) - gates_start > WORK_FOR_GATES {
                            break;
                        }
                        combos.push(Combo { first, other, mid, via_start, via_end, start, end });
                    }
                }
            }
        }
    }
    let mut attempts: Vec<Attempt> = Vec::new();
    for combo in &combos {
        for chain in chains(combo.start, combo.end) {
            if spaced(conn.from, &chain) {
                let last = chain.len() - 1;
                let plan = chain.iter().enumerate().map(|(i, &wp)| (wp, (i == 0 && combo.via_start) || (i == last && combo.via_end))).collect();
                attempts.push(Attempt { first: combo.first, other: combo.other, plan });
            }
        }
    }
    attempts.sort_by_key(|attempt| attempt.plan.len());
    let mut rank: std::collections::BTreeMap<(usize, PcbLayerId), usize> = std::collections::BTreeMap::new();
    let mut ranked: Vec<(usize, usize, Attempt)> = attempts
        .into_iter()
        .map(|attempt| {
            let vias = attempt.plan.iter().filter(|(_, via)| *via).count();
            let seen = rank.entry((vias, attempt.first)).or_default();
            *seen += 1;
            (*seen, vias, attempt)
        })
        .collect();
    ranked.sort_by_key(|(seen, vias, _)| (*seen, *vias));
    let mut tally = Tally { reasons: std::collections::BTreeMap::new(), tried: 0, total: 0, samples: Vec::new() };
    if let Some(changes) = run_attempts(worlds, &conn, ranked.into_iter().map(|(.., attempt)| attempt).collect(), mode, &mut tally)? {
        return Ok(changes);
    }
    let mut found = Vec::new();
    let lattice_start = pns_counters::get(Counter::CollisionPairs);
    for combo in combos.iter().take(LATTICE_COMBOS) {
        if pns_counters::get(Counter::CollisionPairs) - lattice_start > WORK_FOR_LATTICE {
            break;
        }
        let _ = begin(&mut worlds.tool, conn.from, combo.first, combo.other, mode);
        let width = worlds.tool.pair_extent();
        worlds.tool.abort();
        let spec = Lattice { layers: &[combo.mid], start: combo.mid, goals: &[combo.mid], net: net_handle(conn.net), width, via: None };
        let Some(path) = lattice_route(&mut worlds.tool, combo.start, combo.end, &spec) else { continue };
        let mut path: Vec<V2> = std::iter::once(combo.start).chain(path.iter().map(|waypoint| waypoint.at)).chain(std::iter::once(combo.end)).collect();
        path.dedup();
        if !spaced(conn.from, &path) {
            continue;
        }
        let last = path.len() - 1;
        let plan = path.iter().enumerate().map(|(i, &wp)| (wp, (i == 0 && combo.via_start) || (i == last && combo.via_end))).collect();
        found.push(Attempt { first: combo.first, other: combo.other, plan });
    }
    if let Some(changes) = run_attempts(worlds, &conn, found, mode, &mut tally)? {
        return Ok(changes);
    }
    worlds.tool.set_diff_pair(false);
    let summary: Vec<String> = tally.reasons.iter().map(|(why, count)| format!("{count}x {why}")).collect();
    Err(format!("{} of {} plans tried: {}; first plans: {}", tally.tried, tally.total, summary.join("; "), tally.samples.join(" | ")))
}
