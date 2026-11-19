// Port of KiCad 10.0.8 pcbnew/zone_filler.cpp (ZONE_FILLER::Fill and its helpers), with FillAllZones of
// pcbnew/tools/zone_filler_tool.cpp.

mod connect;
mod copper;
mod hatch;
mod items;
mod spokes;
#[cfg(test)]
mod tests;
mod zone_geom;

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use crate::geom::box2::Box2I;
use crate::geom::poly_containment_index::PolyContainmentIndex;
use crate::geom::shape::ShapeRef;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::stl_sort;
use crate::project::local_settings::LocalSettings;
use crate::project::project_file::ProjectFile;

use super::board::Board;
use super::board_connected_item::ItemRef;
use super::board_outline::board_polygon_outlines_inferred;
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

/// `ADVANCED_CFG::m_ExtraClearance`, 0.0005 mm.
const EXTRA_CLEARANCE: i32 = 500;

/// The passes of the iterative refill before `Fill` warns that it did not converge.
pub const MAX_REFILL_ITERATIONS: usize = 8;

/// What the zone filler reads besides the board: the design rules as `LoadBoard` and `InitEngine` set them up, and
/// `m_PrototypeZoneFill` of the project's local settings.
pub struct FillRules<'a> {
    pub design: &'a BoardDesignSettings,
    pub net_settings: &'a NetSettings,
    pub project: Option<&'a ProjectFile>,
    pub rules_path: Option<&'a Path>,
    pub prototype_zone_fill: bool,
}

/// What a fill reports besides the new fills. `refill_converged` is `false` when the iterative refill stopped at its
/// pass limit, where KiCad warns "Zone fills may be incorrect". `unported_knockouts` counts the knockouts of
/// dimensions, whose lines and arrows the engine does not build, that the port leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FillReport {
    pub refill_converged: bool,
    pub unported_knockouts: usize,
}

/// `ZONE_FILLER_TOOL::FillAllZones`: the teardrops built again, then every zone of the board, not the footprint zones.
pub fn fill_all_zones(board: &mut Board, rules: &FillRules) -> FillReport {
    update_teardrops(board, rules);
    let zones: Vec<u32> = (0..board.zones.len() as u32).collect();
    fill(board, rules, &zones)
}

/// `FillAllZones` of the board at `path`, with the rules that `LoadBoard` reads next to it: the project file, the
/// rule file and the local settings.
pub fn fill_board_zones(board: &mut Board, path: &Path) -> FillReport {
    with_board_rules(board, path, fill_all_zones)
}

/// `run` with the fill rules that `LoadBoard` reads next to the board at `path`.
pub(crate) fn with_board_rules(board: &mut Board, path: &Path, run: impl FnOnce(&mut Board, &FillRules) -> FillReport) -> FillReport {
    let read = |extension: &str| std::fs::read_to_string(path.with_extension(extension)).ok();
    let project = read("kicad_pro").and_then(|text| ProjectFile::parse(&text).ok());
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
    };
    run(board, &rules)
}

/// A zone of the board (`index < board.zones.len()`) or of a footprint, in `forEachBoardAndFootprintZone` order.
pub(crate) struct ZoneInfo<'a> {
    pub item: ItemId,
    pub zone: &'a Zone,
    pub bbox: Box2I,
    outline: OnceCell<ShapePolySet>,
}

impl ZoneInfo<'_> {
    /// `ZONE::Outline`, triangulated for collision tests as `SHAPE_POLY_SET::Collide` caches it.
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

/// A fill item: a zone by its `zone_infos` index, and a layer.
type FillKey = (usize, PcbLayerId);

/// The caches of `ZONE_FILLER` that live for one `Fill`, and the fills it builds.
#[derive(Default)]
struct FillState {
    worst_clearance: i32,
    biggest_clearance: i32,
    prototype_zone_fill: bool,
    unported_knockouts: Cell<usize>,
    board_outline_valid: bool,
    board_outline: ShapePolySet,
    /// The fills of the zones that this fill unfilled; other zones keep the fill of the board.
    fills: HashMap<FillKey, ShapePolySet>,
    pre_knockout_fill: HashMap<FillKey, ShapePolySet>,
    same_net_apron: HashMap<FillKey, ShapePolySet>,
    pre_hatch_solid_fill: HashMap<FillKey, ShapePolySet>,
    refill_results: HashMap<FillKey, (u128, ShapePolySet)>,
}

/// `ZONE_FILLER` while a pass reads the board: the rule engine and the zones.
struct Filler<'a, 's> {
    expr: &'a ExprBoard<'a>,
    engine: &'a DrcEngine,
    zones: Vec<ZoneInfo<'a>>,
    max_error: i32,
    zone_knockout_slack: i32,
    bboxes: RefCell<HashMap<ItemId, Box2I>>,
    state: &'s mut FillState,
}

impl<'a, 's> Filler<'a, 's> {
    fn new(expr: &'a ExprBoard<'a>, engine: &'a DrcEngine, state: &'s mut FillState) -> Filler<'a, 's> {
        let max_error = expr.design.max_error;
        let zones = zone_infos(expr.board);
        Filler { expr, engine, zones, max_error, zone_knockout_slack: EXTRA_CLEARANCE + max_error, bboxes: RefCell::default(), state }
    }

    fn board(&self) -> &'a Board {
        self.expr.board
    }

    /// `GetBoundingBox`, which KiCad's items cache.
    fn item_bbox(&self, item: ItemId) -> Box2I {
        if let Some(bbox) = self.bboxes.borrow().get(&item) {
            return *bbox;
        }
        let bbox = self.expr.bounding_box(item);
        self.bboxes.borrow_mut().insert(item, bbox);
        bbox
    }

    /// The fill of a zone on a layer as other fills read it, or `None` where the zone has no fill list for the
    /// layer: the new fill of a zone that this fill unfilled, else the fill of the board.
    fn live_fill(&self, zone: usize, layer: PcbLayerId) -> Option<ShapePolySet> {
        if let Some(fill) = self.state.fills.get(&(zone, layer)) {
            return Some(fill.clone());
        }
        let info = &self.zones[zone];
        info.zone.layers.contains(layer).then(|| info.zone.fill_poly_set(layer))
    }

    /// `ZONE_FILLER::zoneKnockoutMayInteract`.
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

    /// `ZONE_FILLER::fillSingleZone`.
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

    /// An order of the fill items in which every item comes after the items it depends on (`fill_item_dependency`).
    /// A fill reads only the published fills of its dependencies, so any such order gives the result of KiCad's
    /// dependency walk on its thread pool. A dependency has a higher priority, so `ZONE::HigherPriority` orders them.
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

/// `SHAPE_POLY_SET::GetHash` as one value.
fn hash_of(poly: &ShapePolySet) -> u128 {
    let hash = poly.get_hash();
    (hash.value64[0] as u128) | ((hash.value64[1] as u128) << 64)
}

/// The rule view of the board that the filler evaluates its constraints with.
pub(crate) fn expr_board<'a>(board: &'a Board, rules: &'a FillRules, connectivity: &'a ConnectivityData) -> ExprBoard<'a> {
    let mut expr = ExprBoard::new(board, rules.design, rules.net_settings, connectivity);
    let classes = combined_component_classes(&expr, &ComponentClassSettings::load(rules.project));
    expr.set_component_classes(classes);
    expr
}

/// `ZONE_FILLER::Fill( aZones, false )` on board zones, by index.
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

    let engine = {
        let expr = expr_board(board, rules, &connectivity);
        let engine = DrcEngine::new(&expr, rules.rules_path).0;
        state.worst_clearance = max_clearance_value(&engine, &expr);
        state.biggest_clearance = biggest_clearance_value(&engine, &expr);
        let (valid, outline) = board_polygon_outlines_inferred(board, &|f| expr.bounding_box(ItemId::Footprint(f as u32)));
        state.board_outline_valid = valid;
        state.board_outline = outline;
        let mut filler = Filler::new(&expr, &engine, &mut state);
        for (z, layer) in filler.fill_order(&to_fill) {
            if let Some(fill) = filler.fill_single_zone(z, layer) {
                filler.state.fills.insert((z, layer), fill);
            }
        }
        engine
    };
    publish_fills(board, &state, &to_fill);

    refresh_zones_in_connectivity(&mut connectivity, board, islands_map.keys().copied());
    connectivity.fill_isolated_islands_map(board, &mut islands_map);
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
        }
    }

    let mut refill = Refill { board, rules, engine: &engine, connectivity: &mut connectivity, zones, state: &mut state };
    let refill_converged = refill.run(&removed_island_layers, &initially_fully_isolated);

    remove_islands_outside_board(board, zones, &mut state);
    publish_fills(board, &state, &to_fill);
    reevaluate_flashing(board, board_cu);
    FillReport { refill_converged, unported_knockouts: state.unported_knockouts.get() }
}

/// `ZONE::SetFilledPolysList` for every fill item: the islands of the layer stay.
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

/// The first step of `CN_CONNECTIVITY_ALGO::FillIsolatedIslandsMap` without `aConnectivityAlreadyRebuilt`: each zone
/// is removed and added again, so that its items hold the new fill.
fn refresh_zones_in_connectivity(connectivity: &mut ConnectivityData, board: &Board, zones: impl Iterator<Item = u32>) {
    for z in zones {
        connectivity.remove(board, ItemRef::Zone(z));
        connectivity.add(board, ItemRef::Zone(z));
    }
}

/// The island removal of `Fill`, by the zone's mode, from the last island to the first. An island that stays is
/// marked with its index before the deletions that follow it, as KiCad marks it. Returns whether one was deleted.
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
            poly.delete_polygon(idx);
            removed = true;
        } else {
            zone.fills.entry(layer).or_default().islands.insert(idx as usize);
        }
    }
    removed
}

/// The flashing pass of `Fill` before the fills: each conditionally flashed layer of a via or pad flashes when the
/// highest-priority zone that reaches it has its net.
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

/// The second flashing pass of `Fill`: a forced flash stays only where a fill of the net reaches the via or pad.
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

/// The island check of `Fill` after the refill: an island of at least three times the squared minimum width whose
/// area lies less than half inside the board outline is deleted. The island marks keep their indices.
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

/// The iterative refill of `Fill`: when islands go, the zones that they knocked out reclaim the space.
struct Refill<'r> {
    board: &'r mut Board,
    rules: &'r FillRules<'r>,
    engine: &'r DrcEngine,
    connectivity: &'r mut ConnectivityData,
    zones: &'r [u32],
    state: &'r mut FillState,
}

impl Refill<'_> {
    /// Returns `false` when the passes did not converge.
    fn run(&mut self, removed_island_layers: &BTreeSet<(u32, PcbLayerId)>, initially_fully_isolated: &BTreeSet<(u32, PcbLayerId)>) -> bool {
        let seeds = self.same_net_overlap_seeds();
        if removed_island_layers.is_empty() && seeds.is_empty() {
            return true;
        }
        let mut changed: BTreeSet<(u32, PcbLayerId)> = removed_island_layers.clone();
        changed.extend(seeds);
        for iteration in 0..MAX_REFILL_ITERATIONS {
            let to_refill = self.candidates(&changed);
            if to_refill.is_empty() {
                break;
            }
            let before: Vec<u128> = to_refill.iter().map(|&(z, layer)| hash_of(&self.state.fills[&(z as usize, layer)])).collect();
            self.refill_wave(&to_refill);
            self.remove_refill_islands(&to_refill, initially_fully_isolated);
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

    /// The fill items of lower zones that a higher-priority zone of their net overlaps: the initial fill subtracts
    /// the higher zone's outline, the refill its fill (issue 23790).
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

    /// The (zone, layer) pairs that a change can affect: a lower-priority zone that the changed zone knocks out, or a
    /// zone of its net.
    fn candidates(&mut self, changed: &BTreeSet<(u32, PcbLayerId)>) -> Vec<(u32, PcbLayerId)> {
        let connectivity: &ConnectivityData = self.connectivity;
        let expr = expr_board(self.board, self.rules, connectivity);
        let filler = Filler::new(&expr, self.engine, self.state);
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

    /// One wave: every item refills from its cache against a snapshot of the fills before the wave.
    fn refill_wave(&mut self, items: &[(u32, PcbLayerId)]) {
        let board_cu = Lset::all_cu_mask(self.board.copper_layer_count);
        let mut snapshot_layers = Lset::EMPTY;
        for &(_, layer) in items {
            snapshot_layers.set(layer);
        }
        let connectivity: &ConnectivityData = self.connectivity;
        let expr = expr_board(self.board, self.rules, connectivity);
        let mut filler = Filler::new(&expr, self.engine, self.state);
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

    /// The island removal after a wave, on the refilled items only. A layer whose outlines were all islands in the
    /// first pass keeps them while they all still are.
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
