use std::cmp::Reverse;
use std::collections::BinaryHeap;

use rustc_hash::FxHashMap;

use crate::geom::seg::Seg;
use crate::geom::shape::ShapeRef;
use crate::geom::V2;
use crate::pcb::layer::PcbLayerId;
use crate::router::pns_item::NetHandle;
use crate::router::router_tool::{FieldProbe, RouterTool};

pub(super) const ATTEMPTS: [(i32, bool); 4] = [(50_000, false), (50_000, true), (25_000, false), (12_500, false)];
pub(super) const TILE: i32 = 32;
const CELLS: usize = (TILE * TILE) as usize;
pub(super) const CAP: i32 = 60_000;
const STEP: u32 = 100;
const DIAGONAL: u32 = 141;
const TURN: u32 = 80;
const SHARP: u32 = 500;
const MAYBE: u32 = 600;
const VIA_NEAR_END: i32 = 200_000;
const REACH: i32 = 12_000_000;
const BUDGET: usize = 3_000_000;
const EFFORTS: [(u32, usize); 2] = [(4, BUDGET), (12, 10 * BUDGET)];
const DX: [i32; 8] = [1, 1, 0, -1, -1, -1, 0, 1];
const DY: [i32; 8] = [0, 1, 1, 1, 0, -1, -1, -1];
const START: u8 = 255;
const UNSEEN: u8 = 254;

pub(super) struct Request<'r> {
    pub(super) no_via: &'r dyn Fn(V2) -> bool,
    pub(super) net: NetHandle,
    pub(super) partner: Option<NetHandle>,
    pub(super) from: V2,
    pub(super) to: V2,
    pub(super) source: Vec<PcbLayerId>,
    pub(super) target: Vec<PcbLayerId>,
    pub(super) layers: Vec<PcbLayerId>,
    pub(super) width: i32,
    pub(super) diameter: i32,
    pub(super) drill: i32,
    pub(super) vias: bool,
    pub(super) via_cost: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Waypoint {
    pub(super) at: V2,
    pub(super) via_to: Option<PcbLayerId>,
}

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Work {
    pub(super) expanded: usize,
    pub(super) tiles: usize,
    pub(super) obstacles: usize,
    pub(super) stamped: usize,
    pub(super) stamp_ns: u64,
    pub(super) search_ns: u64,
}

impl Work {
    pub(super) fn add(&mut self, other: Work) {
        self.expanded += other.expanded;
        self.tiles += other.tiles;
        self.obstacles += other.obstacles;
        self.stamped += other.stamped;
        self.stamp_ns += other.stamp_ns;
        self.search_ns += other.search_ns;
    }
}

#[derive(Debug)]
pub(super) struct Found {
    pub(super) start_layer: PcbLayerId,
    pub(super) points: Vec<Waypoint>,
    pub(super) vias: usize,
    pub(super) tight: usize,
    pub(super) work: Work,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Blocker {
    pub(super) net: i32,
    pub(super) gap: i32,
    pub(super) needed: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Neck {
    pub(super) slack: i32,
    pub(super) at: V2,
    pub(super) layer: Option<PcbLayerId>,
    pub(super) proven: bool,
    pub(super) blocker: Option<Blocker>,
}

#[derive(Debug)]
pub(super) struct Blocked {
    pub(super) reason: String,
    pub(super) neck: Option<Neck>,
    pub(super) spent: bool,
    pub(super) work: Work,
}

struct Tile {
    slack: Box<[i32]>,
    cost: Box<[u32]>,
    from: Box<[u8]>,
}

struct Field<'t> {
    tool: &'t mut RouterTool,
    request: &'t Request<'t>,
    pitch: i32,
    tiles: Vec<Tile>,
    index: FxHashMap<(u8, i32, i32), u32>,
    last: ((u8, i32, i32), u32),
    via_tiles: FxHashMap<(i32, i32), Box<[i32]>>,
    work: Work,
}

fn span(shape: &ShapeRef<'_>, reach: i32, y: i32, low: i32, high: i32) -> (i32, i32) {
    let ShapeRef::Segment(segment) = shape else { return (low, high) };
    let (a, b) = (segment.get_start(), segment.get_end());
    let radius = f64::from(reach + CAP + (segment.width() + 1) / 2);
    let (dx, dy) = (f64::from(b.x) - f64::from(a.x), f64::from(b.y) - f64::from(a.y));
    if dy.abs() < 1.0 {
        return (low, high);
    }
    let t = ((f64::from(y) - f64::from(a.y)) / dy).clamp(0.0, 1.0);
    let centre = f64::from(a.x) + t * dx;
    let half = radius * dx.hypot(dy) / dy.abs();
    (low.max((centre - half).floor() as i32), high.min((centre + half).ceil() as i32))
}

pub(super) fn stamp(cells: &mut [i32], corner: V2, pitch: i32, shape: &ShapeRef<'_>, reach: i32) -> usize {
    let limit = reach + CAP;
    let bbox = shape.bbox(limit);
    let first = |low: i32, origin: i32| (low - origin).div_euclid(pitch).max(0);
    let last = |high: i32, origin: i32| (high - origin).div_euclid(pitch).min(TILE - 1);
    let (x0, x1) = (first(bbox.left(), corner.x), last(bbox.right(), corner.x));
    let (y0, y1) = (first(bbox.top(), corner.y), last(bbox.bottom(), corner.y));
    let mut touched = 0;
    for iy in y0..=y1 {
        let y = corner.y + iy * pitch;
        let (low, high) = span(shape, reach, y, bbox.left(), bbox.right());
        for ix in first(low, corner.x).max(x0)..=last(high, corner.x).min(x1) {
            let mut actual = 0;
            let at = V2::new(corner.x + ix * pitch, y);
            if shape.collide_seg(&Seg::new(at, at), limit, Some(&mut actual), None) {
                let cell = &mut cells[(iy * TILE + ix) as usize];
                *cell = (*cell).min(actual - reach);
                touched += 1;
            }
        }
    }
    touched
}

impl Field<'_> {
    fn corner(&self, tx: i32, ty: i32) -> V2 {
        V2::new(self.request.from.x + tx * TILE * self.pitch, self.request.from.y + ty * TILE * self.pitch)
    }

    fn probe(&mut self, probe: FieldProbe, tx: i32, ty: i32, reach: i32) -> Box<[i32]> {
        let corner = self.corner(tx, ty);
        let pitch = self.pitch;
        let half = TILE * pitch / 2;
        let radius = (f64::from(half) * std::f64::consts::SQRT_2).ceil() as i32 + reach + CAP;
        let mut cells = vec![CAP; CELLS].into_boxed_slice();
        let (mut obstacles, mut stamped) = (0, 0);
        let started = std::time::Instant::now();
        self.tool.visit_obstacles(self.request.net, self.request.partner, probe, V2::new(corner.x + half, corner.y + half), radius, &mut |shape, reach, _| {
            obstacles += 1;
            stamped += stamp(&mut cells, corner, pitch, &shape, reach);
        });
        self.work.stamp_ns += started.elapsed().as_nanos() as u64;
        self.work.tiles += 1;
        self.work.obstacles += obstacles;
        self.work.stamped += stamped;
        cells
    }

    fn tile(&mut self, layer: u8, tx: i32, ty: i32) -> usize {
        let key = (layer, tx, ty);
        if self.last.0 == key {
            return self.last.1 as usize;
        }
        let slot = match self.index.get(&key) {
            Some(&slot) => slot,
            None => {
                let width = self.request.width;
                let slack = self.probe(FieldProbe::Track { layer: self.request.layers[layer as usize], width }, tx, ty, width / 2);
                self.tiles.push(Tile { slack, cost: vec![u32::MAX; CELLS].into_boxed_slice(), from: vec![UNSEEN; CELLS].into_boxed_slice() });
                let slot = (self.tiles.len() - 1) as u32;
                self.index.insert(key, slot);
                slot
            }
        };
        self.last = (key, slot);
        slot as usize
    }

    fn at(&mut self, layer: u8, x: i32, y: i32) -> (usize, usize) {
        let tile = self.tile(layer, x.div_euclid(TILE), y.div_euclid(TILE));
        (tile, (y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize)
    }

    fn via_slack(&mut self, x: i32, y: i32) -> i32 {
        let key = (x.div_euclid(TILE), y.div_euclid(TILE));
        if !self.via_tiles.contains_key(&key) {
            let (diameter, drill) = (self.request.diameter, self.request.drill);
            let cells = self.probe(FieldProbe::Via { diameter, drill }, key.0, key.1, diameter / 2);
            self.via_tiles.insert(key, cells);
        }
        self.via_tiles[&key][(y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize]
    }
}

fn octile(dx: i32, dy: i32) -> u32 {
    let (dx, dy) = (dx.unsigned_abs(), dy.unsigned_abs());
    STEP * dx.max(dy) + (DIAGONAL - STEP) * dx.min(dy)
}

fn turn_cost(from: u8, to: u8) -> Option<u32> {
    if from >= 8 {
        return Some(0);
    }
    let delta = (i32::from(from) - i32::from(to)).rem_euclid(8);
    match delta.min(8 - delta) {
        0 => Some(0),
        1 => Some(TURN),
        2 => Some(SHARP),
        _ => None,
    }
}

fn widest(field: &mut Field<'_>, goal: (i32, i32), is_target: &[bool], window: (i32, i32, i32, i32)) -> Option<Neck> {
    for tile in &mut field.tiles {
        tile.cost.fill(u32::MAX);
        tile.from.fill(UNSEEN);
    }
    let request = field.request;
    let floor = CAP + request.width.max(request.diameter);
    let badness = |slack: i32| (floor - slack.min(CAP)).max(0) as u32;
    let mut open: BinaryHeap<Reverse<(u32, u32, u8, i32, i32)>> = BinaryHeap::new();
    for &layer in &request.source {
        let Some(layer) = request.layers.iter().position(|&known| known == layer) else { continue };
        let (tile, slot) = field.at(layer as u8, 0, 0);
        let worst = badness(field.tiles[tile].slack[slot]);
        field.tiles[tile].cost[slot] = worst;
        field.tiles[tile].from[slot] = START;
        open.push(Reverse((worst, 0, layer as u8, 0, 0)));
    }
    let mut expanded = 0;
    let mut reached = None;
    while let Some(Reverse((worst, steps, layer, x, y))) = open.pop() {
        let (tile, slot) = field.at(layer, x, y);
        if field.tiles[tile].cost[slot] != worst || field.tiles[tile].from[slot] == UNSEEN {
            continue;
        }
        if (x, y) == goal && is_target[layer as usize] {
            reached = Some((layer, worst));
            break;
        }
        expanded += 1;
        if expanded > BUDGET {
            return None;
        }
        for direction in 0..8u8 {
            let (nx, ny) = (x + DX[direction as usize], y + DY[direction as usize]);
            if nx < window.0 || nx > window.1 || ny < window.2 || ny > window.3 {
                continue;
            }
            let (next_tile, next_slot) = field.at(layer, nx, ny);
            let next = &mut field.tiles[next_tile];
            let next_worst = worst.max(badness(next.slack[next_slot]));
            if next_worst < next.cost[next_slot] {
                next.cost[next_slot] = next_worst;
                next.from[next_slot] = direction;
                open.push(Reverse((next_worst, steps + 1, layer, nx, ny)));
            }
        }
        if request.vias {
            let via = badness(field.via_slack(x, y));
            for other in 0..request.layers.len() as u8 {
                if other == layer {
                    continue;
                }
                let (next_tile, next_slot) = field.at(other, x, y);
                let next = &mut field.tiles[next_tile];
                let next_worst = worst.max(via).max(badness(next.slack[next_slot]));
                if next_worst < next.cost[next_slot] {
                    next.cost[next_slot] = next_worst;
                    next.from[next_slot] = 8 + layer;
                    open.push(Reverse((next_worst, steps + 1, other, x, y)));
                }
            }
        }
    }
    let (mut layer, worst) = reached?;
    let slack = floor - worst as i32;
    let (mut x, mut y) = goal;
    let pitch = field.pitch;
    let point = |x: i32, y: i32| V2::new(request.from.x + x * pitch, request.from.y + y * pitch);
    let proven = f64::from(slack) < -f64::from(pitch) * std::f64::consts::FRAC_1_SQRT_2;
    loop {
        let (tile, slot) = field.at(layer, x, y);
        let from = field.tiles[tile].from[slot];
        let on = request.layers[layer as usize];
        if badness(field.tiles[tile].slack[slot]) == worst || from == START {
            let blocker = witness(field, FieldProbe::Track { layer: on, width: request.width }, point(x, y));
            return Some(Neck { slack, at: point(x, y), layer: Some(on), proven, blocker });
        }
        if from >= 8 {
            if badness(field.via_slack(x, y)) == worst {
                let blocker = witness(field, FieldProbe::Via { diameter: request.diameter, drill: request.drill }, point(x, y));
                return Some(Neck { slack, at: point(x, y), layer: None, proven, blocker });
            }
            layer = from - 8;
            continue;
        }
        x -= DX[from as usize];
        y -= DY[from as usize];
    }
}

fn witness(field: &mut Field<'_>, probe: FieldProbe, at: V2) -> Option<Blocker> {
    let mut worst: Option<(i32, Blocker)> = None;
    let radius = field.request.width.max(field.request.diameter) + CAP;
    field.tool.visit_obstacles(field.request.net, field.request.partner, probe, at, radius, &mut |shape, reach, net| {
        let mut gap = 0;
        if shape.collide_seg(&Seg::new(at, at), reach + CAP, Some(&mut gap), None) && worst.is_none_or(|(slack, _)| gap - reach < slack) {
            worst = Some((gap - reach, Blocker { net, gap, needed: reach }));
        }
    });
    worst.map(|(_, blocker)| blocker)
}

pub(super) fn search(tool: &mut RouterTool, request: &Request<'_>, pitch: i32, strict: bool) -> Result<Found, Blocked> {
    let started = std::time::Instant::now();
    let mut before = Work::default();
    let mut outcome = search_at(tool, request, pitch, strict, EFFORTS[0], false);
    if matches!(&outcome, Err(blocked) if blocked.spent) {
        if let Err(blocked) = &outcome {
            before = blocked.work;
        }
        outcome = search_at(tool, request, pitch, strict, EFFORTS[1], true);
    }
    let work = match &mut outcome {
        Ok(found) => &mut found.work,
        Err(blocked) => &mut blocked.work,
    };
    work.add(before);
    work.search_ns = started.elapsed().as_nanos() as u64;
    outcome
}

fn search_at(tool: &mut RouterTool, request: &Request<'_>, pitch: i32, strict: bool, (greed, budget): (u32, usize), last: bool) -> Result<Found, Blocked> {
    let margin = pitch / 10;
    let floor = if strict { margin } else { -(f64::from(pitch) * std::f64::consts::FRAC_1_SQRT_2) as i32 };
    let tight = |slack: i32| if slack < margin { MAYBE } else { 0 };
    let cell = |point: V2| ((f64::from(point.x - request.from.x) / f64::from(pitch)).round() as i32, (f64::from(point.y - request.from.y) / f64::from(pitch)).round() as i32);
    let goal = cell(request.to);
    let via_cost = (request.via_cost / i64::from(pitch)) as u32 * STEP;
    let near = VIA_NEAR_END / pitch;
    let layer_index = |layer: PcbLayerId| request.layers.iter().position(|&known| known == layer).map(|index| index as u8);
    let is_target: Vec<bool> = request.layers.iter().map(|layer| request.target.contains(layer)).collect();
    let reach = REACH / pitch;
    let (min_x, max_x) = (0.min(goal.0) - reach, 0.max(goal.0) + reach);
    let (min_y, max_y) = (0.min(goal.1) - reach, 0.max(goal.1) + reach);
    let estimate = |layer: u8, x: i32, y: i32| octile(goal.0 - x, goal.1 - y) + if is_target[layer as usize] { 0 } else { via_cost };
    let priority = |cost: u32, layer: u8, x: i32, y: i32| cost + octile(goal.0 - x, goal.1 - y) * greed / 4 + if is_target[layer as usize] { 0 } else { via_cost };

    let mut field = Field { tool, request, pitch, tiles: Vec::new(), index: FxHashMap::default(), last: ((u8::MAX, 0, 0), 0), via_tiles: FxHashMap::default(), work: Work::default() };
    let mut open: BinaryHeap<Reverse<(u32, u32, u8, i32, i32, u32)>> = BinaryHeap::new();
    let mut started = false;
    for &layer in &request.source {
        let Some(layer) = layer_index(layer) else { continue };
        let (tile, slot) = field.at(layer, 0, 0);
        if field.tiles[tile].slack[slot] < floor {
            continue;
        }
        field.tiles[tile].cost[slot] = 0;
        field.tiles[tile].from[slot] = START;
        let h = estimate(layer, 0, 0);
        open.push(Reverse((h, h, layer, 0, 0, 0)));
        started = true;
    }
    if !started {
        return Err(Blocked { reason: "the start point has no room for a track of this width on its layers".to_string(), neck: None, spent: false, work: field.work });
    }

    let mut reached = None;
    while let Some(Reverse((_, _, layer, x, y, cost))) = open.pop() {
        let (tile, slot) = field.at(layer, x, y);
        if field.tiles[tile].cost[slot] != cost {
            continue;
        }
        if (x, y) == goal && is_target[layer as usize] {
            reached = Some(layer);
            break;
        }
        field.work.expanded += 1;
        if field.work.expanded > budget {
            break;
        }
        let arrived = field.tiles[tile].from[slot];
        for direction in 0..8u8 {
            let Some(turn) = turn_cost(arrived, direction) else { continue };
            let (nx, ny) = (x + DX[direction as usize], y + DY[direction as usize]);
            if nx < min_x || nx > max_x || ny < min_y || ny > max_y {
                continue;
            }
            let (next_tile, next_slot) = field.at(layer, nx, ny);
            let next = &mut field.tiles[next_tile];
            if next.slack[next_slot] < floor {
                continue;
            }
            let next_cost = cost + if direction % 2 == 0 { STEP } else { DIAGONAL } + turn + tight(next.slack[next_slot]);
            if next_cost < next.cost[next_slot] {
                next.cost[next_slot] = next_cost;
                next.from[next_slot] = direction;
                open.push(Reverse((priority(next_cost, layer, nx, ny), estimate(layer, nx, ny), layer, nx, ny, next_cost)));
            }
        }
        let far_from_ends = x.abs().max(y.abs()) >= near && (x - goal.0).abs().max((y - goal.1).abs()) >= near;
        let here = V2::new(request.from.x + x * pitch, request.from.y + y * pitch);
        let via_slack = if request.vias && arrived < 8 && far_from_ends { field.via_slack(x, y) } else { floor - 1 };
        if via_slack >= floor && !(request.no_via)(here) {
            for other in 0..request.layers.len() as u8 {
                if other == layer {
                    continue;
                }
                let (next_tile, next_slot) = field.at(other, x, y);
                let next = &mut field.tiles[next_tile];
                if next.slack[next_slot] < floor {
                    continue;
                }
                let next_cost = cost + via_cost + tight(via_slack) + tight(next.slack[next_slot]);
                if next_cost < next.cost[next_slot] {
                    next.cost[next_slot] = next_cost;
                    next.from[next_slot] = 8 + layer;
                    open.push(Reverse((priority(next_cost, other, x, y), estimate(other, x, y), other, x, y, next_cost)));
                }
            }
        }
    }

    let Some(mut layer) = reached else {
        let spent = field.work.expanded > budget;
        if spent && !last {
            return Err(Blocked { reason: String::new(), neck: None, spent, work: field.work });
        }
        let neck = widest(&mut field, goal, &is_target, (min_x, max_x, min_y, max_y));
        let reason = match (spent, neck) {
            (_, Some(_)) => String::new(),
            (true, None) => format!("no path within {budget} cells of search"),
            (false, None) => format!("no path within {} mm of the connection", REACH / 1_000_000),
        };
        return Err(Blocked { reason, neck, spent, work: field.work });
    };

    let (mut x, mut y) = goal;
    let mut points: Vec<Waypoint> = Vec::new();
    let mut heading = UNSEEN;
    let mut vias = 0;
    let mut tight_cells = 0;
    let point = |x: i32, y: i32| V2::new(request.from.x + x * pitch, request.from.y + y * pitch);
    points.push(Waypoint { at: point(x, y), via_to: None });
    loop {
        let (tile, slot) = field.at(layer, x, y);
        let from = field.tiles[tile].from[slot];
        tight_cells += usize::from(field.tiles[tile].slack[slot] < margin);
        if from == START {
            break;
        }
        if from >= 8 {
            points.push(Waypoint { at: point(x, y), via_to: Some(request.layers[layer as usize]) });
            layer = from - 8;
            heading = UNSEEN;
            vias += 1;
            continue;
        }
        if heading != UNSEEN && heading != from {
            points.push(Waypoint { at: point(x, y), via_to: None });
        }
        heading = from;
        x -= DX[from as usize];
        y -= DY[from as usize];
    }
    points.reverse();
    Ok(Found { start_layer: request.layers[layer as usize], points, vias, tight: tight_cells, work: field.work })
}
