use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use crate::kiid::Kiid;
use crate::libeval::drc_rule::{ConstraintOption, DrcConstraintType, Severity};
use crate::libeval::units::EdaUnits;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::dp_suffix::match_dp_suffix;
use crate::pcb::drc::job::DrcBoard;
use crate::pcb::drc::matched_length::matched_rules;
use crate::pcb::drc::provider::{for_each_geometry_item, RunOptions};
use crate::pcb::drc::report::Violation;
use crate::pcb::drc::run::run_tests;
use crate::pcb::item::{PCB_ARC_T, PCB_PAD_T, PCB_TRACE_T, PCB_VIA_T};
use crate::pcb::item_bbox::track_bbox;
use crate::pcb::layer::Lset;
use crate::pcb::text_vars;
use crate::pcb::track::BoardTrack;
use crate::pcb::zone::{TeardropType, Zone};
use crate::pcb::zone_fill::fill_board_zones_subset;
use crate::project::project_file::ProjectFile;

use super::pcb_route::RouterInputs;
use super::pcb_route_auto::{Entry, Plan};
use super::pcb_route_limits::{apply_to_board, written};

const PAIRED: [DrcCode; 2] = [DrcCode::DiffPairGapOutOfRange, DrcCode::DiffPairUncoupledLengthTooLong];
const PLACEMENT: [DrcCode; 9] = [
    DrcCode::AllowedItems,
    DrcCode::Clearance,
    DrcCode::DrilledHolesColocated,
    DrcCode::DrilledHolesTooClose,
    DrcCode::EdgeClearance,
    DrcCode::HoleClearance,
    DrcCode::ShortingItems,
    DrcCode::SoldermaskBridge,
    DrcCode::TracksCrossing,
];
const SIZES: [DrcCode; 5] = [DrcCode::TrackWidth, DrcCode::ViaDiameter, DrcCode::DrillOutOfRange, DrcCode::AnnularWidth, DrcCode::TrackSegmentLength];
const VIA_SIZES: [DrcCode; 3] = [DrcCode::ViaDiameter, DrcCode::DrillOutOfRange, DrcCode::AnnularWidth];
const MEASURED: [DrcCode; 3] = [DrcCode::LengthOutOfRange, DrcCode::SkewOutOfRange, DrcCode::ViaCountOutOfRange];
const FILL_REACH: i32 = 5_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Remedy {
    Elsewhere,
    NoVias,
    Refuse,
}

pub(super) struct Breach {
    pub(super) reason: String,
    pub(super) items: Vec<Kiid>,
    pub(super) remedy: Remedy,
}

impl Breach {
    fn of(violation: Violation, remedy: Remedy) -> Breach {
        let what = if violation.message.is_empty() { violation.code.title() } else { violation.message.as_str() };
        Breach { reason: format!("the route would break a design rule: {what}"), remedy, items: violation.items }
    }
}

fn violations(file: &Path, project: Option<&ProjectFile>, mut board: Board, codes: &[DrcCode], filled: &[u32]) -> Vec<Violation> {
    text_vars::set_project(&mut board, file);
    board.synchronize_properties();
    let mut drc = DrcBoard::new(file, board, project.cloned());
    for code in DrcCode::ALL {
        if !codes.contains(&code) {
            drc.design.set_severity(code, Severity::Ignore);
        }
    }
    let fills_are_stale = drc.board.zones.iter().enumerate().map(|(index, zone)| !zone.is_rule_area && !filled.contains(&(index as u32))).collect();
    let mut expr = drc.expr_board();
    expr.hide_zones(fills_are_stale);
    let mut checker = drc.engine(&expr);
    checker.report_every_error();
    checker.skip_ignored_providers();
    let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: true, test_footprints: false };
    run_tests(&checker, &expr, &drc.state, options, None).into_iter().filter(|violation| codes.contains(&violation.code)).collect()
}

fn new_items(log: &[Entry]) -> HashSet<Kiid> {
    log.iter().flat_map(|entry| &entry.changes).filter_map(written).map(BoardTrack::uuid).collect()
}

fn board_with(base_board: &Board, log: &[Entry]) -> Board {
    let mut board = base_board.clone();
    for entry in log {
        apply_to_board(&mut board, &entry.changes);
    }
    board
}

fn names(entry: &Entry, items: &[Kiid]) -> bool {
    entry.changes.iter().filter_map(written).any(|item| items.contains(&item.uuid()))
}

fn first_prefix(len: usize, mut broken: impl FnMut(usize) -> bool) -> usize {
    let (mut whole, mut first) = (0, len);
    while first - whole > 1 {
        let middle = (whole + first) / 2;
        if broken(middle) {
            first = middle;
        } else {
            whole = middle;
        }
    }
    first
}

fn missing_connections(file: &Path, mut board: Board, zones: &[u32]) -> (BTreeMap<i32, usize>, Board) {
    fill_board_zones_subset(&mut board, file, zones);
    let mut missing = BTreeMap::new();
    for edge in ConnectivityData::build(&mut board).unconnected_edges() {
        *missing.entry(edge.net).or_insert(0) += 1;
    }
    (missing, board)
}

type Identity = (DrcCode, Vec<Kiid>);

fn identity(violation: &Violation) -> Identity {
    let mut items = violation.items.clone();
    items.sort_unstable();
    (violation.code, items)
}

fn rule_name(violation: &Violation) -> Option<&str> {
    violation.rule.as_ref().map(|rule| rule.name.as_str())
}

struct After<'a> {
    log: &'a [Entry],
    board: Board,
    net_of: BTreeMap<Kiid, i32>,
    open: BTreeSet<i32>,
    routed: BTreeMap<i32, usize>,
    moved: BTreeMap<i32, usize>,
}

impl<'a> After<'a> {
    fn of(plan: &Plan, base_board: &Board, log: &'a [Entry]) -> After<'a> {
        let mut board = board_with(base_board, log);
        let mut routed: BTreeMap<i32, usize> = BTreeMap::new();
        let mut moved: BTreeMap<i32, usize> = BTreeMap::new();
        for (slot, entry) in log.iter().enumerate() {
            let own: BTreeSet<i32> = entry.of.iter().map(|&index| plan.connections[index].net).collect();
            for &net in &own {
                routed.entry(net).or_insert(slot);
            }
            for net in entry.changes.iter().filter_map(written).map(BoardTrack::net).filter(|net| !own.contains(net)) {
                moved.entry(net).or_insert(slot);
            }
        }
        let pads = board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).map(|pad| (pad.uuid, pad.net));
        let net_of: BTreeMap<Kiid, i32> = board.tracks.iter().map(|track| (track.uuid(), track.net())).chain(pads).collect();
        let open = ConnectivityData::build(&mut board).unconnected_edges().iter().map(|edge| edge.net).collect();
        After { log, board, net_of, open, routed, moved }
    }

    fn nets(&self, violation: &Violation) -> BTreeSet<i32> {
        violation.items.iter().filter_map(|id| self.net_of.get(id)).copied().collect()
    }

    fn slot_of(&self, net: i32) -> Option<usize> {
        self.routed.get(&net).or_else(|| self.moved.get(&net)).copied()
    }

    fn outside_lengths(&self, before: &[Violation], found: &[Violation]) -> Vec<(usize, Breach)> {
        let had: BTreeSet<Identity> = before.iter().map(identity).collect();
        let mut refused = Vec::new();
        for violation in found.iter().filter(|violation| violation.code == DrcCode::LengthOutOfRange) {
            for net in self.nets(violation) {
                let Some(at) = self.slot_of(net) else { continue };
                if !self.routed.contains_key(&net) && had.contains(&identity(violation)) {
                    continue;
                }
                if !self.open.contains(&net) || violation.message.contains(" max length ") {
                    let reason = format!("the length rule cannot be met: {}", violation.message);
                    refused.push((at, Breach { reason, items: violation.items.clone(), remedy: Remedy::Refuse }));
                }
            }
        }
        refused
    }

    fn added(&self, file: &Path, project: Option<&ProjectFile>, before: &[Violation], found: &[Violation]) -> Vec<(usize, Breach)> {
        let had: BTreeSet<Identity> = before.iter().map(identity).collect();
        let flagged: BTreeSet<(DrcCode, Option<&str>, i32)> = before.iter().flat_map(|violation| self.nets(violation).into_iter().map(move |net| (violation.code, rule_name(violation), net))).collect();
        let mut refused = Vec::new();
        for violation in found.iter().filter(|violation| violation.code != DrcCode::LengthOutOfRange && (MEASURED.contains(&violation.code) || PAIRED.contains(&violation.code))) {
            if had.contains(&identity(violation)) {
                continue;
            }
            let named = self.nets(violation);
            let few = violation.message.contains(" min count ");
            let still_unfinished = named.iter().all(|&net| self.open.contains(&net) && flagged.contains(&(violation.code, rule_name(violation), net)));
            if still_unfinished && !violation.message.contains(" max count ") {
                continue;
            }
            let targets = match violation.code {
                DrcCode::SkewOutOfRange => self.in_skew_rule(file, project, rule_name(violation), &named),
                _ => named,
            };
            for net in targets {
                let Some(first) = self.slot_of(net) else { continue };
                if violation.code == DrcCode::ViaCountOutOfRange && few && self.open.contains(&net) {
                    continue;
                }
                let (at, remedy) = if violation.code == DrcCode::ViaCountOutOfRange && !few { (self.last_via(net).unwrap_or(first), Remedy::NoVias) } else { (first, Remedy::Refuse) };
                let reason = format!("the route would break a design rule: {}", violation.message);
                refused.push((at, Breach { reason, items: violation.items.clone(), remedy }));
            }
        }
        refused
    }

    fn last_via(&self, net: i32) -> Option<usize> {
        self.log.iter().rposition(|entry| entry.changes.iter().filter_map(written).any(|item| matches!(item, BoardTrack::Via(via) if via.net == net)))
    }

    fn in_skew_rule(&self, file: &Path, project: Option<&ProjectFile>, rule: Option<&str>, named: &BTreeSet<i32>) -> BTreeSet<i32> {
        let mut board = self.board.clone();
        text_vars::set_project(&mut board, file);
        board.synchronize_properties();
        let drc = DrcBoard::new(file, board, project.cloned());
        let expr = drc.expr_board();
        let engine = drc.engine(&expr);
        expr.rebuild_from_to_cache();
        let within_pairs = engine.rules.iter().filter(|found| Some(found.name.as_str()) == rule).filter_map(|found| found.find_constraint(DrcConstraintType::Skew)).any(|skew| skew.options() >> ConstraintOption::SkewWithinDiffPairs as u8 & 1 == 1);
        if within_pairs {
            let partners = named.iter().filter_map(|&net| {
                let (polarity, partner, _) = match_dp_suffix(&drc.board.nets[net as usize]);
                (polarity != 0).then(|| drc.board.find_net_by_name(&partner)).flatten()
            });
            return named.iter().copied().chain(partners).collect();
        }
        let mut members = named.clone();
        let copper = Lset::all_cu_mask(drc.board.copper_layer_count);
        for_each_geometry_item(&expr, &[PCB_TRACE_T, PCB_ARC_T, PCB_VIA_T, PCB_PAD_T], copper, &mut |item| {
            if let Some(net) = item.net(&drc.board).filter(|&net| self.slot_of(net).is_some() && !members.contains(&net)) {
                if matched_rules(&engine, &expr, item).iter().any(|&index| Some(engine.rules[index].name.as_str()) == rule) {
                    members.insert(net);
                }
            }
            true
        });
        members
    }
}

#[derive(Default)]
pub(super) struct BaseFills {
    fills: BTreeMap<(Vec<u32>, String), BTreeMap<i32, usize>>,
    violations: Option<Vec<Violation>>,
}

impl BaseFills {
    fn missing(&mut self, file: &Path, base_board: &Board, zones: &[u32], own: Vec<BoardTrack>) -> &BTreeMap<i32, usize> {
        self.fills.entry((zones.to_vec(), format!("{own:?}"))).or_insert_with(|| {
            let mut board = base_board.clone();
            board.tracks.extend(own);
            missing_connections(file, board, zones).0
        })
    }
}

fn pours(zone: &Zone) -> bool {
    !zone.is_rule_area && zone.teardrop_type == TeardropType::None
}

struct Pours {
    cut: Vec<(i32, Vec<Kiid>)>,
    filled: Board,
    zones: Vec<u32>,
}

fn pours_of(file: &Path, base_board: &Board, log: &[Entry], fills: &mut BaseFills) -> Option<Pours> {
    let new = new_items(log);
    let after = board_with(base_board, log);
    let laid: Vec<(&BoardTrack, _)> = after.tracks.iter().filter(|track| new.contains(&track.uuid())).map(|track| (track, track_bbox(&after, track))).collect();
    let near = |zone: &Zone| -> Vec<Kiid> {
        let mut area = zone_bbox(zone);
        area.inflate_by(FILL_REACH);
        laid.iter()
            .filter(|(track, bbox)| track.net() != zone.net && area.intersects(bbox))
            .filter(|(track, _)| match track {
                BoardTrack::Track(track) => zone.layers.contains(track.layer),
                BoardTrack::Via(_) => true,
            })
            .map(|(track, _)| track.uuid())
            .collect()
    };
    let touched: Vec<(u32, Vec<Kiid>)> = base_board.zones.iter().enumerate().filter(|(_, zone)| pours(zone)).map(|(index, zone)| (index as u32, near(zone))).filter(|(_, items)| !items.is_empty()).collect();
    if touched.is_empty() {
        return None;
    }
    let mut zones: Vec<u32> = touched.iter().map(|&(zone, _)| zone).collect();
    loop {
        let above: Vec<u32> = base_board
            .zones
            .iter()
            .enumerate()
            .filter(|(index, zone)| pours(zone) && !zones.contains(&(*index as u32)))
            .filter(|(_, zone)| zones.iter().any(|&below| zone.priority > base_board.zones[below as usize].priority && zone_bbox(zone).intersects(&zone_bbox(&base_board.zones[below as usize]))))
            .map(|(index, _)| index as u32)
            .collect();
        if above.is_empty() {
            break;
        }
        zones.extend(above);
    }
    zones.sort_unstable();
    let (is, filled) = missing_connections(file, after.clone(), &zones);
    let nets: BTreeSet<i32> = touched.iter().map(|&(zone, _)| base_board.zones[zone as usize].net).filter(|&net| net > 0).collect();
    let of = |counts: &BTreeMap<i32, usize>, net: i32| counts.get(&net).copied().unwrap_or(0);
    let cut = nets
        .into_iter()
        .filter(|&net| of(&is, net) > 0)
        .filter(|&net| {
            let own: Vec<BoardTrack> = laid.iter().filter(|(track, _)| track.net() == net).map(|(track, _)| (*track).clone()).collect();
            of(&is, net) > of(fills.missing(file, base_board, &zones, own), net)
        })
        .map(|net| (net, touched.iter().filter(|&&(zone, _)| base_board.zones[zone as usize].net == net).flat_map(|(_, items)| items.iter().copied()).collect()))
        .collect();
    Some(Pours { cut, filled, zones })
}

pub(super) fn breaches(plan: &Plan, base_board: &Board, inputs: &RouterInputs, log: &[Entry], fills: &mut BaseFills) -> Vec<(usize, Breach)> {
    let new = new_items(log);
    if new.is_empty() {
        return Vec::new();
    }
    let (file, project) = (plan.file.as_path(), inputs.project_file());
    let of_new = |violation: &Violation| violation.items.iter().any(|id| new.contains(id));
    let attributed = |found: Vec<Violation>| -> Vec<(usize, Breach)> {
        found
            .into_iter()
            .filter_map(|violation| {
                let remedy = match violation.code {
                    DrcCode::DiffPairUncoupledLengthTooLong => Remedy::Refuse,
                    code if VIA_SIZES.contains(&code) => Remedy::NoVias,
                    _ => Remedy::Elsewhere,
                };
                Some((log.iter().rposition(|entry| names(entry, &violation.items))?, Breach::of(violation, remedy)))
            })
            .collect()
    };
    let codes: Vec<DrcCode> = PLACEMENT.iter().chain(&PAIRED).chain(&SIZES).chain(&MEASURED).copied().collect();
    let found = violations(file, project, board_with(base_board, log), &codes, &[]);
    let placed: Vec<Violation> = found.iter().filter(|violation| (PLACEMENT.contains(&violation.code) || PAIRED.contains(&violation.code) || SIZES.contains(&violation.code)) && of_new(violation)).cloned().collect();
    if !placed.is_empty() {
        return attributed(placed);
    }
    if found.iter().any(|violation| MEASURED.contains(&violation.code) || PAIRED.contains(&violation.code)) {
        let between: Vec<DrcCode> = MEASURED.iter().chain(&PAIRED).copied().collect();
        let before = fills.violations.get_or_insert_with(|| violations(file, project, base_board.clone(), &between, &[]));
        let after = After::of(plan, base_board, log);
        let mut refused = after.outside_lengths(before, &found);
        refused.extend(after.added(file, project, before, &found));
        if !refused.is_empty() {
            return refused;
        }
    }
    let Some(poured) = pours_of(file, base_board, log, fills) else { return Vec::new() };
    if poured.cut.is_empty() {
        return attributed(violations(file, project, poured.filled, &[DrcCode::SoldermaskBridge], &poured.zones).into_iter().filter(of_new).collect());
    }
    let mut cut_at: BTreeMap<usize, Vec<i32>> = BTreeMap::new();
    poured
        .cut
        .into_iter()
        .filter_map(|(net, items)| {
            let first = first_prefix(log.len(), |len| cut_at.entry(len).or_insert_with(|| pours_of(file, base_board, &log[..len], fills).map_or_else(Vec::new, |poured| poured.cut.iter().map(|&(other, _)| other).collect())).contains(&net));
            let at = log[..first].iter().rposition(|entry| names(entry, &items))?;
            let reason = format!("the route would cut a zone of {} off from its net", base_board.nets[net as usize]);
            Some((at, Breach { reason, items, remedy: Remedy::Elsewhere }))
        })
        .collect()
}
