use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use crate::kiid::Kiid;
use crate::libeval::drc_rule::Severity;
use crate::libeval::units::EdaUnits;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::job::DrcBoard;
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::drc::report::Violation;
use crate::pcb::drc::run::run_tests;
use crate::pcb::item_bbox::track_bbox;
use crate::pcb::text_vars;
use crate::pcb::track::BoardTrack;
use crate::pcb::zone::{TeardropType, Zone};
use crate::pcb::zone_fill::fill_board_zones_subset;
use crate::project::project_file::ProjectFile;

use super::pcb_route::RouterInputs;
use super::pcb_route_auto::{Entry, Plan};
use super::pcb_route_limits::{apply_to_board, written};

const PLACEMENT: [DrcCode; 11] = [
    DrcCode::AllowedItems,
    DrcCode::Clearance,
    DrcCode::DiffPairGapOutOfRange,
    DrcCode::DiffPairUncoupledLengthTooLong,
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

fn outside_lengths(plan: &Plan, mut board: Board, log: &[Entry], found: &[Violation]) -> Vec<(usize, Breach)> {
    let mut routed: BTreeMap<i32, usize> = BTreeMap::new();
    for (slot, entry) in log.iter().enumerate() {
        for &index in &entry.of {
            routed.entry(plan.connections[index].net).or_insert(slot);
        }
    }
    let pads = board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).map(|pad| (pad.uuid, pad.net));
    let net_of: BTreeMap<Kiid, i32> = board.tracks.iter().map(|track| (track.uuid(), track.net())).chain(pads).collect();
    let open: BTreeSet<i32> = ConnectivityData::build(&mut board).unconnected_edges().iter().map(|edge| edge.net).collect();
    found
        .iter()
        .filter(|violation| violation.code == DrcCode::LengthOutOfRange)
        .filter_map(|violation| {
            let net = *violation.items.iter().find_map(|id| net_of.get(id))?;
            let at = *routed.get(&net)?;
            let judged = !open.contains(&net) || violation.message.contains(" max length ");
            judged.then(|| (at, Breach { reason: format!("the length rule cannot be met: {}", violation.message), items: violation.items.clone(), remedy: Remedy::Refuse }))
        })
        .collect()
}

#[derive(Default)]
pub(super) struct BaseFills(BTreeMap<(Vec<u32>, String), BTreeMap<i32, usize>>);

impl BaseFills {
    fn missing(&mut self, file: &Path, base_board: &Board, zones: &[u32], own: Vec<BoardTrack>) -> &BTreeMap<i32, usize> {
        self.0.entry((zones.to_vec(), format!("{own:?}"))).or_insert_with(|| {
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
    let codes: Vec<DrcCode> = PLACEMENT.iter().chain(&SIZES).chain(&MEASURED).copied().collect();
    let found = violations(file, project, board_with(base_board, log), &codes, &[]);
    let placed: Vec<Violation> = found.iter().filter(|violation| (PLACEMENT.contains(&violation.code) || SIZES.contains(&violation.code)) && of_new(violation)).cloned().collect();
    if !placed.is_empty() {
        return attributed(placed);
    }
    if found.iter().any(|violation| MEASURED.contains(&violation.code)) {
        let outside = outside_lengths(plan, board_with(base_board, log), log, &found);
        if !outside.is_empty() {
            return outside;
        }
        let before = violations(file, project, base_board.clone(), &MEASURED, &[]);
        let count = |list: &[Violation], code: DrcCode| list.iter().filter(|violation| violation.code == code).count();
        let worse: Vec<(usize, Breach)> = MEASURED
            .iter()
            .filter(|&&code| count(&found, code) > count(&before, code))
            .filter_map(|&code| {
                let at = first_prefix(log.len(), |len| count(&violations(file, project, board_with(base_board, &log[..len]), &[code], &[]), code) > count(&before, code)) - 1;
                let fresh = found.iter().find(|violation| violation.code == code && !before.iter().any(|old| old.code == code && old.items == violation.items));
                let violation = fresh.or_else(|| found.iter().find(|violation| violation.code == code))?;
                let remedy = if code == DrcCode::ViaCountOutOfRange { Remedy::NoVias } else { Remedy::Refuse };
                Some((at, Breach::of(violation.clone(), remedy)))
            })
            .collect();
        if !worse.is_empty() {
            return worse;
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
