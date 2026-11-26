// Port of KiCad 10.0.8 pcbnew/zone_filler.cpp (ZONE_FILLER::Fill and its helpers), with FillAllZones of
// pcbnew/tools/zone_filler_tool.cpp.

mod connect;
mod copper;
mod hatch;
pub(crate) mod items;
mod spokes;
#[cfg(test)]
mod tests;
mod zone_geom;

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use crate::geom::box2::Box2I;
use crate::geom::poly_containment_index::PolyContainmentIndex;
use crate::geom::shape::ShapeRef;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::stl_sort;
use crate::progress_reporter::ProgressReporter;
use crate::project::local_settings::LocalSettings;
use crate::project::project_file::ProjectFile;

use super::board::Board;
use super::board_connected_item::ItemRef;
use super::board_outline::board_polygon_outlines;
use super::component_class::{combined_component_classes, ComponentClassSettings};
use super::connectivity::algo::IsolatedIslands;
use super::connectivity::ConnectivityData;
use super::design_settings::BoardDesignSettings;
use super::drc::cache::{biggest_clearance_value, max_clearance_value};
use super::drc::engine::DrcEngine;
use super::drc::geometry::{zone_bbox, zone_outline_poly_set};
use super::expr::item::ItemId;
use super::expr::ExprBoard;
use super::layer::{Lset, PcbLayerId};
use super::net_settings::NetSettings;
use super::pad::ZoneLayerOverride;
use super::polyline::{LineChain, SHAPE_IS_PT};
use super::teardrop::update_teardrops;
use super::track::BoardTrack;
use super::zone::{CornerSmoothing, IslandRemovalMode, Zone};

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
}

pub const REFILL_PHASES: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FillReport {
    pub refill_converged: bool,
}

pub fn fill_all_zones(board: &mut Board, rules: &FillRules) -> FillReport {
    update_teardrops(board, rules);
    fill_every_zone(board, rules)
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

pub fn fill_board_zones_with_progress(board: &mut Board, path: &Path, progress: &ProgressReporter) -> FillReport {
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
    let read = |extension: &str| std::fs::read_to_string(path.with_extension(extension)).ok();
    let local = read("kicad_prl").and_then(|text| LocalSettings::parse(&text).ok());
    let design = BoardDesignSettings::load(project.as_ref(), board);
    let net_settings = NetSettings::load(project.as_ref(), &board.legacy);
    let rules_path = path.with_extension("kicad_dru");
    let rules = FillRules {
        design: &design,
        net_settings: &net_settings,
        project: project.as_ref(),
        rules_path: rules_path.exists().then_some(rules_path.as_path()),
        prototype_zone_fill: local.is_some_and(|local| local.board().prototype_zone_fills),
        iterative_refill: true,
        progress: None,
    };
    run(board, &rules)
}

pub(crate) struct ZoneInfo<'a> {
    pub item: ItemId,
    pub zone: &'a Zone,
    pub bbox: Box2I,
    outline: OnceCell<ShapePolySet>,
}

impl ZoneInfo<'_> {
    pub fn outline(&self) -> &ShapePolySet {
        self.outline.get_or_init(|| {
            let mut poly = zone_outline_poly_set(self.zone);
            poly.cache_triangulation(false, false);
            poly
        })
    }
}

fn zone_infos(board: &Board) -> Vec<ZoneInfo<'_>> {
    let mut zones = Vec::new();
    for (index, zone) in board.zones.iter().enumerate() {
        zones.push(ZoneInfo { item: ItemId::Zone(index as u32), zone, bbox: zone_bbox(zone), outline: OnceCell::new() });
    }
    for (f, fp) in board.footprints.iter().enumerate() {
        for (z, zone) in fp.zones.iter().enumerate() {
            let item = ItemId::FpZone { footprint: f as u32, zone: z as u32 };
            zones.push(ZoneInfo { item, zone, bbox: zone_bbox(zone), outline: OnceCell::new() });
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

struct Filler<'a, 's> {
    expr: &'a ExprBoard<'a>,
    engine: &'a DrcEngine,
    zones: Vec<ZoneInfo<'a>>,
    max_error: i32,
    zone_knockout_slack: i32,
    iterative_refill: bool,
    bboxes: RefCell<HashMap<ItemId, Box2I>>,
    state: &'s mut FillState,
}

impl<'a, 's> Filler<'a, 's> {
    fn new(expr: &'a ExprBoard<'a>, engine: &'a DrcEngine, state: &'s mut FillState, iterative_refill: bool) -> Filler<'a, 's> {
        let max_error = expr.design.max_error;
        let zones = zone_infos(expr.board);
        Filler { expr, engine, zones, max_error, zone_knockout_slack: EXTRA_CLEARANCE + max_error, iterative_refill, bboxes: RefCell::default(), state }
    }

    fn board(&self) -> &'a Board {
        self.expr.board
    }

    fn item_bbox(&self, item: ItemId) -> Box2I {
        if let Some(bbox) = self.bboxes.borrow().get(&item) {
            return *bbox;
        }
        let bbox = self.expr.bounding_box(item);
        self.bboxes.borrow_mut().insert(item, bbox);
        bbox
    }

    fn live_fill(&self, zone: usize, layer: PcbLayerId) -> Option<ShapePolySet> {
        if let Some(fill) = self.state.fills.get(&(zone, layer)) {
            return Some(fill.clone());
        }
        let info = &self.zones[zone];
        info.zone.layers.contains(layer).then(|| info.zone.fill_poly_set(layer))
    }

    fn zone_knockout_may_interact(&self, zone: usize, knockout: usize) -> bool {
        let (a, b) = (&self.zones[zone], &self.zones[knockout]);
        let mut reach = self.state.worst_clearance + self.zone_knockout_slack + a.zone.min_thickness;
        if self.expr.design.zone_keep_external_fillets {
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

    fn fill_single_zone(&mut self, zone: usize, layer: PcbLayerId) -> Option<ShapePolySet> {
        let board_outline = self.state.board_outline_valid.then(|| self.state.board_outline.clone());
        let (max_extents, smoothed) = self.build_smoothed_poly(zone, layer, board_outline.as_ref(), true)?;
        let smoothed = smoothed.unwrap_or_default();
        if self.zones[zone].zone.is_on_copper_layer() {
            Some(self.fill_copper_zone(zone, layer, &smoothed, &max_extents))
        } else {
            Some(self.fill_non_copper_zone(zone, layer, &smoothed))
        }
    }

    fn fill_order(&self, to_fill: &[FillKey]) -> Vec<FillKey> {
        let mut order = to_fill.to_vec();
        order.sort_by(|a, b| {
            let (za, zb) = (self.zones[a.0].zone, self.zones[b.0].zone);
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
}

pub struct SmoothedPoly {
    pub polygon: ShapePolySet,
    pub apron: Option<ShapePolySet>,
}

pub fn zone_smoothed_poly(board: &mut Board, rules: &FillRules, zone: usize, layer: PcbLayerId, board_outline: Option<&ShapePolySet>, with_apron: bool) -> Option<SmoothedPoly> {
    let connectivity = ConnectivityData::build(board);
    let expr = expr_board(board, rules, &connectivity);
    let engine = DrcEngine::new(&expr, rules.rules_path).0;
    let mut state = FillState::default();
    let filler = Filler::new(&expr, &engine, &mut state, false);
    filler.build_smoothed_poly(zone, layer, board_outline, with_apron).map(|(polygon, apron)| SmoothedPoly { polygon, apron })
}

pub fn zone_smoothed_outline_polygon(board: &mut Board, rules: &FillRules, zone: usize, clearance: i32, error_loc: crate::geom::shape::ErrorLoc, board_outline: Option<&ShapePolySet>) -> ShapePolySet {
    let connectivity = ConnectivityData::build(board);
    let expr = expr_board(board, rules, &connectivity);
    let engine = DrcEngine::new(&expr, rules.rules_path).0;
    let mut state = FillState::default();
    let filler = Filler::new(&expr, &engine, &mut state, false);
    let mut buffer = ShapePolySet::new();
    filler.transform_smoothed_outline_with_board_outline(zone, &mut buffer, clearance, error_loc, board_outline);
    buffer
}

pub fn zone_interacting_zones(board: &mut Board, rules: &FillRules, zone: usize, layer: PcbLayerId) -> (Vec<usize>, Vec<usize>) {
    let connectivity = ConnectivityData::build(board);
    let expr = expr_board(board, rules, &connectivity);
    let engine = DrcEngine::new(&expr, rules.rules_path).0;
    let mut state = FillState::default();
    let filler = Filler::new(&expr, &engine, &mut state, false);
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

pub fn fill(board: &mut Board, rules: &FillRules, zones: &[u32]) -> FillReport {
    let mut connectivity = ConnectivityData::build(board);
    let board_cu = Lset::all_cu_mask(board.copper_layer_count);
    set_conditional_flashing(board, board_cu, rules.design.max_error);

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
            state.fills.insert((z as usize, layer), ShapePolySet::new());
        }
        zone.un_fill();
    }

    if let Some(progress) = rules.progress {
        progress.report("Building zone fills...");
        progress.set_max_progress(zones.len() as i32);
        progress.keep_refreshing();
    }

    let engine = {
        let expr = expr_board(board, rules, &connectivity);
        let engine = DrcEngine::new(&expr, rules.rules_path).0;
        state.worst_clearance = max_clearance_value(&engine, &expr);
        state.biggest_clearance = biggest_clearance_value(&engine, &expr);
        let (valid, outline) = board_polygon_outlines(board, true);
        state.board_outline_valid = valid;
        state.board_outline = outline;
        let mut filler = Filler::new(&expr, &engine, &mut state, rules.iterative_refill);
        for (z, layer) in filler.fill_order(&to_fill) {
            if cancelled(rules) {
                return FillReport { refill_converged: true };
            }
            if let Some(fill) = filler.fill_single_zone(z, layer) {
                filler.state.fills.insert((z, layer), fill);
                if let Some(progress) = rules.progress {
                    progress.advance_progress();
                }
            }
        }
        engine
    };
    publish_fills(board, &state, &to_fill);
    if cancelled(rules) {
        return FillReport { refill_converged: true };
    }
    if let Some(progress) = rules.progress {
        progress.advance_phase("Removing isolated copper islands...");
        progress.keep_refreshing();
    }

    refresh_zones_in_connectivity(&mut connectivity, board, islands_map.keys().copied());
    connectivity.fill_isolated_islands_map(board, &mut islands_map);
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

    let mut refill = Refill { board, rules, engine: &engine, connectivity: &mut connectivity, zones, state: &mut state };
    let refill_converged = refill.run(&removed_island_layers, &initially_fully_isolated);
    if cancelled(rules) {
        return FillReport { refill_converged };
    }
    if let Some(progress) = rules.progress {
        progress.advance_phase(&progress.message());
        progress.keep_refreshing();
    }

    remove_islands_outside_board(board, zones, &mut state);
    publish_fills(board, &state, &to_fill);
    reevaluate_flashing(board, board_cu);
    FillReport { refill_converged }
}

fn cancelled(rules: &FillRules) -> bool {
    rules.progress.is_some_and(|progress| progress.is_cancelled())
}

fn publish_fills(board: &mut Board, state: &FillState, items: &[FillKey]) {
    for &(z, layer) in items {
        let fill = &state.fills[&(z, layer)];
        let entry = board.zones[z].fills.entry(layer).or_default();
        entry.outlines = (0..fill.outline_count())
            .map(|i| {
                let points = fill.coutline(i).cpoints().to_vec();
                LineChain { shapes: vec![(SHAPE_IS_PT, SHAPE_IS_PT); points.len()], points, arcs: Vec::new(), closed: true }
            })
            .collect();
    }
}

fn refresh_zones_in_connectivity(connectivity: &mut ConnectivityData, board: &Board, zones: impl Iterator<Item = u32>) {
    for z in zones {
        connectivity.remove(board, ItemRef::Zone(z));
        connectivity.add(board, ItemRef::Zone(z));
    }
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

    let mut via_overrides: Vec<(usize, Vec<(PcbLayerId, ZoneLayerOverride)>)> = Vec::new();
    for (t, track) in board.tracks.iter().enumerate() {
        let BoardTrack::Via(via) = track else { continue };
        if !via.padstack.remove_unconnected() {
            via_overrides.push((t, Vec::new()));
            continue;
        }
        let bbox = via.bounding_box();
        let center = via.pos;
        let hole_radius = via.drill_value(&board.legacy, board.net_name(via.net)) / 2 + 1;
        let test = |outline: &ShapePolySet| outline.contains(center, -1, hole_radius, false);
        let mut overrides = Vec::new();
        for layer in via.board_layer_set(board).and(board_cu).seq() {
            if !via.conditionally_flashed(layer) {
                continue;
            }
            let value = if in_pour_keepout(board, &bbox, layer, center) {
                ZoneLayerOverride::ForceNoZoneConnection
            } else {
                let drill = &via.padstack.drill;
                let start_end_only = via.padstack.unconnected_layer_mode == super::padstack::UnconnectedLayerMode::StartEndOnly;
                match highest_priority_zone(board, &bbox, layer, via.net, &test) {
                    Some(z) if board.zones[z].net == via.net && (!start_end_only || layer == drill.start || layer == drill.end) => {
                        ZoneLayerOverride::ForceFlashed
                    }
                    _ => ZoneLayerOverride::ForceNoZoneConnection,
                }
            };
            overrides.push((layer, value));
        }
        via_overrides.push((t, overrides));
    }

    let mut pad_overrides: Vec<(usize, usize, Vec<(PcbLayerId, ZoneLayerOverride)>)> = Vec::new();
    for (f, fp) in board.footprints.iter().enumerate() {
        for (p, pad) in fp.pads.iter().enumerate() {
            if !pad.padstack.remove_unconnected() {
                pad_overrides.push((f, p, Vec::new()));
                continue;
            }
            let bbox = pad.build_effective_shapes(max_error).bbox;
            let center = pad.pos;
            let test = |outline: &ShapePolySet| outline.contains(center, -1, 0, false);
            let mut overrides = Vec::new();
            for layer in pad.padstack.layer_set.and(board_cu).seq() {
                if !pad.conditionally_flashed(layer) {
                    continue;
                }
                let value = if in_pour_keepout(board, &bbox, layer, center) {
                    ZoneLayerOverride::ForceNoZoneConnection
                } else {
                    match highest_priority_zone(board, &bbox, layer, pad.net, &test) {
                        Some(z) if board.zones[z].net == pad.net => ZoneLayerOverride::ForceFlashed,
                        _ => ZoneLayerOverride::ForceNoZoneConnection,
                    }
                };
                overrides.push((layer, value));
            }
            pad_overrides.push((f, p, overrides));
        }
    }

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

fn reevaluate_flashing(board: &mut Board, board_cu: Lset) {
    let mut filled: HashMap<(i32, PcbLayerId), Vec<(Box2I, PolyContainmentIndex)>> = HashMap::new();
    for zone in &board.zones {
        if zone.is_rule_area {
            continue;
        }
        for layer in zone.layers.seq() {
            let fill = zone.fill_poly_set(layer);
            if fill.is_empty() {
                continue;
            }
            let mut index = PolyContainmentIndex::default();
            index.build(&fill);
            filled.entry((zone.net, layer)).or_default().push((zone_bbox(zone), index));
        }
    }
    let reaches = |net: i32, layer: PcbLayerId, center: crate::geom::V2, radius: i32| {
        filled
            .get(&(net, layer))
            .is_some_and(|zones| zones.iter().any(|(bbox, index)| bbox.inflated_by(radius).contains(center) && index.contains(center, radius)))
    };
    let copper_count = board.copper_layer_count;
    let mut changes: Vec<(usize, PcbLayerId)> = Vec::new();
    for (t, track) in board.tracks.iter().enumerate() {
        let BoardTrack::Via(via) = track else { continue };
        let hole_radius = via.drill_value(&board.legacy, board.net_name(via.net)) / 2;
        for layer in via.layer_set(copper_count, board.design.tent_vias_front, board.design.tent_vias_back).and(board_cu).seq() {
            if via.zone_layer_override(layer) != ZoneLayerOverride::ForceFlashed {
                continue;
            }
            let reach = hole_radius.max(via.width(layer) / 2);
            if !reaches(via.net, layer, via.pos, reach) {
                changes.push((t, layer));
            }
        }
    }
    let mut pad_changes: Vec<(usize, usize, PcbLayerId)> = Vec::new();
    for (f, fp) in board.footprints.iter().enumerate() {
        for (p, pad) in fp.pads.iter().enumerate() {
            let drill = pad.padstack.drill.size;
            let hole_radius = if drill.x > 0 && drill.y > 0 { drill.x.min(drill.y) / 2 } else { 0 };
            for layer in pad.padstack.layer_set.and(board_cu).seq() {
                if pad.zone_layer_override(layer) != ZoneLayerOverride::ForceFlashed {
                    continue;
                }
                let size = pad.padstack.copper_layer(layer).shape.size;
                let reach = hole_radius.max(size.x.min(size.y) / 2);
                if !reaches(pad.net, layer, pad.pos, reach) {
                    pad_changes.push((f, p, layer));
                }
            }
        }
    }
    for (t, layer) in changes {
        let BoardTrack::Via(via) = &mut board.tracks[t] else { unreachable!() };
        via.zone_layer_overrides.insert(layer, ZoneLayerOverride::ForceNoZoneConnection);
    }
    for (f, p, layer) in pad_changes {
        board.footprints[f].pads[p].zone_layer_overrides.insert(layer, ZoneLayerOverride::ForceNoZoneConnection);
    }
}

fn remove_islands_outside_board(board: &Board, zones: &[u32], state: &mut FillState) {
    let board_cu = Lset::all_cu_mask(board.copper_layer_count);
    let outline = state.board_outline.clone();
    for &z in zones {
        let zone = &board.zones[z as usize];
        let min_area = zone.min_thickness as f64 * zone.min_thickness as f64 * 3.0;
        for layer in zone.layers.and(board_cu).seq() {
            let Some(poly) = state.fills.get_mut(&(z as usize, layer)) else { continue };
            for jj in (0..poly.outline_count()).rev() {
                let test_poly = poly.coutline(jj).clone();
                let island_area = test_poly.area(true);
                if island_area < min_area {
                    continue;
                }
                let mut island = ShapePolySet::new();
                island.add_outline(&test_poly);
                let mut intersection = ShapePolySet::new();
                intersection.boolean_intersection_from(&outline, &island);
                if intersection.area() < island_area / 2.0 {
                    poly.delete_polygon(jj);
                }
            }
        }
    }
}

struct Refill<'r> {
    board: &'r mut Board,
    rules: &'r FillRules<'r>,
    engine: &'r DrcEngine,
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
        let connectivity: &ConnectivityData = self.connectivity;
        let expr = expr_board(self.board, self.rules, connectivity);
        let filler = Filler::new(&expr, self.engine, self.state, self.rules.iterative_refill);
        let mut list = Vec::new();
        let mut seen = BTreeSet::new();
        for &(changed_zone, changed_layer) in changed {
            let changed_info = &filler.zones[changed_zone as usize];
            let mut bbox = changed_info.bbox;
            bbox.inflate_by(filler.state.worst_clearance);
            for &z in self.zones {
                let info = &filler.zones[z as usize];
                if info.zone.is_rule_area || !info.zone.layers.contains(changed_layer) {
                    continue;
                }
                let same_net = changed_info.zone.net == info.zone.net;
                if z != changed_zone && !higher_priority(changed_info.zone, info.zone) && !same_net {
                    continue;
                }
                if z != changed_zone && !same_net {
                    if !filler.zone_knockout_may_interact(z as usize, changed_zone as usize) {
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
        let expr = expr_board(self.board, self.rules, connectivity);
        let mut filler = Filler::new(&expr, self.engine, self.state, self.rules.iterative_refill);
        let mut snapshot: HashMap<FillKey, ShapePolySet> = HashMap::new();
        for (i, info) in filler.zones.iter().enumerate() {
            if info.zone.is_rule_area {
                continue;
            }
            for layer in info.zone.layers.and(board_cu).and(snapshot_layers).seq() {
                if let Some(fill) = filler.live_fill(i, layer) {
                    if fill.outline_count() > 0 {
                        snapshot.insert((i, layer), fill.clone_drop_triangulation());
                    }
                }
            }
        }
        for &(z, layer) in items {
            if let Some(fill) = filler.refill_zone_from_cache(z as usize, layer, &snapshot) {
                filler.state.fills.insert((z as usize, layer), fill);
            }
        }
        drop(filler);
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
