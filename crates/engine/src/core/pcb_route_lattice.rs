use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use crate::geom::V2;
use crate::pcb::layer::PcbLayerId;
use crate::router::pns_item::NetHandle;
use crate::router::router_tool::{LayerEvent, RouterTool};
use crate::router::pns_via::ViaType;

const STEP: i32 = 250_000;
const MAX_CELL: i32 = 400;
const MAX_EXPANDED: usize = 3_000;
const VIA_COST: i64 = 600;
const DIRECTIONS: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];

#[derive(Clone, Copy)]
pub(super) struct Waypoint {
    pub(super) at: V2,
    pub(super) layer: PcbLayerId,
    pub(super) via: bool,
}

pub(super) struct Lattice<'a> {
    pub(super) layers: &'a [PcbLayerId],
    pub(super) start: PcbLayerId,
    pub(super) goals: &'a [PcbLayerId],
    pub(super) net: NetHandle,
    pub(super) width: i32,
    pub(super) via: Option<(i32, i32)>,
}

type State = (i32, i32, usize, usize);

pub(super) fn lattice_route(tool: &mut RouterTool, from: V2, to: V2, spec: &Lattice) -> Option<Vec<Waypoint>> {
    let node = |i: i32, j: i32| V2::new(from.x + i * STEP, from.y + j * STEP);
    let goal = ((f64::from(to.x - from.x) / f64::from(STEP)).round() as i32, (f64::from(to.y - from.y) / f64::from(STEP)).round() as i32);
    let octile = |i: i32, j: i32| -> i64 {
        let (dx, dy) = (i64::from((goal.0 - i).abs()), i64::from((goal.1 - j).abs()));
        100 * (dx + dy) - 59 * dx.min(dy)
    };
    let start_layer = spec.layers.iter().position(|layer| *layer == spec.start)?;
    let goal_layers: Vec<usize> = spec.layers.iter().enumerate().filter(|(_, layer)| spec.goals.contains(layer)).map(|(index, _)| index).collect();
    let mut best: HashMap<State, i64> = HashMap::new();
    let mut parent: HashMap<State, State> = HashMap::new();
    let mut open = BinaryHeap::new();
    let mut edges: HashMap<(i32, i32, i32, i32, usize), bool> = HashMap::new();
    let mut vias: HashMap<(i32, i32), bool> = HashMap::new();
    for d in 0..DIRECTIONS.len() {
        best.insert((0, 0, start_layer, d), 0);
        open.push(Reverse((octile(0, 0), 0_i64, 0_i32, 0_i32, start_layer, d)));
    }
    let mut expanded = 0;
    let mut found: Option<State> = None;
    while let Some(Reverse((_, cost, i, j, l, d))) = open.pop() {
        if best.get(&(i, j, l, d)).is_some_and(|&b| b < cost) {
            continue;
        }
        if (i, j) == goal && goal_layers.contains(&l) {
            found = Some((i, j, l, d));
            break;
        }
        expanded += 1;
        if expanded > MAX_EXPANDED {
            return None;
        }
        for (nd, &(di, dj)) in DIRECTIONS.iter().enumerate() {
            let (ni, nj) = (i + di, j + dj);
            if ni.abs() > MAX_CELL || nj.abs() > MAX_CELL {
                continue;
            }
            let turn = if (i, j) == (0, 0) { 0 } else { i64::from(((nd as i32 - d as i32).rem_euclid(8)).min((d as i32 - nd as i32).rem_euclid(8))) * 30 };
            let next = cost + if di != 0 && dj != 0 { 141 } else { 100 } + turn;
            if best.get(&(ni, nj, l, nd)).is_some_and(|&b| b <= next) {
                continue;
            }
            let key = if (i, j) <= (ni, nj) { (i, j, ni, nj, l) } else { (ni, nj, i, j, l) };
            let free = *edges.entry(key).or_insert_with(|| tool.segment_free(node(i, j), node(ni, nj), spec.layers[l], spec.net, spec.width));
            if !free {
                continue;
            }
            best.insert((ni, nj, l, nd), next);
            parent.insert((ni, nj, l, nd), (i, j, l, d));
            open.push(Reverse((next + octile(ni, nj), next, ni, nj, l, nd)));
        }
        if let Some((diameter, drill)) = spec.via {
            let free = *vias.entry((i, j)).or_insert_with(|| tool.via_free(node(i, j), spec.net, diameter, drill));
            if free {
                for nl in (0..spec.layers.len()).filter(|&nl| nl != l) {
                    let next = cost + VIA_COST;
                    if best.get(&(i, j, nl, d)).is_some_and(|&b| b <= next) {
                        continue;
                    }
                    best.insert((i, j, nl, d), next);
                    parent.insert((i, j, nl, d), (i, j, l, d));
                    open.push(Reverse((next + octile(i, j), next, i, j, nl, d)));
                }
            }
        }
    }
    let mut at = found?;
    let mut states = vec![at];
    while let Some(&previous) = parent.get(&at) {
        states.push(previous);
        at = previous;
    }
    states.reverse();
    let mut path: Vec<Waypoint> = Vec::new();
    for index in 1..states.len() {
        let (i, j, l, _) = states[index];
        let (pi, pj, pl, _) = states[index - 1];
        if l != pl {
            path.push(Waypoint { at: node(i, j), layer: spec.layers[l], via: true });
            continue;
        }
        let Some(&(ni, nj, nl, _)) = states.get(index + 1) else { continue };
        let turns = nl == l && (i - pi, j - pj) != (ni - i, nj - j);
        if turns {
            path.push(Waypoint { at: node(i, j), layer: spec.layers[l], via: false });
        }
    }
    Some(path)
}

pub(super) fn guided_route(tool: &mut RouterTool, from: V2, to: V2, net: NetHandle, start: PcbLayerId, path: &[Waypoint]) -> Result<(), String> {
    tool.set_active_layer(start);
    tool.start(from, net).map_err(|failure| failure.reason)?;
    for waypoint in path {
        tool.move_to(waypoint.at);
        if waypoint.via {
            tool.layer_event(LayerEvent::Via { via_type: ViaType::Through, select_layer: Some(waypoint.layer) }).map_err(|failure| failure.reason)?;
        }
        if let Some(failure) = tool.head_failure() {
            return Err(failure.reason);
        }
        tool.fix(waypoint.at);
    }
    tool.route_to(to).map_err(|failure| failure.reason)
}
