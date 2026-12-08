use std::cmp::Reverse;

use crate::geom::seg::Seg;
use crate::geom::V2;
use crate::pcb::layer::PcbLayerId;
use crate::router::pns_item::NetHandle;
use crate::router::router_tool::{FieldProbe, RouterTool};

mod grid;
mod levels;
mod open;
mod stamp;
mod store;

use grid::{Grid, Window};
use levels::Levels;
use open::{Entry, Open};
pub(super) use stamp::stamp;
use store::Key;
pub(super) use store::{TileStore, WorldStamp};

pub(super) const PITCH: i32 = 50_000;
const REFINE: [i32; 5] = [6_000, 600, 60, 6, 1];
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
const UNKNOWN: u8 = 2;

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
    pub(super) world: WorldStamp,
    pub(super) at_end: &'r dyn Fn(V2) -> bool,
    pub(super) bias: Option<&'r Bias>,
}

const UNCOUPLED: u32 = 100;
const LOOSE: u32 = 30;
const IN_NECK: u32 = 800;
const VIA_IN_NECK: u32 = 8_000;
const NECK_MARGIN: i32 = 50_000;

#[derive(Debug, Clone, Default)]
pub(super) struct Bias {
    pub(super) partner: Vec<(Option<PcbLayerId>, Seg)>,
    pub(super) necks: Vec<(Option<PcbLayerId>, V2)>,
    pub(super) pitch: i32,
}

fn within(a: V2, b: V2, reach: i32) -> bool {
    i64::from(a.x - b.x).pow(2) + i64::from(a.y - b.y).pow(2) < i64::from(reach).pow(2)
}

impl Bias {
    fn track(&self, layer: PcbLayerId, at: V2, width: i32, diameter: i32) -> u32 {
        let gap = self.pitch - width + NECK_MARGIN;
        let necks = self.necks.iter().filter(|&&(on, neck)| match on {
            Some(on) => on == layer && within(at, neck, width + gap),
            None => within(at, neck, (diameter + width) / 2 + gap),
        });
        let necks = IN_NECK * necks.count() as u32;
        if self.partner.is_empty() {
            return necks;
        }
        let pitch = i64::from(self.pitch);
        let beside = self.partner.iter().filter(|(on, _)| on.is_none_or(|on| on == layer));
        let closest = beside.map(|(_, seg)| seg.squared_distance(at)).min().unwrap_or(i64::MAX);
        necks + if closest <= (pitch * 3 / 2).pow(2) { 0 } else if closest <= (pitch * 2).pow(2) { LOOSE } else { UNCOUPLED }
    }

    fn via(&self, at: V2, width: i32, diameter: i32) -> u32 {
        let gap = self.pitch - width + NECK_MARGIN;
        let necks = self.necks.iter().filter(|&&(on, neck)| within(at, neck, if on.is_some() { (diameter + width) / 2 + gap } else { diameter + gap }));
        VIA_IN_NECK * necks.count() as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Closed {
    layer: Option<u8>,
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Pinch {
    pub(super) cell: Closed,
    pub(super) neck: Neck,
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
    pub(super) pinches: Vec<Pinch>,
    pub(super) band: Vec<Closed>,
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

#[derive(Clone, Copy)]
struct Cell {
    slack: i32,
    cost: u32,
    from: u8,
}


struct Field<'t> {
    tool: &'t mut RouterTool,
    request: &'t Request<'t>,
    pitch: i32,
    tiles: Vec<Box<[Cell]>>,
    track_grid: Grid,
    via_grid: Grid,
    via_tiles: Vec<Box<[i32]>>,
    allowed_grid: Grid,
    allowed_tiles: Vec<Box<[u8]>>,
    closed: &'t [Closed],
    store: &'t mut TileStore,
    reuse: bool,
    work: Work,
}

impl Field<'_> {
    fn corner(&self, tx: i32, ty: i32) -> V2 {
        V2::new(self.request.from.x + tx * TILE * self.pitch, self.request.from.y + ty * TILE * self.pitch)
    }

    fn raster(&mut self, probe: FieldProbe, corner: V2, pitch: i32, reach: i32) -> Box<[i32]> {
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

    fn board_tile(&mut self, probe: FieldProbe, tx: i32, ty: i32, reach: i32) -> Box<[i32]> {
        let corner = self.corner(tx, ty);
        if !self.reuse {
            return self.raster(probe, corner, self.pitch, reach);
        }
        let key = Key { world: self.request.world, net: self.request.net, partner: self.request.partner, probe, corner };
        if let Some(kept) = self.store.get(&key) {
            self.work.tiles += 1;
            self.work.obstacles += kept.obstacles;
            self.work.stamped += kept.stamped;
            return kept.cells();
        }
        let Work { obstacles, stamped, .. } = self.work;
        let cells = self.raster(probe, corner, self.pitch, reach);
        self.store.keep(key, &cells, self.work.obstacles - obstacles, self.work.stamped - stamped);
        cells
    }

    fn close(&self, cells: &mut [i32], layer: Option<u8>, tx: i32, ty: i32) {
        for closed in self.closed.iter().filter(|closed| closed.layer == layer && closed.x.div_euclid(TILE) == tx && closed.y.div_euclid(TILE) == ty) {
            cells[(closed.y.rem_euclid(TILE) * TILE + closed.x.rem_euclid(TILE)) as usize] = -CAP;
        }
    }

    fn tile(&mut self, layer: u8, tx: i32, ty: i32) -> usize {
        let place = self.track_grid.place(layer, tx, ty);
        if let Some(slot) = self.track_grid.get(place) {
            return slot;
        }
        let width = self.request.width;
        let mut slack = self.board_tile(FieldProbe::Track { layer: self.request.layers[layer as usize], width }, tx, ty, width / 2);
        self.close(&mut slack, Some(layer), tx, ty);
        self.tiles.push(slack.iter().map(|&slack| Cell { slack, cost: u32::MAX, from: UNSEEN }).collect());
        self.track_grid.set(place, self.tiles.len() - 1);
        self.tiles.len() - 1
    }

    fn at(&mut self, layer: u8, x: i32, y: i32) -> (usize, usize) {
        let tile = self.tile(layer, x.div_euclid(TILE), y.div_euclid(TILE));
        (tile, (y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize)
    }

    fn via_slack(&mut self, x: i32, y: i32) -> i32 {
        let (tx, ty) = (x.div_euclid(TILE), y.div_euclid(TILE));
        let place = self.via_grid.place(0, tx, ty);
        let tile = match self.via_grid.get(place) {
            Some(tile) => tile,
            None => {
                let (diameter, drill) = (self.request.diameter, self.request.drill);
                let mut slack = self.board_tile(FieldProbe::Via { diameter, drill }, tx, ty, diameter / 2);
                self.close(&mut slack, None, tx, ty);
                self.via_tiles.push(slack);
                self.via_grid.set(place, self.via_tiles.len() - 1);
                self.via_tiles.len() - 1
            }
        };
        self.via_tiles[tile][(y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize]
    }

    fn via_allowed(&mut self, x: i32, y: i32) -> bool {
        let place = self.allowed_grid.place(0, x.div_euclid(TILE), y.div_euclid(TILE));
        let tile = self.allowed_grid.get(place).unwrap_or_else(|| {
            self.allowed_tiles.push(vec![UNKNOWN; CELLS].into_boxed_slice());
            self.allowed_grid.set(place, self.allowed_tiles.len() - 1);
            self.allowed_tiles.len() - 1
        });
        let slot = (y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize;
        if self.allowed_tiles[tile][slot] == UNKNOWN {
            let here = V2::new(self.request.from.x + x * self.pitch, self.request.from.y + y * self.pitch);
            self.allowed_tiles[tile][slot] = u8::from(!(self.request.no_via)(here));
        }
        self.allowed_tiles[tile][slot] == 1
    }

    fn slack_at(&mut self, (probe, reach): (FieldProbe, i32), at: V2) -> i32 {
        self.raster(probe, V2::new(at.x - TILE / 2, at.y - TILE / 2), 1, reach)[(TILE / 2 * TILE + TILE / 2) as usize]
    }

    fn refine(&mut self, probes: &[(FieldProbe, i32)], at: V2) -> (i32, V2) {
        let half = self.pitch / 2;
        let (mut best, mut point) = (i32::MIN, at);
        for step in REFINE {
            let corner = V2::new(point.x - TILE / 2 * step, point.y - TILE / 2 * step);
            let mut cells = vec![CAP; CELLS].into_boxed_slice();
            for &(probe, reach) in probes {
                for (cell, slack) in cells.iter_mut().zip(self.raster(probe, corner, step, reach)) {
                    *cell = (*cell).min(slack);
                }
            }
            let key = |slack: i32, here: V2| (slack, Reverse((i64::from(here.x - at.x).pow(2) + i64::from(here.y - at.y).pow(2), here.y, here.x)));
            for (index, &slack) in cells.iter().enumerate() {
                let here = V2::new(corner.x + index as i32 % TILE * step, corner.y + index as i32 / TILE * step);
                if (here.x - at.x).abs() <= half && (here.y - at.y).abs() <= half && key(slack, here) > key(best, point) {
                    (best, point) = (slack, here);
                }
            }
            if best >= 0 {
                break;
            }
        }
        (best, point)
    }

    fn leg_slack(&mut self, layer: PcbLayerId, a: V2, b: V2) -> i32 {
        let width = self.request.width;
        let centre = V2::new((a.x + b.x) / 2, (a.y + b.y) / 2);
        let radius = (f64::from(b.x - a.x).hypot(f64::from(b.y - a.y)) / 2.0).ceil() as i32 + width / 2 + CAP;
        let mut worst = CAP;
        self.tool.visit_obstacles(self.request.net, self.request.partner, FieldProbe::Track { layer, width }, centre, radius, &mut |shape, reach, _| {
            let mut gap = 0;
            if shape.collide_seg(&Seg::new(a, b), reach + CAP, Some(&mut gap), None) {
                worst = worst.min(gap - reach);
            }
        });
        worst
    }

    fn bend(&mut self, layer: PcbLayerId, a: V2, b: V2) -> Option<V2> {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let diagonal = dx.abs().min(dy.abs());
        if diagonal == 0 || dx.abs() == dy.abs() {
            return None;
        }
        let step = V2::new(diagonal * dx.signum(), diagonal * dy.signum());
        let room = |field: &mut Self, corner: V2| field.leg_slack(layer, a, corner).min(field.leg_slack(layer, corner, b));
        let (early, late) = (V2::new(a.x + step.x, a.y + step.y), V2::new(b.x - step.x, b.y - step.y));
        Some(if room(self, early) >= room(self, late) { early } else { late })
    }
}

fn octile(dx: i32, dy: i32) -> u32 {
    let (dx, dy) = (dx.unsigned_abs(), dy.unsigned_abs());
    STEP * dx.max(dy) + (DIAGONAL - STEP) * dx.min(dy)
}

const NO_TURN: u32 = u32::MAX;
const TURNS: [[u32; 8]; 9] = turns();

const fn turns() -> [[u32; 8]; 9] {
    let mut table = [[0; 8]; 9];
    let mut from = 0;
    while from < 8 {
        let mut to = 0;
        while to < 8 {
            let delta = (from + 8 - to) % 8;
            let eighths = if delta > 4 { 8 - delta } else { delta };
            table[from][to] = match eighths {
                0 => 0,
                1 => TURN,
                2 => SHARP,
                _ => NO_TURN,
            };
            to += 1;
        }
        from += 1;
    }
    table
}

fn widest(field: &mut Field<'_>, goal: (i32, i32), is_target: &[bool], window: (i32, i32, i32, i32)) -> Option<Neck> {
    for cell in field.tiles.iter_mut().flat_map(|tile| tile.iter_mut()) {
        cell.cost = u32::MAX;
        cell.from = UNSEEN;
    }
    let request = field.request;
    let floor = CAP + request.width.max(request.diameter);
    let badness = |slack: i32| (floor - slack.min(CAP)).max(0) as u32;
    let mut open = Levels::default();
    for &layer in &request.source {
        let Some(layer) = request.layers.iter().position(|&known| known == layer) else { continue };
        let (tile, slot) = field.at(layer as u8, 0, 0);
        let cell = &mut field.tiles[tile][slot];
        let worst = badness(cell.slack);
        cell.cost = worst;
        cell.from = START;
        open.push(worst, 0, (layer as u8, 0, 0));
    }
    let mut expanded = 0;
    let mut reached = None;
    while let Some((worst, steps, (layer, x, y))) = open.pop() {
        let (tile, slot) = field.at(layer, x, y);
        if field.tiles[tile][slot].cost != worst || field.tiles[tile][slot].from == UNSEEN {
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
            let next = &mut field.tiles[next_tile][next_slot];
            let next_worst = worst.max(badness(next.slack));
            if next_worst < next.cost {
                next.cost = next_worst;
                next.from = direction;
                open.push(next_worst, steps + 1, (layer, nx, ny));
            }
        }
        let near = VIA_NEAR_END / field.pitch;
        if request.vias && x.abs().max(y.abs()) >= near && (x - goal.0).abs().max((y - goal.1).abs()) >= near && field.via_allowed(x, y) {
            let via = badness(field.via_slack(x, y));
            for other in 0..request.layers.len() as u8 {
                if other == layer {
                    continue;
                }
                let (next_tile, next_slot) = field.at(other, x, y);
                let next = &mut field.tiles[next_tile][next_slot];
                let next_worst = worst.max(via).max(badness(next.slack));
                if next_worst < next.cost {
                    next.cost = next_worst;
                    next.from = 8 + layer;
                    open.push(next_worst, steps + 1, (other, x, y));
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
        let Cell { slack: here, from, .. } = field.tiles[tile][slot];
        let on = request.layers[layer as usize];
        if badness(here) == worst || from == START {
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

pub(super) fn search(tool: &mut RouterTool, request: &Request<'_>, strict: bool, closed: &[Closed], store: &mut TileStore) -> Result<Found, Blocked> {
    let started = std::time::Instant::now();
    let mut before = Work::default();
    let mut outcome = search_at(tool, request, strict, closed, store, EFFORTS[0], false);
    if matches!(&outcome, Err(blocked) if blocked.spent) {
        if let Err(blocked) = &outcome {
            before = blocked.work;
        }
        outcome = search_at(tool, request, strict, closed, store, EFFORTS[1], true);
    }
    let work = match &mut outcome {
        Ok(found) => &mut found.work,
        Err(blocked) => &mut blocked.work,
    };
    work.add(before);
    work.search_ns = started.elapsed().as_nanos() as u64;
    outcome
}

fn search_at(tool: &mut RouterTool, request: &Request<'_>, strict: bool, closed: &[Closed], store: &mut TileStore, (greed, budget): (u32, usize), last: bool) -> Result<Found, Blocked> {
    let pitch = if request.bias.is_some() { PITCH / 2 } else { PITCH };
    let margin = PITCH / 10;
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
    let layers = request.layers.len();

    let place = |x: i32, y: i32| V2::new(request.from.x + x * pitch, request.from.y + y * pitch);
    let biased = |layer: u8, x: i32, y: i32| request.bias.map_or(0, |bias| bias.track(request.layers[layer as usize], place(x, y), request.width, request.diameter));
    let biased_via = |x: i32, y: i32| request.bias.map_or(0, |bias| bias.via(place(x, y), request.width, request.diameter));
    let window = Window { min_x, max_x, min_y, max_y };
    let reuse = pitch == PITCH && tool.clearances_read_only_item_classes();
    let mut field = Field { tool, request, pitch, tiles: Vec::new(), track_grid: Grid::new(window, request.layers.len()), via_grid: Grid::new(window, 1), via_tiles: Vec::new(), allowed_grid: Grid::new(window, 1), allowed_tiles: Vec::new(), closed, store, reuse, work: Work::default() };
    let mut open = Open::default();
    let entry = |cost: u32, layer: u8, x: i32, y: i32| {
        let (distance, change) = (octile(goal.0 - x, goal.1 - y), if is_target[layer as usize] { 0 } else { via_cost });
        Entry { priority: cost + distance * greed / 4 + change, estimate: distance + change, layer, x, y }
    };
    let mut started = false;
    for &layer in &request.source {
        let Some(layer) = layer_index(layer) else { continue };
        let (tile, slot) = field.at(layer, 0, 0);
        let cell = &mut field.tiles[tile][slot];
        if cell.slack < floor {
            continue;
        }
        cell.cost = 0;
        cell.from = START;
        open.push(Entry { priority: estimate(layer, 0, 0), ..entry(0, layer, 0, 0) });
        started = true;
    }
    if !started {
        return Err(Blocked { reason: "the start point has no room for a track of this width on its layers".to_string(), neck: None, spent: false, work: field.work });
    }

    let mut reached = None;
    while let Some(Entry { priority: queued, layer, x, y, .. }) = open.pop() {
        let cost = queued.saturating_sub(priority(0, layer, x, y));
        let (tile, slot) = field.at(layer, x, y);
        if field.tiles[tile][slot].cost != cost {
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
        let arrived = field.tiles[tile][slot].from;
        let turns = &TURNS[usize::from(arrived.min(8))];
        let (lx, ly) = (x.rem_euclid(TILE), y.rem_euclid(TILE));
        for direction in 0..8u8 {
            let turn = turns[usize::from(direction)];
            if turn == NO_TURN {
                continue;
            }
            let (dx, dy) = (DX[direction as usize], DY[direction as usize]);
            let (nx, ny) = (x + dx, y + dy);
            if nx < min_x || nx > max_x || ny < min_y || ny > max_y {
                continue;
            }
            let (next_tile, next_slot) = if (0..TILE).contains(&(lx + dx)) && (0..TILE).contains(&(ly + dy)) { (tile, (slot as i32 + dy * TILE + dx) as usize) } else { field.at(layer, nx, ny) };
            let next = &mut field.tiles[next_tile][next_slot];
            if next.slack < floor {
                continue;
            }
            let next_cost = cost + if direction % 2 == 0 { STEP } else { DIAGONAL } + turn + tight(next.slack) + biased(layer, nx, ny);
            if next_cost < next.cost {
                next.cost = next_cost;
                next.from = direction;
                open.push(entry(next_cost, layer, nx, ny));
            }
        }
        let far_from_ends = x.abs().max(y.abs()) >= near && (x - goal.0).abs().max((y - goal.1).abs()) >= near;
        let via_slack = if request.vias && arrived < 8 && far_from_ends { field.via_slack(x, y) } else { floor - 1 };
        if via_slack >= floor && field.via_allowed(x, y) {
            let (tx, ty) = (x.div_euclid(TILE), y.div_euclid(TILE));
            let under = field.track_grid.place(0, tx, ty);
            let next_slot = (ly * TILE + lx) as usize;
            for other in 0..layers as u8 {
                if other == layer {
                    continue;
                }
                let next_tile = match field.track_grid.get(under + usize::from(other)) {
                    Some(next_tile) => next_tile,
                    None => field.tile(other, tx, ty),
                };
                let next = &mut field.tiles[next_tile][next_slot];
                if next.slack < floor {
                    continue;
                }
                let next_cost = cost + via_cost + tight(via_slack) + tight(next.slack) + biased(other, x, y) + biased_via(x, y);
                if next_cost < next.cost {
                    next.cost = next_cost;
                    next.from = 8 + layer;
                    open.push(entry(next_cost, other, x, y));
                }
            }
        }
    }

    let Some(mut layer) = reached else {
        let spent = field.work.expanded > budget;
        if spent && !last {
            return Err(Blocked { reason: String::new(), neck: None, spent, work: field.work });
        }
        let neck = widest(&mut field, goal, &is_target, (min_x, max_x, min_y, max_y)).filter(|neck| neck.slack < 0);
        let reason = match (spent, neck) {
            (_, Some(_)) => String::new(),
            (true, None) => format!("no path within {budget} cells of search"),
            (false, None) => format!("no path within {} mm of the connection", REACH / 1_000_000),
        };
        return Err(Blocked { reason, neck, spent, work: field.work });
    };

    let (mut x, mut y) = goal;
    let mut path: Vec<Step> = Vec::new();
    loop {
        let (tile, slot) = field.at(layer, x, y);
        let Cell { from, slack, .. } = field.tiles[tile][slot];
        path.push(Step { layer, x, y, from, slack });
        if from == START {
            break;
        }
        if from >= 8 {
            layer = from - 8;
            continue;
        }
        x -= DX[from as usize];
        y -= DY[from as usize];
    }
    path.reverse();
    Ok(waypoints(&mut field, &path, margin))
}

struct Step {
    layer: u8,
    x: i32,
    y: i32,
    from: u8,
    slack: i32,
}

fn waypoints(field: &mut Field<'_>, path: &[Step], margin: i32) -> Found {
    let request = field.request;
    let pitch = field.pitch;
    let place = |step: &Step| V2::new(request.from.x + step.x * pitch, request.from.y + step.y * pitch);
    let short: Vec<bool> = path.iter().map(|step| step.slack < margin && !(request.at_end)(place(step))).collect();
    let mut wanted = vec![false; path.len()];
    let mut first = 0;
    while first < path.len() {
        if !short[first] {
            first += 1;
            continue;
        }
        let end = (first..path.len()).find(|&index| !short[index] || path[index].layer != path[first].layer).unwrap_or(path.len());
        let lowest = (first..end).min_by_key(|&index| path[index].slack).unwrap_or(first);
        for index in [first, lowest, end - 1] {
            wanted[index] = true;
        }
        first = end;
    }

    let mut points: Vec<Waypoint> = Vec::new();
    let mut pinches: Vec<Pinch> = Vec::new();
    let mut vias = 0;
    let mut previous: Option<(V2, bool)> = None;
    for (index, step) in path.iter().enumerate().skip(usize::from(path.len() > 1)) {
        let next = path.get(index + 1);
        let via_to = next.filter(|next| next.from >= 8).map(|next| next.layer);
        let corner = match next {
            None => true,
            Some(next) => step.from < 8 && next.from < 8 && step.from != next.from,
        };
        let after_via = step.from >= 8 && via_to.is_none();
        if via_to.is_none() && !(corner || (wanted[index] && !after_via)) {
            continue;
        }
        let mut at = place(step);
        let judged = !(request.at_end)(at) && (short[index] || via_to.is_some_and(|_| field.via_slack(step.x, step.y) < margin));
        if judged {
            let track = |layer: u8| (FieldProbe::Track { layer: request.layers[layer as usize], width: request.width }, request.width / 2);
            let mut probes = vec![track(step.layer)];
            if let Some(to) = via_to {
                probes.push(track(to));
                probes.push((FieldProbe::Via { diameter: request.diameter, drill: request.drill }, request.diameter / 2));
            }
            let (slack, best) = field.refine(&probes, at);
            if slack < 0 {
                let tightest = (0..probes.len()).min_by_key(|&index| (field.slack_at(probes[index], best), (index + 1) % probes.len())).unwrap_or(0);
                let via = via_to.is_some() && tightest + 1 == probes.len();
                let on = via_to.filter(|_| tightest == 1).unwrap_or(step.layer);
                let blocker = witness(field, probes[tightest].0, best);
                let layer = (!via).then(|| request.layers[on as usize]);
                pinches.push(Pinch { cell: Closed { layer: (!via).then_some(on), x: step.x, y: step.y }, neck: Neck { slack, at: best, layer, proven: true, blocker } });
            }
            at = best;
        }
        let moved = at != place(step);
        if let Some((from, was_moved)) = previous {
            if moved || was_moved {
                if let Some(corner) = field.bend(request.layers[step.layer as usize], from, at) {
                    points.push(Waypoint { at: corner, via_to: None });
                }
            }
        }
        previous = Some((at, moved));
        vias += usize::from(via_to.is_some());
        points.push(Waypoint { at, via_to: via_to.map(|layer| request.layers[layer as usize]) });
    }
    let tight = path.iter().filter(|step| step.slack < margin).count();
    let band = path.iter().zip(&short).filter(|(_, short)| **short).map(|(step, _)| Closed { layer: Some(step.layer), x: step.x, y: step.y }).collect();
    Found { start_layer: request.layers[path[0].layer as usize], points, vias, tight, pinches, band, work: field.work }
}

#[cfg(test)]
mod tests;
