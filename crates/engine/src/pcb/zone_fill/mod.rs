// Port of KiCad 10.0.8 pcbnew/zone_filler.cpp (ZONE_FILLER::Fill and its helpers), with FillAllZones of
// pcbnew/tools/zone_filler_tool.cpp.

mod connect;
mod copper;
mod dag;
mod hatch;
mod memo;
pub(crate) mod items;
mod spokes;
#[cfg(test)]
mod tests;
mod zone_geom;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex, OnceLock};

use rayon::prelude::*;

use crate::geom::box2::Box2I;
pub use crate::geom::memo::Memo;
use crate::geom::op_trace::{self, Stages};
use crate::geom::poly_containment_index::PolyContainmentIndex;
use crate::geom::shape::ShapeRef;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::{ShapePolySet, Threads};
use crate::geom::stl_sort;
use crate::progress_reporter::ProgressReporter;
use crate::project::local_settings::LocalSettings;
use crate::project::project_file::ProjectFile;

use super::board::Board;
use super::board_connected_item::ItemRef;
use super::board_outline::board_polygon_outlines;
use super::component_class::{combined_component_classes, ComponentClass, ComponentClassSettings};
use super::connectivity::algo::IsolatedIslands;
use super::connectivity::ConnectivityData;
use super::design_settings::BoardDesignSettings;
use super::drc::cache::{biggest_clearance_value, max_clearance_value};
use super::drc::engine::DrcEngine;
use super::drc::geometry::{zone_bbox, zone_outline_poly_set, Courtyard};
use super::expr::item::ItemId;
use super::expr::ExprBoard;
use super::layer::{Lset, PcbLayerId, EDGE_CUTS, MARGIN};
use super::net_settings::NetSettings;
use super::pad::ZoneLayerOverride;
use super::polyline::{LineChain, SHAPE_IS_PT};
use super::teardrop::update_teardrops;
use super::track::BoardTrack;
use super::zone::{CornerSmoothing, IslandRemovalMode, Zone};

pub use memo::{enabled as fill_memo_policy, for_board as fill_memo_for_board, Owner as FillMemoOwner, owned_stats as fill_memo_stats, release as release_fill_memo, release_all as release_all_fill_memos, set_enabled as set_fill_memo_enabled, set_min_vertices as set_fill_memo_min_vertices};

pub use zone_geom::higher_priority;

const EXTRA_CLEARANCE: i32 = 500;

pub const MAX_REFILL_ITERATIONS: usize = 8;

#[derive(Clone, Copy)]
pub struct FillRules<'a> {
    pub design: &'a BoardDesignSettings,
    pub net_settings: &'a NetSettings,
    pub project: Option<&'a ProjectFile>,
    pub rules_path: Option<&'a Path>,
    pub prototype_zone_fill: bool,
    pub iterative_refill: bool,
    pub progress: Option<&'a ProgressReporter>,
    pub memo: Option<&'a Memo>,
}

pub const REFILL_PHASES: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FillReport {
    pub refill_converged: bool,
}

pub fn fill_all_zones(board: &mut Board, rules: &FillRules) -> FillReport {
    let connectivity = {
        let _scope = op_trace::scope("teardrops");
        update_teardrops(board, rules)
    };
    let zones: Vec<u32> = (0..board.zones.len() as u32).collect();
    fill_with_connectivity(board, rules, &zones, connectivity)
}

fn fill_every_zone(board: &mut Board, rules: &FillRules) -> FillReport {
    let zones: Vec<u32> = (0..board.zones.len() as u32).collect();
    fill(board, rules, &zones)
}

pub fn fill_board_zones_without_teardrops(board: &mut Board, path: &Path) -> FillReport {
    with_board_rules(board, path, fill_every_zone)
}

pub fn fill_board_zones(board: &mut Board, path: &Path) -> FillReport {
    with_board_rules(board, path, fill_all_zones)
}

pub fn fill_board_zones_subset(board: &mut Board, path: &Path, zones: &[u32]) -> FillReport {
    with_board_rules(board, path, |board, rules| fill(board, rules, zones))
}

pub fn fill_zones_with_project(board: &mut Board, path: &Path, project: &ProjectFile) -> FillReport {
    with_project_rules(board, path, Some(project.clone()), fill_every_zone)
}

pub fn fill_board_zones_with_progress(board: &mut Board, path: &Path, progress: &ProgressReporter) -> FillReport {
    memo::set_enabled(true);
    with_board_rules(board, path, |board, rules| fill_all_zones(board, &FillRules { progress: Some(progress), ..*rules }))
}

pub fn update_board_teardrops_after_edit(
    board: &mut Board,
    path: &Path,
    project: Option<&ProjectFile>,
    anchors: &std::collections::BTreeMap<crate::kiid::Kiid, super::teardrop::ZoneAnchors>,
    edit: super::teardrop::TeardropEdit,
) {
    with_project_rules(board, path, project.cloned(), |board, rules| {
        super::teardrop::update_teardrops_after_edit(board, rules, anchors, edit);
        FillReport { refill_converged: true }
    });
}

pub fn update_board_teardrops(board: &mut Board, path: &Path, project: &ProjectFile) {
    with_project_rules(board, path, Some(project.clone()), |board, rules| {
        update_teardrops(board, rules);
        FillReport { refill_converged: true }
    });
}

pub(crate) fn with_board_rules(board: &mut Board, path: &Path, run: impl FnOnce(&mut Board, &FillRules) -> FillReport) -> FillReport {
    let project = std::fs::read_to_string(path.with_extension("kicad_pro")).ok().and_then(|text| ProjectFile::parse(&text).ok());
    with_project_rules(board, path, project, run)
}

fn with_project_rules(board: &mut Board, path: &Path, project: Option<ProjectFile>, run: impl FnOnce(&mut Board, &FillRules) -> FillReport) -> FillReport {
    op_trace::reset();
    let _scope = op_trace::scope("rules_load");
    let read = |extension: &str| std::fs::read_to_string(path.with_extension(extension)).ok();
    let local = read("kicad_prl").and_then(|text| LocalSettings::parse(&text).ok());
    let design = BoardDesignSettings::load(project.as_ref(), board);
    let net_settings = NetSettings::load(project.as_ref(), &board.legacy);
    let rules_path = path.with_extension("kicad_dru");
    let memo = memo::for_board(path);
    let rules = FillRules {
        design: &design,
        net_settings: &net_settings,
        project: project.as_ref(),
        rules_path: rules_path.exists().then_some(rules_path.as_path()),
        prototype_zone_fill: local.is_some_and(|local| local.board().prototype_zone_fills),
        iterative_refill: true,
        progress: None,
        memo: memo.as_deref(),
    };
    drop(_scope);
    let _scope = op_trace::scope("run");
    run(board, &rules)
}

pub(crate) struct ZoneInfo<'a> {
    pub item: ItemId,
    pub zone: &'a Zone,
    pub bbox: Box2I,
    outline: OnceLock<ShapePolySet>,
}

impl ZoneInfo<'_> {
    pub fn outline(&self) -> &ShapePolySet {
        self.outline.get_or_init(|| {
            let mut poly = zone_outline_poly_set(self.zone);
            poly.cache_triangulation_with(false, false, Threads::Caller);
            poly
        })
    }
}

fn zone_infos(board: &Board) -> Vec<ZoneInfo<'_>> {
    let mut zones = Vec::new();
    for (index, zone) in board.zones.iter().enumerate() {
        zones.push(ZoneInfo { item: ItemId::Zone(index as u32), zone, bbox: zone_bbox(zone), outline: OnceLock::new() });
    }
    for (f, fp) in board.footprints.iter().enumerate() {
        for (z, zone) in fp.zones.iter().enumerate() {
            let item = ItemId::FpZone { footprint: f as u32, zone: z as u32 };
            zones.push(ZoneInfo { item, zone, bbox: zone_bbox(zone), outline: OnceLock::new() });
        }
    }
    zones
}

type FillKey = (usize, PcbLayerId);

#[derive(Default)]
struct FillState {
    worst_clearance: i32,
    biggest_clearance: i32,
    prototype_zone_fill: bool,
    board_outline_valid: bool,
    board_outline: ShapePolySet,
    fills: HashMap<FillKey, ShapePolySet>,
    pre_knockout_fill: HashMap<FillKey, ShapePolySet>,
    same_net_apron: HashMap<FillKey, ShapePolySet>,
    pre_hatch_solid_fill: HashMap<FillKey, ShapePolySet>,
    refill_results: HashMap<FillKey, (u128, ShapePolySet)>,
}

#[derive(Default)]
struct FillCaches {
    pre_knockout_fill: Option<ShapePolySet>,
    same_net_apron: Option<ShapePolySet>,
    pre_hatch_solid_fill: Option<ShapePolySet>,
}

struct LiveFills {
    index: HashMap<FillKey, usize>,
    slots: Vec<OnceLock<ShapePolySet>>,
}

fn live_fill<'f>(zones: &[ZoneInfo<'f>], state: &'f FillState, live: Option<&'f LiveFills>, zone: usize, layer: PcbLayerId) -> Option<Cow<'f, ShapePolySet>> {
    if let Some(live) = live {
        if let Some(&slot) = live.index.get(&(zone, layer)) {
            return Some(live.slots[slot].get().map_or_else(|| Cow::Owned(ShapePolySet::new()), Cow::Borrowed));
        }
    }
    if let Some(fill) = state.fills.get(&(zone, layer)) {
        return Some(Cow::Borrowed(fill));
    }
    let info = &zones[zone];
    info.zone.layers.contains(layer).then(|| Cow::Owned(info.zone.fill_poly_set(layer)))
}

struct Worker<'a> {
    expr: ExprBoard<'a>,
    engine: DrcEngine,
    bboxes: Mutex<HashMap<ItemId, Box2I>>,
    memo: Option<&'a Memo>,
}

impl<'a> Worker<'a> {
    fn new(board: &'a Board, rules: &'a FillRules<'a>, connectivity: &'a ConnectivityData, parts: &RuleParts) -> Worker<'a> {
        let mut expr = ExprBoard::with_courtyards(board, rules.design, rules.net_settings, connectivity, parts.courtyards.clone());
        expr.component_classes = parts.component_classes.clone();
        let engine = DrcEngine::new(&expr, rules.rules_path).0;
        Worker { expr, engine, bboxes: Mutex::default(), memo: rules.memo }
    }
}

const INNER_POOL_STACK: usize = 16 << 20;

pub(super) fn inner_pool() -> &'static rayon::ThreadPool {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().stack_size(INNER_POOL_STACK).build().expect("the zone fill thread pool starts"))
}

struct Filler<'a> {
    expr: &'a ExprBoard<'a>,
    engine: &'a DrcEngine,
    zones: &'a [ZoneInfo<'a>],
    max_error: i32,
    iterative_refill: bool,
    bboxes: &'a Mutex<HashMap<ItemId, Box2I>>,
    index: Option<&'a BoardIndex>,
    state: &'a FillState,
    live: Option<&'a LiveFills>,
    memo: Option<&'a Memo>,
}

impl<'a> Filler<'a> {
    fn new(worker: &'a Worker<'a>, zones: &'a [ZoneInfo<'a>], index: Option<&'a BoardIndex>, state: &'a FillState, live: Option<&'a LiveFills>, iterative_refill: bool) -> Filler<'a> {
        let max_error = worker.expr.design.max_error;
        Filler {
            expr: &worker.expr,
            engine: &worker.engine,
            zones,
            max_error,
            iterative_refill,
            bboxes: &worker.bboxes,
            index,
            state,
            live,
            memo: worker.memo,
        }
    }

    fn board(&self) -> &'a Board {
        self.expr.board
    }

    fn item_bbox(&self, item: ItemId) -> Box2I {
        if let Some(bbox) = self.index.and_then(|index| index.boxes.get(&item)) {
            return *bbox;
        }
        if let Some(bbox) = self.bboxes.lock().expect("no fill panics").get(&item) {
            return *bbox;
        }
        let bbox = self.expr.bounding_box(item);
        self.bboxes.lock().expect("no fill panics").insert(item, bbox);
        bbox
    }

    fn live_fill(&self, zone: usize, layer: PcbLayerId) -> Option<Cow<'a, ShapePolySet>> {
        live_fill(self.zones, self.state, self.live, zone, layer)
    }

    fn zone_knockout_may_interact(&self, zone: usize, knockout: usize) -> bool {
        zone_knockout_may_interact(self.zones, self.state, self.expr.design, zone, knockout)
    }

    fn fill_single_zone(&self, zone: usize, layer: PcbLayerId, caches: &mut FillCaches) -> Option<ShapePolySet> {
        let board_outline = self.state.board_outline_valid.then(|| self.state.board_outline.clone());
        let (max_extents, smoothed) = self.build_smoothed_poly(zone, layer, board_outline.as_ref(), true)?;
        let smoothed = smoothed.unwrap_or_default();
        if self.zones[zone].zone.is_on_copper_layer() {
            Some(self.fill_copper_zone(zone, layer, &smoothed, &max_extents, caches))
        } else {
            Some(self.fill_non_copper_zone(zone, layer, &smoothed))
        }
    }
}

fn zone_knockout_may_interact(zones: &[ZoneInfo], state: &FillState, design: &BoardDesignSettings, zone: usize, knockout: usize) -> bool {
    let (a, b) = (&zones[zone], &zones[knockout]);
    let mut reach = state.worst_clearance + EXTRA_CLEARANCE + design.max_error + a.zone.min_thickness;
    if design.zone_keep_external_fillets {
        for z in [a.zone, b.zone] {
            if z.corner_smoothing != CornerSmoothing::None {
                reach += z.corner_radius;
            }
        }
    }
    let mut bbox = a.bbox;
    bbox.inflate_by(reach);
    if !bbox.intersects(&b.bbox) {
        return false;
    }
    a.outline().collide_shape(ShapeRef::PolySet(b.outline()), reach, None, None)
}

fn fill_order(zones: &[ZoneInfo], to_fill: &[FillKey]) -> Vec<FillKey> {
    let mut order = to_fill.to_vec();
    order.sort_by(|a, b| {
        let (za, zb) = (zones[a.0].zone, zones[b.0].zone);
        if higher_priority(za, zb) {
            std::cmp::Ordering::Less
        } else if higher_priority(zb, za) {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });
    order
}

fn reads_fill_of(zones: &[ZoneInfo], state: &FillState, design: &BoardDesignSettings, waiter: FillKey, dependency: FillKey) -> bool {
    let (zone, layer) = waiter;
    let (other, other_layer) = dependency;
    if zone == other || layer != other_layer {
        return false;
    }
    let (z, k) = (zones[zone].zone, zones[other].zone);
    !k.is_rule_area && k.layers.contains(layer) && higher_priority(k, z) && k.net != z.net && zone_knockout_may_interact(zones, state, design, zone, other)
}

pub struct SmoothedPoly {
    pub polygon: ShapePolySet,
    pub apron: Option<ShapePolySet>,
}

fn single_worker<'a>(board: &'a Board, rules: &'a FillRules, connectivity: &'a ConnectivityData) -> Worker<'a> {
    let expr = expr_board(board, rules, connectivity);
    let engine = DrcEngine::new(&expr, rules.rules_path).0;
    Worker { expr, engine, bboxes: Mutex::default(), memo: rules.memo }
}

pub fn zone_smoothed_poly(board: &mut Board, rules: &FillRules, zone: usize, layer: PcbLayerId, board_outline: Option<&ShapePolySet>, with_apron: bool) -> Option<SmoothedPoly> {
    let connectivity = ConnectivityData::build(board);
    let worker = single_worker(board, rules, &connectivity);
    let (zones, state) = (zone_infos(board), FillState::default());
    let filler = Filler::new(&worker, &zones, None, &state, None, false);
    filler.build_smoothed_poly(zone, layer, board_outline, with_apron).map(|(polygon, apron)| SmoothedPoly { polygon, apron })
}

pub fn zone_smoothed_outline_polygon(board: &mut Board, rules: &FillRules, zone: usize, clearance: i32, error_loc: crate::geom::shape::ErrorLoc, board_outline: Option<&ShapePolySet>) -> ShapePolySet {
    let connectivity = ConnectivityData::build(board);
    let worker = single_worker(board, rules, &connectivity);
    let (zones, state) = (zone_infos(board), FillState::default());
    let filler = Filler::new(&worker, &zones, None, &state, None, false);
    let mut buffer = ShapePolySet::new();
    filler.transform_smoothed_outline_with_board_outline(zone, &mut buffer, clearance, error_loc, board_outline);
    buffer
}

pub fn zone_interacting_zones(board: &mut Board, rules: &FillRules, zone: usize, layer: PcbLayerId) -> (Vec<usize>, Vec<usize>) {
    let connectivity = ConnectivityData::build(board);
    let worker = single_worker(board, rules, &connectivity);
    let (zones, state) = (zone_infos(board), FillState::default());
    let filler = Filler::new(&worker, &zones, None, &state, None, false);
    filler.interacting_zones(zone, layer)
}

fn hash_of(poly: &ShapePolySet) -> u128 {
    let hash = poly.get_hash();
    (hash.value64[0] as u128) | ((hash.value64[1] as u128) << 64)
}

pub(crate) fn expr_board<'a>(board: &'a Board, rules: &'a FillRules, connectivity: &'a ConnectivityData) -> ExprBoard<'a> {
    let mut expr = ExprBoard::new(board, rules.design, rules.net_settings, connectivity);
    let classes = combined_component_classes(&expr, &ComponentClassSettings::load(rules.project));
    expr.set_component_classes(classes);
    expr
}

struct RuleParts {
    courtyards: Vec<Courtyard>,
    component_classes: Vec<Arc<ComponentClass>>,
}

struct BoardIndex {
    boxes: HashMap<ItemId, Box2I>,
    copper_drawings: Vec<Vec<u32>>,
}

impl BoardIndex {
    fn new(board: &Board, worker: &Worker) -> BoardIndex {
        let mut items: Vec<ItemId> = (0..board.tracks.len() as u32).map(ItemId::Track).collect();
        items.extend((0..board.drawings.len() as u32).map(ItemId::Drawing));
        for (f, fp) in board.footprints.iter().enumerate() {
            let footprint = f as u32;
            items.push(ItemId::Footprint(footprint));
            items.extend((0..fp.pads.len() as u32).map(|pad| ItemId::Pad { footprint, pad }));
            items.extend((0..fp.fields.len() as u32).map(|field| ItemId::Field { footprint, field }));
            items.extend((0..fp.drawings.len() as u32).map(|drawing| ItemId::FpDrawing { footprint, drawing }));
        }
        let boxes: Vec<Vec<(ItemId, Box2I)>> =
            items.par_chunks(64).map(|chunk| chunk.iter().map(|&item| (item, worker.expr.bounding_box(item))).collect()).collect();
        let knockout_layers: Vec<PcbLayerId> = Lset::all_cu().seq().into_iter().chain([EDGE_CUTS, MARGIN]).collect();
        let copper_drawings = board
            .footprints
            .par_iter()
            .enumerate()
            .map(|(f, fp)| {
                (0..fp.drawings.len() as u32)
                    .filter(|&drawing| {
                        let item = ItemId::FpDrawing { footprint: f as u32, drawing };
                        knockout_layers.iter().any(|&layer| item.is_on_layer(board, layer))
                    })
                    .collect()
            })
            .collect();
        BoardIndex { boxes: boxes.into_iter().flatten().collect(), copper_drawings }
    }
}

fn first_pass(board: &Board, rules: &FillRules, connectivity: &ConnectivityData, parts: &RuleParts, state: &mut FillState, to_fill: &[FillKey]) -> Option<Vec<(FillKey, FillCaches)>> {
    let mut stages = Stages::new();
    stages.next("dag_setup");
    let zones = zone_infos(board);
    let order = fill_order(&zones, to_fill);
    let index: HashMap<FillKey, usize> = order.iter().enumerate().map(|(i, &key)| (key, i)).collect();
    let state_view: &FillState = state;
    let successors: Vec<Vec<usize>> = {
        order
            .par_iter()
            .map(|&dependency| {
                let candidates = order.iter().enumerate().filter(|&(_, &waiter)| reads_fill_of(&zones, state_view, rules.design, waiter, dependency));
                candidates.map(|(waiter, _)| waiter).collect()
            })
            .collect()
    };
    let in_degree: Vec<AtomicUsize> = (0..order.len()).map(|_| AtomicUsize::new(0)).collect();
    for &waiter in successors.iter().flatten() {
        in_degree[waiter].fetch_add(1, AtomicOrdering::Relaxed);
    }
    let mut seeds: Vec<usize> = (0..order.len()).filter(|&i| in_degree[i].load(AtomicOrdering::Relaxed) == 0).collect();
    seeds.sort_by_key(|&i| std::cmp::Reverse(zones[order[i].0].bbox.area()));
    let live = LiveFills { index, slots: (0..order.len()).map(|_| OnceLock::new()).collect() };
    let caches: Vec<Mutex<FillCaches>> = (0..order.len()).map(|_| Mutex::default()).collect();
    stages.next("worker");
    let worker = Worker::new(board, rules, connectivity, parts);
    stages.next("board_index");
    let index = BoardIndex::new(board, &worker);
    stages.next("jobs");
    let pass_context = op_trace::context();
    let work = |i: usize| {
        if cancelled(rules) {
            return;
        }
        let (z, layer) = order[i];
        let _adopted = op_trace::adopt(&pass_context);
        let _scope = op_trace::scope(&format!("job z{z} {}", layer.name()));
        let filler = Filler::new(&worker, &zones, Some(&index), state_view, Some(&live), rules.iterative_refill);
        let mut item_caches = FillCaches::default();
        let filled = filler.fill_single_zone(z, layer, &mut item_caches);
        *caches[i].lock().expect("no fill panics") = item_caches;
        if let Some(fill) = filled {
            if board.zones.get(z).is_some_and(|zone| zone.is_on_copper_layer()) {
                let _scope = op_trace::scope("triangulate");
                cache_fill_triangulation(board, z, layer, &fill, rules.memo);
            }
            let _ = live.slots[i].set(fill);
            if let Some(progress) = rules.progress {
                progress.advance_progress();
            }
        }
    };
    dag::run_dag(&successors, &in_degree, &seeds, &work);
    if cancelled(rules) {
        return None;
    }
    let mut results = Vec::new();
    for ((key, slot), item_caches) in order.iter().zip(live.slots).zip(caches) {
        state.fills.insert(*key, slot.into_inner().unwrap_or_default());
        results.push((*key, item_caches.into_inner().expect("no fill panics")));
    }
    Some(results)
}

pub fn fill(board: &mut Board, rules: &FillRules, zones: &[u32]) -> FillReport {
    fill_with_connectivity(board, rules, zones, None)
}

fn fill_with_connectivity(board: &mut Board, rules: &FillRules, zones: &[u32], connectivity: Option<ConnectivityData>) -> FillReport {
    let report = fill_traced(board, rules, zones, connectivity);
    op_trace::report("zone fill");
    if op_trace::enabled() {
        match rules.memo {
            Some(memo) => {
                let ((hits, misses), (entries, bytes)) = (memo.stats(), memo.size());
                eprintln!("TRACE fill memo: on, {hits} hits, {misses} misses, {entries} entries, {bytes} bytes");
            }
            None => eprintln!("TRACE fill memo: off"),
        }
    }
    report
}

fn fill_traced(board: &mut Board, rules: &FillRules, zones: &[u32], connectivity: Option<ConnectivityData>) -> FillReport {
    let mut stages = Stages::new();
    stages.next("connectivity_build");
    let mut connectivity = connectivity.unwrap_or_else(|| ConnectivityData::build(board));
    let board_cu = Lset::all_cu_mask(board.copper_layer_count);
    stages.next("conditional_flashing");
    set_conditional_flashing(board, board_cu, rules.design.max_error);
    stages.next("setup");

    let mut to_fill: Vec<FillKey> = Vec::new();
    let mut islands_map: BTreeMap<u32, BTreeMap<PcbLayerId, IsolatedIslands>> = BTreeMap::new();
    let mut state = FillState { prototype_zone_fill: rules.prototype_zone_fill, ..FillState::default() };
    for &z in zones {
        let zone = &mut board.zones[z as usize];
        if zone.is_rule_area || zone.total_vertices() <= 2 {
            continue;
        }
        for layer in zone.layers.seq() {
            to_fill.push((z as usize, layer));
            islands_map.entry(z).or_default().insert(layer, IsolatedIslands::default());
        }
        zone.un_fill();
    }

    if let Some(progress) = rules.progress {
        progress.report("Building zone fills...");
        progress.set_max_progress(zones.len() as i32);
        progress.keep_refreshing();
    }

    stages.next("rule_parts");
    let parts = {
        let expr = expr_board(board, rules, &connectivity);
        let engine = DrcEngine::new(&expr, rules.rules_path).0;
        state.worst_clearance = max_clearance_value(&engine, &expr);
        state.biggest_clearance = biggest_clearance_value(&engine, &expr);
        let (valid, outline) = board_polygon_outlines(board, true);
        state.board_outline_valid = valid;
        state.board_outline = outline;
        RuleParts { courtyards: expr.courtyards, component_classes: expr.component_classes }
    };
    stages.next("first_pass");
    let Some(first) = first_pass(board, rules, &connectivity, &parts, &mut state, &to_fill) else {
        return FillReport { refill_converged: true };
    };
    for (key, caches) in first {
        if let Some(fill) = caches.pre_knockout_fill {
            state.pre_knockout_fill.insert(key, fill);
        }
        if let Some(apron) = caches.same_net_apron {
            state.same_net_apron.insert(key, apron);
        }
        if let Some(solid) = caches.pre_hatch_solid_fill {
            state.pre_hatch_solid_fill.insert(key, solid);
        }
    }
    stages.next("publish");
    publish_fills(board, &state, &to_fill);
    if cancelled(rules) {
        return FillReport { refill_converged: true };
    }
    if let Some(progress) = rules.progress {
        progress.advance_phase("Removing isolated copper islands...");
        progress.keep_refreshing();
    }

    stages.next("island_refresh");
    refresh_zones_in_connectivity(&mut connectivity, board, islands_map.keys().copied());
    stages.next("island_map");
    connectivity.fill_isolated_islands_map(board, &mut islands_map);
    stages.next("remove_islands");
    if cancelled(rules) {
        return FillReport { refill_converged: true };
    }
    for &z in zones {
        let zone = &mut board.zones[z as usize];
        if !zone.is_rule_area {
            zone.is_filled = true;
        }
    }

    let mut removed_island_layers: BTreeSet<(u32, PcbLayerId)> = BTreeSet::new();
    let mut initially_fully_isolated: BTreeSet<(u32, PcbLayerId)> = BTreeSet::new();
    for (&z, zone_islands) in &islands_map {
        let mut all_layers_fully_isolated = true;
        for (&layer, layer_islands) in zone_islands {
            if layer_islands.isolated_outlines.len() == state.fills[&(z as usize, layer)].outline_count() as usize {
                initially_fully_isolated.insert((z, layer));
            } else {
                all_layers_fully_isolated = false;
            }
        }
        if all_layers_fully_isolated {
            continue;
        }
        for (&layer, layer_islands) in zone_islands {
            if layer_islands.isolated_outlines.is_empty() {
                continue;
            }
            let poly = state.fills.get_mut(&(z as usize, layer)).expect("every fill item has a fill");
            if remove_islands(&mut board.zones[z as usize], layer, poly, &layer_islands.isolated_outlines) {
                removed_island_layers.insert((z, layer));
            }
            if cancelled(rules) {
                return FillReport { refill_converged: true };
            }
        }
    }

    stages.next("refill");
    let mut refill = Refill { board, rules, parts: &parts, connectivity: &mut connectivity, zones, state: &mut state };
    let refill_converged = refill.run(&removed_island_layers, &initially_fully_isolated);
    if cancelled(rules) {
        return FillReport { refill_converged };
    }
    if let Some(progress) = rules.progress {
        progress.advance_phase(&progress.message());
        progress.keep_refreshing();
    }

    stages.next("outside_board");
    remove_islands_outside_board(board, zones, &mut state);
    stages.next("publish_final");
    publish_fills(board, &state, &to_fill);
    stages.next("reevaluate_flashing");
    reevaluate_flashing(board, board_cu, rules.memo);
    FillReport { refill_converged }
}

fn cancelled(rules: &FillRules) -> bool {
    rules.progress.is_some_and(|progress| progress.is_cancelled())
}

fn published_outlines(fill: &ShapePolySet) -> Vec<LineChain> {
    (0..fill.outline_count())
        .map(|i| {
            let points = fill.coutline(i).cpoints().to_vec();
            LineChain { shapes: vec![(SHAPE_IS_PT, SHAPE_IS_PT); points.len()], points, arcs: Vec::new(), closed: true }
        })
        .collect()
}

fn cache_fill_triangulation(board: &Board, zone: usize, layer: PcbLayerId, fill: &ShapePolySet, memo: Option<&Memo>) {
    super::connectivity::algo::cache_zone_fill_triangulation(board, zone, layer, published_outlines(fill), memo);
}

fn publish_fills(board: &mut Board, state: &FillState, items: &[FillKey]) {
    for &(z, layer) in items {
        let fill = &state.fills[&(z, layer)];
        board.zones[z].fills.entry(layer).or_default().outlines = published_outlines(fill);
    }
}

fn refresh_zones_in_connectivity(connectivity: &mut ConnectivityData, board: &Board, zones: impl Iterator<Item = u32>) {
    let zones: Vec<u32> = zones.collect();
    for &z in &zones {
        connectivity.remove(board, ItemRef::Zone(z));
    }
    connectivity.add_zones(board, &zones);
}

fn remove_islands(zone: &mut Zone, layer: PcbLayerId, poly: &mut ShapePolySet, isolated: &[i32]) -> bool {
    let mut islands = isolated.to_vec();
    stl_sort::sort_by(&mut islands, |a, b| a > b);
    let mut removed = false;
    for idx in islands {
        let delete = match zone.island_removal_mode {
            IslandRemovalMode::Always => true,
            IslandRemovalMode::Area => poly.coutline(idx).area(true) < zone.min_island_area as f64,
            IslandRemovalMode::Never => false,
        };
        if delete {
            poly.delete_polygon_and_triangulation_data(idx, false);
            removed = true;
        } else {
            zone.fills.entry(layer).or_default().islands.insert(idx as usize);
        }
    }
    poly.update_triangulation_data_hash();
    removed
}

fn set_conditional_flashing(board: &mut Board, board_cu: Lset, max_error: i32) {
    let zones: Vec<(usize, ShapePolySet, Box2I)> =
        board.zones.iter().enumerate().map(|(i, zone)| (i, zone_outline_poly_set(zone), zone_bbox(zone))).collect();
    let in_pour_keepout = |board: &Board, bbox: &Box2I, layer: PcbLayerId, point: crate::geom::V2| {
        zones.iter().any(|(i, outline, zone_bbox)| {
            let zone = &board.zones[*i];
            zone.is_rule_area
                && zone.has_keepout_parameters_set()
                && zone.do_not_allow_zone_fills
                && zone.layers.contains(layer)
                && zone.total_vertices() > 2
                && zone_bbox.intersects(bbox)
                && outline.contains(point, -1, 0, false)
        })
    };
    let highest_priority_zone = |board: &Board, bbox: &Box2I, layer: PcbLayerId, net: i32, test: &dyn Fn(&ShapePolySet) -> bool| {
        let mut highest = 0u32;
        let mut found: Option<usize> = None;
        for (i, outline, zone_bbox) in &zones {
            let zone = &board.zones[*i];
            if zone.is_rule_area || zone.priority < highest || !zone.layers.contains(layer) || zone.total_vertices() <= 2 {
                continue;
            }
            if !zone_bbox.intersects(bbox) || !test(outline) {
                continue;
            }
            if zone.priority > highest || zone.net == net {
                highest = zone.priority;
                found = Some(*i);
            }
        }
        found
    };

    let shared: &Board = &*board;
    let via_overrides: Vec<(usize, Vec<(PcbLayerId, ZoneLayerOverride)>)> = shared
        .tracks
        .par_iter()
        .enumerate()
        .filter_map(|(t, track)| {
            let BoardTrack::Via(via) = track else { return None };
            if !via.padstack.remove_unconnected() {
                return Some((t, Vec::new()));
            }
            let bbox = via.bounding_box();
            let center = via.pos;
            let hole_radius = via.drill_value(&shared.legacy, shared.net_name(via.net)) / 2 + 1;
            let test = |outline: &ShapePolySet| outline.contains(center, -1, hole_radius, false);
            let mut overrides = Vec::new();
            for layer in via.board_layer_set(shared).and(board_cu).seq() {
                if !via.conditionally_flashed(layer) {
                    continue;
                }
                let value = if in_pour_keepout(shared, &bbox, layer, center) {
                    ZoneLayerOverride::ForceNoZoneConnection
                } else {
                    let drill = &via.padstack.drill;
                    let start_end_only = via.padstack.unconnected_layer_mode == super::padstack::UnconnectedLayerMode::StartEndOnly;
                    match highest_priority_zone(shared, &bbox, layer, via.net, &test) {
                        Some(z) if shared.zones[z].net == via.net && (!start_end_only || layer == drill.start || layer == drill.end) => {
                            ZoneLayerOverride::ForceFlashed
                        }
                        _ => ZoneLayerOverride::ForceNoZoneConnection,
                    }
                };
                overrides.push((layer, value));
            }
            Some((t, overrides))
        })
        .collect();

    let pad_overrides: Vec<(usize, usize, Vec<(PcbLayerId, ZoneLayerOverride)>)> = shared
        .footprints
        .par_iter()
        .enumerate()
        .flat_map_iter(|(f, fp)| {
            let (in_pour_keepout, highest_priority_zone) = (&in_pour_keepout, &highest_priority_zone);
            fp.pads.iter().enumerate().map(move |(p, pad)| {
                if !pad.padstack.remove_unconnected() {
                    return (f, p, Vec::new());
                }
                let bbox = pad.build_effective_shapes(max_error).bbox;
                let center = pad.pos;
                let test = |outline: &ShapePolySet| outline.contains(center, -1, 0, false);
                let mut overrides = Vec::new();
                for layer in pad.padstack.layer_set.and(board_cu).seq() {
                    if !pad.conditionally_flashed(layer) {
                        continue;
                    }
                    let value = if in_pour_keepout(shared, &bbox, layer, center) {
                        ZoneLayerOverride::ForceNoZoneConnection
                    } else {
                        match highest_priority_zone(shared, &bbox, layer, pad.net, &test) {
                            Some(z) if shared.zones[z].net == pad.net => ZoneLayerOverride::ForceFlashed,
                            _ => ZoneLayerOverride::ForceNoZoneConnection,
                        }
                    };
                    overrides.push((layer, value));
                }
                (f, p, overrides)
            })
        })
        .collect();

    for (t, overrides) in via_overrides {
        let BoardTrack::Via(via) = &mut board.tracks[t] else { unreachable!() };
        via.zone_layer_overrides.clear();
        via.zone_layer_overrides.extend(overrides);
    }
    for (f, p, overrides) in pad_overrides {
        let pad = &mut board.footprints[f].pads[p];
        pad.zone_layer_overrides.clear();
        pad.zone_layer_overrides.extend(overrides);
    }
}

fn reevaluate_flashing(board: &mut Board, board_cu: Lset, memo: Option<&Memo>) {
    let copper_count = board.copper_layer_count;
    let mut via_queries: Vec<(usize, PcbLayerId, i32, crate::geom::V2, i32)> = Vec::new();
    for (t, track) in board.tracks.iter().enumerate() {
        let BoardTrack::Via(via) = track else { continue };
        let hole_radius = via.drill_value(&board.legacy, board.net_name(via.net)) / 2;
        for layer in via.layer_set(copper_count, board.design.tent_vias_front, board.design.tent_vias_back).and(board_cu).seq() {
            if via.zone_layer_override(layer) != ZoneLayerOverride::ForceFlashed {
                continue;
            }
            via_queries.push((t, layer, via.net, via.pos, hole_radius.max(via.width(layer) / 2)));
        }
    }
    let mut pad_queries: Vec<(usize, usize, PcbLayerId, i32, crate::geom::V2, i32)> = Vec::new();
    for (f, fp) in board.footprints.iter().enumerate() {
        for (p, pad) in fp.pads.iter().enumerate() {
            let drill = pad.padstack.drill.size;
            let hole_radius = if drill.x > 0 && drill.y > 0 { drill.x.min(drill.y) / 2 } else { 0 };
            for layer in pad.padstack.layer_set.and(board_cu).seq() {
                if pad.zone_layer_override(layer) != ZoneLayerOverride::ForceFlashed {
                    continue;
                }
                let size = pad.padstack.copper_layer(layer).shape.size;
                pad_queries.push((f, p, layer, pad.net, pad.pos, hole_radius.max(size.x.min(size.y) / 2)));
            }
        }
    }
    let wanted: HashSet<(i32, PcbLayerId)> = via_queries.iter().map(|q| (q.2, q.1)).chain(pad_queries.iter().map(|q| (q.3, q.2))).collect();
    let jobs: Vec<(&Zone, PcbLayerId)> = board
        .zones
        .iter()
        .filter(|zone| !zone.is_rule_area)
        .flat_map(|zone| zone.layers.seq().into_iter().map(move |layer| (zone, layer)))
        .filter(|(zone, layer)| wanted.contains(&(zone.net, *layer)))
        .collect();
    let indexes: Vec<Option<Arc<PolyContainmentIndex>>> = jobs
        .par_iter()
        .map(|&(zone, layer)| {
            let outlines = zone.fills.get(&layer).map_or(&[][..], |fill| &fill.outlines[..]);
            let vertices: usize = outlines.iter().map(|outline| outline.points.len()).sum();
            let key = memo.filter(|memo| memo.worth_keeping(vertices as i32)).map(|memo| {
                let mut hasher = memo.hasher(8);
                hasher.word(outlines.len() as u64);
                for outline in outlines {
                    hasher.word(outline.points.len() as u64).flag(outline.closed);
                    for point in &outline.points {
                        hasher.word((point.x as u32 as u64) | ((point.y as u32 as u64) << 32));
                    }
                }
                hasher.finish()
            });
            if let Some(index) = key.and_then(|key| memo?.get::<PolyContainmentIndex>(key)) {
                return Some(index);
            }
            let started = std::time::Instant::now();
            let fill = zone.fill_poly_set(layer);
            (!fill.is_empty()).then(|| {
                let mut index = PolyContainmentIndex::default();
                index.build(&fill);
                let index = Arc::new(index);
                if let (Some(key), Some(memo)) = (key, memo) {
                    let bytes = index.heap_bytes();
                    memo.put_arc(key, index.clone(), bytes, started.elapsed());
                }
                index
            })
        })
        .collect();
    let mut filled: HashMap<(i32, PcbLayerId), Vec<(Box2I, Arc<PolyContainmentIndex>)>> = HashMap::new();
    for ((zone, layer), index) in jobs.into_iter().zip(indexes) {
        if let Some(index) = index {
            filled.entry((zone.net, layer)).or_default().push((zone_bbox(zone), index));
        }
    }
    let reaches = |net: i32, layer: PcbLayerId, center: crate::geom::V2, radius: i32| {
        filled
            .get(&(net, layer))
            .is_some_and(|zones| zones.iter().any(|(bbox, index)| bbox.inflated_by(radius).contains(center) && index.contains(center, radius)))
    };
    let changes: Vec<(usize, PcbLayerId)> = via_queries.iter().filter(|&&(_, layer, net, center, reach)| !reaches(net, layer, center, reach)).map(|&(t, layer, ..)| (t, layer)).collect();
    let pad_changes: Vec<(usize, usize, PcbLayerId)> = pad_queries.iter().filter(|&&(_, _, layer, net, center, reach)| !reaches(net, layer, center, reach)).map(|&(f, p, layer, ..)| (f, p, layer)).collect();
    for (t, layer) in changes {
        let BoardTrack::Via(via) = &mut board.tracks[t] else { unreachable!() };
        via.zone_layer_overrides.insert(layer, ZoneLayerOverride::ForceNoZoneConnection);
    }
    for (f, p, layer) in pad_changes {
        board.footprints[f].pads[p].zone_layer_overrides.insert(layer, ZoneLayerOverride::ForceNoZoneConnection);
    }
}

fn outline_edge_boxes(outline: &ShapePolySet) -> Vec<[i64; 4]> {
    let mut boxes = Vec::new();
    for chains in outline.cpolygons() {
        for chain in chains.iter() {
            let points = chain.cpoints();
            for (i, a) in points.iter().enumerate() {
                let b = points[(i + 1) % points.len()];
                boxes.push([a.x.min(b.x) as i64, a.y.min(b.y) as i64, a.x.max(b.x) as i64, a.y.max(b.y) as i64]);
            }
        }
    }
    boxes
}

fn edge_boxes_touch(edge_boxes: &[[i64; 4]], island: &ShapeLineChain) -> bool {
    let b = island.bbox(0);
    let (x0, y0, x1, y1) = (b.left() as i64 - 1, b.top() as i64 - 1, b.right() as i64 + 1, b.bottom() as i64 + 1);
    edge_boxes.iter().any(|e| e[0] <= x1 && e[2] >= x0 && e[1] <= y1 && e[3] >= y0)
}

fn remove_islands_outside_board(board: &Board, zones: &[u32], state: &mut FillState) {
    let board_cu = Lset::all_cu_mask(board.copper_layer_count);
    let mut keys: Vec<(FillKey, f64)> = Vec::new();
    for &z in zones {
        let zone = &board.zones[z as usize];
        let min_area = zone.min_thickness as f64 * zone.min_thickness as f64 * 3.0;
        for layer in zone.layers.and(board_cu).seq() {
            if state.fills.contains_key(&(z as usize, layer)) {
                keys.push(((z as usize, layer), min_area));
            }
        }
    }
    let outline = &state.board_outline;
    let edge_boxes = outline_edge_boxes(outline);
    let fills = &state.fills;
    let tests: Vec<(usize, i32)> = keys.iter().enumerate().flat_map(|(k, (key, _))| (0..fills[key].outline_count()).rev().map(move |jj| (k, jj))).collect();
    let outside: Vec<bool> = tests
        .par_iter()
        .map(|&(k, jj)| {
            let (key, min_area) = &keys[k];
            let test_poly = fills[key].coutline(jj);
            let island_area = test_poly.area(true);
            if island_area < *min_area {
                return false;
            }
            if !edge_boxes_touch(&edge_boxes, test_poly) {
                let inside = outline.contains(test_poly.cpoint(0), -1, 1, false);
                return !inside && 0.0 < island_area / 2.0;
            }
            let mut island = ShapePolySet::new();
            island.add_outline(test_poly);
            let mut intersection = ShapePolySet::new();
            intersection.boolean_intersection_from(outline, &island);
            intersection.area() < island_area / 2.0
        })
        .collect();
    for (&(k, jj), delete) in tests.iter().zip(outside) {
        if delete {
            state.fills.get_mut(&keys[k].0).expect("a listed fill exists").delete_polygon(jj);
        }
    }
}

struct Refilled {
    fill: ShapePolySet,
    cache: Option<(u128, ShapePolySet)>,
}

struct Refill<'r> {
    board: &'r mut Board,
    rules: &'r FillRules<'r>,
    parts: &'r RuleParts,
    connectivity: &'r mut ConnectivityData,
    zones: &'r [u32],
    state: &'r mut FillState,
}

impl Refill<'_> {
    fn run(&mut self, removed_island_layers: &BTreeSet<(u32, PcbLayerId)>, initially_fully_isolated: &BTreeSet<(u32, PcbLayerId)>) -> bool {
        if !self.rules.iterative_refill {
            return true;
        }
        let seeds = self.same_net_overlap_seeds();
        if removed_island_layers.is_empty() && seeds.is_empty() {
            return true;
        }
        let mut changed: BTreeSet<(u32, PcbLayerId)> = removed_island_layers.clone();
        changed.extend(seeds);
        let mut progress_reported = false;
        for iteration in 0..MAX_REFILL_ITERATIONS {
            let to_refill = self.candidates(&changed);
            if to_refill.is_empty() {
                break;
            }
            if let Some(progress) = self.rules.progress {
                if !progress_reported {
                    progress.advance_phase("Refilling overlapping zones...");
                    progress.keep_refreshing();
                    progress_reported = true;
                }
                if progress.is_cancelled() {
                    return true;
                }
            }
            let _scope = op_trace::scope(&format!("refill_wave{iteration}"));
            let before: Vec<u128> = to_refill.iter().map(|&(z, layer)| hash_of(&self.state.fills[&(z as usize, layer)])).collect();
            self.refill_wave(&to_refill);
            if cancelled(self.rules) {
                return true;
            }
            self.remove_refill_islands(&to_refill, initially_fully_isolated);
            if cancelled(self.rules) {
                return true;
            }
            changed = to_refill
                .iter()
                .zip(before)
                .filter(|&(&(z, layer), old)| hash_of(&self.state.fills[&(z as usize, layer)]) != old)
                .map(|(&key, _)| key)
                .collect();
            if changed.is_empty() {
                break;
            }
            if iteration + 1 >= MAX_REFILL_ITERATIONS {
                return false;
            }
        }
        true
    }

    fn same_net_overlap_seeds(&self) -> BTreeSet<(u32, PcbLayerId)> {
        let board = &*self.board;
        let board_cu = Lset::all_cu_mask(board.copper_layer_count);
        let infos = zone_infos(board);
        let mut by_net: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
        for (i, info) in infos.iter().enumerate() {
            if !info.zone.is_rule_area && info.zone.teardrop_type == super::zone::TeardropType::None {
                by_net.entry(info.zone.net).or_default().push(i);
            }
        }
        let mut seeds = BTreeSet::new();
        for &z in self.zones {
            let lower = &infos[z as usize];
            if lower.zone.is_rule_area || lower.zone.teardrop_type != super::zone::TeardropType::None {
                continue;
            }
            let Some(candidates) = by_net.get(&lower.zone.net) else { continue };
            let lower_layers = lower.zone.layers.and(board_cu);
            for &h in candidates {
                let higher = &infos[h];
                if h == z as usize || higher.zone.priority <= lower.zone.priority || !lower.bbox.intersects(&higher.bbox) {
                    continue;
                }
                for layer in lower_layers.and(higher.zone.layers).seq() {
                    seeds.insert((z, layer));
                }
            }
        }
        seeds
    }

    fn candidates(&mut self, changed: &BTreeSet<(u32, PcbLayerId)>) -> Vec<(u32, PcbLayerId)> {
        let zones = zone_infos(self.board);
        let mut list = Vec::new();
        let mut seen = BTreeSet::new();
        for &(changed_zone, changed_layer) in changed {
            let changed_info = &zones[changed_zone as usize];
            let mut bbox = changed_info.bbox;
            bbox.inflate_by(self.state.worst_clearance);
            for &z in self.zones {
                let info = &zones[z as usize];
                if info.zone.is_rule_area || !info.zone.layers.contains(changed_layer) {
                    continue;
                }
                let same_net = changed_info.zone.net == info.zone.net;
                if z != changed_zone && !higher_priority(changed_info.zone, info.zone) && !same_net {
                    continue;
                }
                if z != changed_zone && !same_net {
                    if !zone_knockout_may_interact(&zones, self.state, self.rules.design, z as usize, changed_zone as usize) {
                        continue;
                    }
                } else if !info.bbox.intersects(&bbox) {
                    continue;
                }
                if seen.insert((z, changed_layer)) {
                    list.push((z, changed_layer));
                }
            }
        }
        list
    }

    fn refill_wave(&mut self, items: &[(u32, PcbLayerId)]) {
        let board_cu = Lset::all_cu_mask(self.board.copper_layer_count);
        let mut snapshot_layers = Lset::EMPTY;
        for &(_, layer) in items {
            snapshot_layers.set(layer);
        }
        let connectivity: &ConnectivityData = self.connectivity;
        let board: &Board = self.board;
        let state: &FillState = self.state;
        let zones = zone_infos(board);
        let mut snapshot: HashMap<FillKey, ShapePolySet> = HashMap::new();
        for (i, info) in zones.iter().enumerate() {
            if info.zone.is_rule_area {
                continue;
            }
            for layer in info.zone.layers.and(board_cu).and(snapshot_layers).seq() {
                if let Some(fill) = live_fill(&zones, state, None, i, layer) {
                    if fill.outline_count() > 0 {
                        snapshot.insert((i, layer), fill.clone_drop_triangulation());
                    }
                }
            }
        }
        let iterative = self.rules.iterative_refill;
        let worker = Worker::new(board, self.rules, connectivity, self.parts);
        let context = op_trace::context();
        let refilled: Vec<Option<Refilled>> = items
            .par_iter()
            .map(|&(z, layer)| {
                let _adopted = op_trace::adopt(&context);
                let _scope = op_trace::scope(&format!("refill z{z} {}", layer.name()));
                let filler = Filler::new(&worker, &zones, None, state, None, iterative);
                let refilled = filler.refill_zone_from_cache(z as usize, layer, &snapshot);
                if let Some(refilled) = &refilled {
                    cache_fill_triangulation(board, z as usize, layer, &refilled.fill, self.rules.memo);
                }
                refilled
            })
            .collect();
        drop(worker);
        drop(zones);
        for (&(z, layer), refilled) in items.iter().zip(refilled) {
            let Some(refilled) = refilled else { continue };
            if let Some(cached) = refilled.cache {
                self.state.refill_results.insert((z as usize, layer), cached);
            }
            self.state.fills.insert((z as usize, layer), refilled.fill);
        }
        let keys: Vec<FillKey> = items.iter().map(|&(z, layer)| (z as usize, layer)).collect();
        publish_fills(self.board, self.state, &keys);
    }

    fn remove_refill_islands(&mut self, items: &[(u32, PcbLayerId)], initially_fully_isolated: &BTreeSet<(u32, PcbLayerId)>) {
        let mut map: BTreeMap<u32, BTreeMap<PcbLayerId, IsolatedIslands>> = BTreeMap::new();
        for &(z, layer) in items {
            map.entry(z).or_default().insert(layer, IsolatedIslands::default());
        }
        refresh_zones_in_connectivity(self.connectivity, self.board, map.keys().copied());
        self.connectivity.fill_isolated_islands_map(self.board, &mut map);
        for (&z, zone_islands) in &map {
            for (&layer, layer_islands) in zone_islands {
                if layer_islands.isolated_outlines.is_empty() {
                    continue;
                }
                let poly = self.state.fills.get_mut(&(z as usize, layer)).expect("every refill item has a fill");
                if initially_fully_isolated.contains(&(z, layer)) && layer_islands.isolated_outlines.len() == poly.outline_count() as usize {
                    continue;
                }
                remove_islands(&mut self.board.zones[z as usize], layer, poly, &layer_islands.isolated_outlines);
            }
        }
        let keys: Vec<FillKey> = items.iter().map(|&(z, layer)| (z as usize, layer)).collect();
        publish_fills(self.board, self.state, &keys);
    }
}
