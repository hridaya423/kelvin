// Port of KiCad 10.0.8 pcbnew/tools/multichannel_tool.cpp (FindExistingRuleAreas, findComponentsInRuleArea, findPlacementGroup, resolveConnectionTopology, matchBySymbolInstancePath, FormatComponentList).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::libeval::drc_rule::DrcRuleCondition;
use crate::libeval::units::wild_compare_string;
use crate::pcb::board::Board;
use crate::pcb::component_class::{ComponentClassSettings, combined_component_classes};
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::connectivity::topo_match::{ComponentMatches, ConnectionGraph};
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::expr::item::ItemId;
use crate::pcb::expr::{ExprBoard, PcbExpr, PcbExprHost, evaluate_for};
use crate::pcb::layer::F_CU;
use crate::pcb::net_settings::NetSettings;
use crate::pcb::zone::PlacementSource;
use crate::project::project_file::ProjectFile;

pub(super) struct RuleArea {
    pub zone: usize,
    pub name: String,
    pub source: PlacementSource,
    pub center: V2,
    pub group: Option<usize>,
    pub components: BTreeSet<usize>,
    pub design_block: Option<BTreeSet<Kiid>>,
    pub scratch: bool,
}

pub(super) struct Compat {
    pub ok: bool,
    pub error: String,
    pub matching: ComponentMatches,
    pub reasons: Vec<String>,
}

pub(super) fn with_expr<R>(board: &Board, file: Option<&ProjectFile>, run: impl FnOnce(&ExprBoard) -> R) -> R {
    let design = BoardDesignSettings::load(file, board);
    let net_settings = NetSettings::load(file, &board.legacy);
    let connectivity = ConnectivityData::default();
    let mut expr = ExprBoard::new(board, &design, &net_settings, &connectivity);
    let classes = combined_component_classes(&expr, &ComponentClassSettings::load(file));
    expr.set_component_classes(classes);
    run(&expr)
}

pub(super) fn matching_items(expr: &ExprBoard, rule: &str, candidates: impl IntoIterator<Item = ItemId>) -> Vec<ItemId> {
    let mut condition: DrcRuleCondition<PcbExpr> = DrcRuleCondition::new(rule);
    if !condition.compile(&PcbExprHost, None, 0, 0) {
        return Vec::new();
    }
    candidates.into_iter().filter(|item| evaluate_for(&condition, expr, Some(*item), Some(*item), 0, F_CU, None)).collect()
}

pub(super) fn outline_centre(points: &[V2]) -> V2 {
    let Some(first) = points.first() else { return V2::default() };
    let (mut min, mut max) = (*first, *first);
    for point in points {
        min = V2::new(min.x.min(point.x), min.y.min(point.y));
        max = V2::new(max.x.max(point.x), max.y.max(point.y));
    }
    V2::new(min.x + (max.x - min.x) / 2, min.y + (max.y - min.y) / 2)
}

fn find_placement_group(board: &Board, name: &str) -> Option<usize> {
    let mut found = None;
    for (at, group) in board.groups.iter().enumerate() {
        if !wild_compare_string(name, &group.name, true) {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(at);
    }
    found
}

fn find_components(expr: &ExprBoard, zone: usize) -> BTreeSet<usize> {
    let zone = &expr.board.zones[zone];
    let rule = match zone.placement_source_type {
        PlacementSource::Sheetname => format!("A.memberOfSheetOrChildren('{}')", zone.placement_source),
        PlacementSource::ComponentClass => format!("A.hasComponentClass('{}')", zone.placement_source),
        PlacementSource::GroupPlacement => format!("A.memberOfGroup('{}')", zone.placement_source),
    };
    let footprints = (0..expr.board.footprints.len()).map(|at| ItemId::Footprint(at as u32));
    matching_items(expr, &rule, footprints)
        .into_iter()
        .filter_map(|item| if let ItemId::Footprint(at) = item { Some(at as usize) } else { None })
        .collect()
}

pub(super) fn find_existing_rule_areas(expr: &ExprBoard) -> Vec<RuleArea> {
    let board = expr.board;
    let mut areas = Vec::new();
    for (at, zone) in board.zones.iter().enumerate() {
        if !zone.is_rule_area || !zone.placement_enabled {
            continue;
        }
        let group = (zone.placement_source_type == PlacementSource::GroupPlacement).then(|| find_placement_group(board, &zone.placement_source)).flatten();
        areas.push(RuleArea {
            zone: at,
            name: zone.name.clone(),
            source: zone.placement_source_type,
            center: zone.outline.first().map_or(V2::default(), |chain| outline_centre(&chain.points)),
            group,
            components: find_components(expr, at),
            design_block: None,
            scratch: false,
        });
    }
    areas
}

fn format_component_list(board: &Board, components: &BTreeSet<usize>) -> String {
    let mut references: Vec<&str> = components.iter().map(|&at| board.footprints[at].reference()).collect();
    references.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    if references.is_empty() {
        return "(none)".to_string();
    }
    references.chunks(10).map(|line| line.join(", ")).collect::<Vec<_>>().join("\n")
}

fn symbol_uuid(path: &str) -> Option<String> {
    let last = path.split('/').filter(|step| !step.is_empty()).last()?;
    (last != "00000000-0000-0000-0000-000000000000").then(|| last.to_ascii_lowercase())
}

fn match_by_symbol_instance_path(board: &Board, reference: &BTreeSet<usize>, target: &BTreeSet<usize>) -> Option<ComponentMatches> {
    if reference.is_empty() || reference.len() != target.len() {
        return None;
    }
    let mut target_by_uuid: HashMap<String, usize> = HashMap::new();
    for &at in target {
        let uuid = symbol_uuid(&board.footprints[at].path)?;
        if target_by_uuid.insert(uuid, at).is_some() {
            return None;
        }
    }
    let mut result = ComponentMatches::new();
    let mut used = HashSet::new();
    for &at in reference {
        let uuid = symbol_uuid(&board.footprints[at].path)?;
        let &target_at = target_by_uuid.get(&uuid)?;
        let (a, b) = (&board.footprints[at], &board.footprints[target_at]);
        if a.fpid != b.fpid || a.pads.len() != b.pads.len() || !used.insert(target_at) {
            return None;
        }
        result.insert(at, target_at);
    }
    Some(result)
}

fn global_nets(board: &Board, areas: &[RuleArea]) -> HashSet<i32> {
    let mut net_internal_areas: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for (area_at, area) in areas.iter().enumerate() {
        let mut counts: BTreeMap<i32, i32> = BTreeMap::new();
        for &fp in &area.components {
            for pad in board.footprints[fp].pads.iter().filter(|pad| pad.net > 0) {
                *counts.entry(pad.net).or_default() += 1;
            }
        }
        for (net, count) in counts {
            if count >= 2 {
                net_internal_areas.entry(net).or_default().push(area_at);
            }
        }
    }
    let disjoint = |a: usize, b: usize| areas[a].components.is_disjoint(&areas[b].components);
    let mut globals = HashSet::new();
    for (net, listed) in &net_internal_areas {
        'pairs: for i in 0..listed.len() {
            for j in i + 1..listed.len() {
                if disjoint(listed[i], listed[j]) {
                    globals.insert(*net);
                    break 'pairs;
                }
            }
        }
    }
    globals
}

pub(super) fn resolve_connection_topology(board: &Board, areas: &[RuleArea], reference: usize, target: usize) -> Compat {
    resolve_between(board, &areas[reference], &areas[target], &global_nets(board, areas))
}

pub(super) fn resolve_between(board: &Board, ref_area: &RuleArea, target_area: &RuleArea, globals: &HashSet<i32>) -> Compat {
    let mut compat = Compat { ok: false, error: String::new(), matching: ComponentMatches::new(), reasons: Vec::new() };
    if ref_area.design_block.is_some() && ref_area.components.is_empty() && target_area.components.is_empty() {
        compat.ok = true;
        compat.error = "OK".to_string();
        return compat;
    }
    if !ref_area.components.is_empty() {
        let shared: BTreeSet<usize> = ref_area.components.intersection(&target_area.components).copied().collect();
        if !shared.is_empty() {
            compat.error = "Target Rule Area shares components with the reference area".to_string();
            compat.reasons.push(
                "This target Rule Area selects the same components as the reference area. Repeat layout cannot copy a Rule Area onto itself. Give each placement Rule Area a distinct sheet, component class or group."
                    .to_string(),
            );
            compat.reasons.push(format!("Shared components:\n{}", format_component_list(board, &shared)));
            return compat;
        }
    }
    let ref_components: Vec<usize> = ref_area.components.iter().copied().collect();
    let target_components: Vec<usize> = target_area.components.iter().copied().collect();
    let graph_ref = ConnectionGraph::build_from_footprint_set(board, &ref_components, &target_components, globals);
    let graph_target = ConnectionGraph::build_from_footprint_set(board, &target_components, &ref_components, globals);
    let (mut status, reasons) = match graph_ref.find_isomorphism(&graph_target) {
        Ok(matches) => {
            compat.matching = matches;
            (true, Vec::new())
        }
        Err(reasons) => (false, reasons),
    };
    if !status && let Some(matches) = match_by_symbol_instance_path(board, &ref_area.components, &target_area.components) {
        compat.matching = matches;
        status = true;
    }
    if status {
        compat.ok = true;
        compat.error = "OK".to_string();
        return compat;
    }
    compat.matching.clear();
    for reason in reasons.iter().filter(|reason| !reason.reason.is_empty()) {
        compat.reasons.push(if !reason.reference.is_empty() && !reason.candidate.is_empty() {
            format!("{} -> {}: {}", reason.reference, reason.candidate, reason.reason)
        } else if !reason.reference.is_empty() {
            format!("{}: {}", reason.reference, reason.reason)
        } else {
            reason.reason.clone()
        });
    }
    if compat.reasons.is_empty() {
        compat.reasons.push("Topology mismatch".to_string());
    }
    if ref_area.components.len() != target_area.components.len() {
        compat.reasons.push(format!("Reference area total components: {}", ref_area.components.len()));
        compat.reasons.push(format!("Reference area components:\n{}", format_component_list(board, &ref_area.components)));
        compat.reasons.push(format!("Target area total components: {}", target_area.components.len()));
        compat.reasons.push(format!("Target area components:\n{}", format_component_list(board, &target_area.components)));
    }
    compat.error = compat.reasons[0].clone();
    compat
}

pub(super) fn zone_id(board: &Board, area: &RuleArea) -> Kiid {
    board.zones[area.zone].uuid
}
