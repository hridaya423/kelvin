use std::collections::BTreeSet;

use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::drc::dp_suffix::match_dp_suffix;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::track::BoardTrack;
use crate::project::layer_pairs::LayerPair;
use crate::router::pns_counters::{self, Counter};
use crate::router::pns_kicad_iface::{net_handle, BoardChange};
use crate::router::pns_routing_settings::PnsMode;
use crate::router::pns_via::ViaType;
use crate::router::router_tool::{LayerEvent, RouterTool};

use super::pcb_route_auto::{layers_of, Connection};

const MATCH_REACH: i64 = 8_000_000;
const APPROACH: f64 = 2_000_000.0;
const MIN_STEP: f64 = 500_000.0;
const WORK_PER_LEG: u64 = 6_000_000;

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
    tool.set_mode(mode);
    tool.set_diff_pair(true);
    tool.set_active_layer(first);
    tool.set_layer_pair(LayerPair::new(first, other));
    tool.start(conn.from, net_handle(conn.net)).map_err(|failure| {
        tool.abort();
        failure.reason
    })?;
    for &(waypoint, via) in plan {
        tool.move_to(waypoint);
        if via && let Err(failure) = tool.layer_event(LayerEvent::Via { via_type: ViaType::Through, select_layer: None }) {
            tool.abort();
            return Err(failure.reason);
        }
        if !tool.pair_head_fixable() {
            let reason = tool.head_failure().map_or("the pair does not fit".to_string(), |failure| failure.reason);
            tool.abort();
            return Err(reason);
        }
        if tool.fix(waypoint) {
            tool.abort();
            return Err("the pair ended before its end".to_string());
        }
    }
    tool.move_to(conn.to);
    if !tool.pair_head_fixable() {
        let reason = tool.head_failure().map_or("the pair does not fit".to_string(), |failure| failure.reason);
        tool.abort();
        return Err(reason);
    }
    if !tool.fix(conn.to) {
        tool.abort();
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

pub(super) fn route_leg(tool: &mut RouterTool, board: &Board, connections: &[Connection], leg: &PairLeg, mode: PnsMode) -> Result<Vec<BoardChange>, String> {
    let conn = &connections[leg.p];
    let source = layers_of(board, conn.source);
    let target = layers_of(board, conn.target);
    let copper = board.enabled_layers.cu_stack();
    let common: Vec<PcbLayerId> = source.iter().copied().filter(|layer| target.contains(layer)).collect();
    let first = common.first().or(source.first()).copied().ok_or("the pair has no layer to start on")?;
    let (counts, other): (&[usize], PcbLayerId) = if common.is_empty() {
        (&[1], target.iter().copied().find(|layer| *layer != first).ok_or("the pair has no layer to end on")?)
    } else {
        (&[0, 2], copper.iter().copied().find(|layer| *layer != first).unwrap_or(first))
    };
    let work_start = pns_counters::get(Counter::CollisionPairs);
    let mut reasons: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let all = plans(leg, conn, counts);
    let total = all.len();
    let mut tried = 0;
    for plan in all {
        if pns_counters::get(Counter::CollisionPairs) - work_start > WORK_PER_LEG {
            *reasons.entry("the search budget is spent".to_string()).or_default() += 1;
            break;
        }
        tried += 1;
        match run_plan(tool, conn, &plan, first, other, mode) {
            Ok(()) => {
                tool.set_diff_pair(false);
                return Ok(tool.take_changes());
            }
            Err(why) => *reasons.entry(why).or_default() += 1,
        }
    }
    tool.set_diff_pair(false);
    let summary: Vec<String> = reasons.iter().map(|(why, count)| format!("{count}x {why}")).collect();
    Err(format!("{tried} of {total} plans tried: {}", summary.join("; ")))
}
