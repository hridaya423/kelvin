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

use super::pcb_route_auto::{layers_of, Connection, Worlds};

const MATCH_REACH: i64 = 8_000_000;
const APPROACH: f64 = 2_000_000.0;
const MIN_STEP: f64 = 500_000.0;
const WORK_PER_LEG: u64 = 20_000_000;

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

fn plans(leg: &PairLeg, conn: &Connection, vias_needed: &[usize]) -> Vec<Vec<(V2, bool)>> {
    let (sx, sy) = midpoint(conn.from, leg.n_from);
    let (ex, ey) = midpoint(conn.to, leg.n_to);
    let mut found: Vec<Vec<(V2, bool)>> = Vec::new();
    for &count in vias_needed {
        for (ux, uy) in approaches(conn.to, leg.n_to) {
            let end = point(ex + ux * APPROACH, ey + uy * APPROACH);
            for (vx, vy) in approaches(conn.from, leg.n_from) {
                let start = point(sx + vx * APPROACH, sy + vy * APPROACH);
                let corner_a = point(f64::from(end.x), f64::from(start.y));
                let corner_b = point(f64::from(start.x), f64::from(end.y));
                let chains: [Vec<V2>; 6] = [vec![end], vec![corner_a, end], vec![corner_b, end], vec![start, end], vec![start, corner_a, end], vec![start, corner_b, end]];
                for chain in chains {
                    let mut previous = conn.from;
                    let separated = chain.iter().all(|&wp| {
                        let far = f64::from(wp.x - previous.x).hypot(f64::from(wp.y - previous.y)) >= MIN_STEP;
                        previous = wp;
                        far
                    });
                    if !separated {
                        continue;
                    }
                    let n = chain.len();
                    let choices: Vec<Vec<usize>> = match count {
                        0 => vec![vec![]],
                        1 => (0..n).rev().map(|i| vec![i]).collect(),
                        _ => (0..n).flat_map(|i| (i + 1..n).map(move |j| vec![i, j])).collect(),
                    };
                    for chosen in choices {
                        found.push(chain.iter().enumerate().map(|(i, &wp)| (wp, chosen.contains(&i))).collect());
                    }
                }
            }
        }
    }
    let mut seen = BTreeSet::new();
    found.retain(|plan| seen.insert(plan.iter().map(|(wp, via)| (wp.x, wp.y, *via)).collect::<Vec<_>>()));
    found.sort_by_key(|plan| (plan.iter().filter(|(_, via)| *via).count(), plan.len()));
    found
}

fn run_plan(tool: &mut RouterTool, conn: &Connection, plan: &[(V2, bool)], first: PcbLayerId, other: PcbLayerId, mode: PnsMode) -> Result<(), String> {
    tool.reset_sizes();
    tool.set_mode(mode);
    tool.set_diff_pair(true);
    tool.set_active_layer(first);
    if first.0 != 0 && first.0 != 2 || other.0 != 0 && other.0 != 2 {
        tool.set_layer_pair(LayerPair::new(first, other));
    }
    tool.start(conn.from, crate::router::pns_item::NetHandle::NULL).map_err(|failure| failure.reason)?;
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
    conn: Connection,
    leg: PairLeg,
    first: PcbLayerId,
    other: PcbLayerId,
    plan: Vec<(V2, bool)>,
}

pub(super) fn route_leg(worlds: &mut Worlds, board: &Board, connections: &[Connection], leg: &PairLeg, mode: PnsMode) -> Result<Vec<BoardChange>, String> {
    let forward = connections[leg.p];
    let backward = Connection { source: forward.target, target: forward.source, from: forward.to, to: forward.from, ..forward };
    let backward_leg = PairLeg { p: leg.p, n: leg.n, n_from: leg.n_to, n_to: leg.n_from };
    let copper = board.enabled_layers.cu_stack();
    let mut attempts: Vec<Attempt> = Vec::new();
    for (conn, leg) in [(forward, PairLeg { p: leg.p, n: leg.n, n_from: leg.n_from, n_to: leg.n_to }), (backward, backward_leg)] {
        let source = layers_of(board, conn.source);
        let target = layers_of(board, conn.target);
        let mut starts: Vec<PcbLayerId> = source.iter().copied().filter(|layer| target.contains(layer)).collect();
        starts.extend(source.iter().copied().filter(|layer| !target.contains(layer)));
        for first in starts {
            let (counts, other): (&[usize], Option<PcbLayerId>) = if target.contains(&first) {
                (&[0, 2], copper.iter().copied().find(|layer| *layer != first))
            } else {
                (&[1], target.iter().copied().find(|layer| *layer != first))
            };
            let Some(other) = other else { continue };
            for plan in plans(&leg, &conn, counts) {
                attempts.push(Attempt { conn, leg: leg_copy(&leg), first, other, plan });
            }
        }
    }
    attempts.sort_by_key(|attempt| (attempt.plan.iter().filter(|(_, via)| *via).count(), attempt.plan.len()));
    let work_start = pns_counters::get(Counter::CollisionPairs);
    let mut reasons: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let total = attempts.len();
    let mut tried = 0;
    let mut samples: Vec<String> = Vec::new();
    for attempt in attempts {
        if pns_counters::get(Counter::CollisionPairs) - work_start > WORK_PER_LEG {
            *reasons.entry("the search budget is spent".to_string()).or_default() += 1;
            break;
        }
        tried += 1;
        match run_plan(&mut worlds.tool, &attempt.conn, &attempt.plan, attempt.first, attempt.other, mode) {
            Ok(()) => {
                worlds.tool.set_diff_pair(false);
                let changes = worlds.tool.take_changes();
                worlds.keep(&changes);
                return Ok(changes);
            }
            Err(why) => {
                worlds.clean()?;
                if samples.len() < 6 {
                    let path: Vec<String> = attempt.plan.iter().map(|(wp, via)| format!("({:.2},{:.2}){}", f64::from(wp.x) / 1e6, f64::from(wp.y) / 1e6, if *via { "v" } else { "" })).collect();
                    samples.push(format!("{}>{} L{}->{} {} => {why}", f64::from(attempt.conn.from.x) / 1e6, f64::from(attempt.conn.to.x) / 1e6, attempt.first.0, attempt.other.0, path.join(" ")));
                }
                *reasons.entry(why).or_default() += 1;
            }
        }
    }
    worlds.tool.set_diff_pair(false);
    let summary: Vec<String> = reasons.iter().map(|(why, count)| format!("{count}x {why}")).collect();
    Err(format!("{tried} of {total} plans tried: {}; first plans: {}", summary.join("; "), samples.join(" | ")))
}

fn leg_copy(leg: &PairLeg) -> PairLeg {
    PairLeg { p: leg.p, n: leg.n, n_from: leg.n_from, n_to: leg.n_to }
}
