use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use rustc_hash::FxHashMap;

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::libeval::drc_rule::Severity;
use crate::libeval::units::EdaUnits;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::job::DrcBoard;
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::drc::run::run_tests;
use crate::pcb::item_bbox::track_bbox;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::text_vars;
use crate::pcb::track::BoardTrack;
use crate::pcb::zone::TeardropType;
use crate::pcb::zone_fill::fill_board_zones_subset;
use crate::project::project_file::ProjectFile;
use crate::router::pns_kicad_iface::BoardChange;

use super::pcb_route::RouterInputs;
use super::pcb_route_auto::{Entry, Layers, Plan, apply_to_board, written};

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

const MEASURED: [DrcCode; 2] = [DrcCode::LengthOutOfRange, DrcCode::SkewOutOfRange];

pub(super) struct Breach {
    pub(super) reason: String,
    pub(super) items: Vec<Kiid>,
    pub(super) no_other_way: bool,
}

fn broken_rules(file: &Path, project: Option<&ProjectFile>, mut board: Board, new: &HashSet<Kiid>) -> Vec<Breach> {
    text_vars::set_project(&mut board, file);
    board.synchronize_properties();
    let mut drc = DrcBoard::new(file, board, project.cloned());
    let gated = |code: DrcCode| PLACEMENT.contains(&code) || MEASURED.contains(&code);
    for code in DrcCode::ALL {
        if !gated(code) {
            drc.design.set_severity(code, Severity::Ignore);
        }
    }
    let fills_are_stale = drc.board.zones.iter().map(|zone| !zone.is_rule_area).collect();
    let mut expr = drc.expr_board();
    expr.hide_zones(fills_are_stale);
    let mut checker = drc.engine(&expr);
    checker.report_every_error();
    checker.skip_ignored_providers();
    let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: true, test_footprints: false };
    run_tests(&checker, &expr, &drc.state, options, None)
        .into_iter()
        .filter(|violation| gated(violation.code) && violation.items.iter().any(|id| new.contains(id)))
        .map(|violation| {
            let what = if violation.message.is_empty() { violation.code.title() } else { violation.message.as_str() };
            Breach { reason: format!("the route would break a design rule: {what}"), no_other_way: MEASURED.contains(&violation.code), items: violation.items }
        })
        .collect()
}

fn missing_connections(file: &Path, mut board: Board, zones: &[u32]) -> BTreeMap<i32, usize> {
    fill_board_zones_subset(&mut board, file, zones);
    let mut missing = BTreeMap::new();
    for edge in ConnectivityData::build(&mut board).unconnected_edges() {
        *missing.entry(edge.net).or_insert(0) += 1;
    }
    missing
}

fn cut_zones(file: &Path, before: &Board, after: &Board, new: &HashSet<Kiid>, routed: &BTreeMap<i32, usize>) -> Vec<Breach> {
    let laid: Vec<(&BoardTrack, _)> = after.tracks.iter().filter(|track| new.contains(&track.uuid())).map(|track| (track, track_bbox(after, track))).collect();
    let crossing = |index: usize| -> Vec<Kiid> {
        let zone = &before.zones[index];
        if zone.is_rule_area || zone.teardrop_type != TeardropType::None {
            return Vec::new();
        }
        let area = zone_bbox(zone);
        laid.iter()
            .filter(|(track, bbox)| track.net() != zone.net && area.intersects(bbox))
            .filter(|(track, _)| match track {
                BoardTrack::Track(track) => zone.layers.contains(track.layer),
                BoardTrack::Via(_) => true,
            })
            .map(|(track, _)| track.uuid())
            .collect()
    };
    let touched: Vec<(u32, Vec<Kiid>)> = (0..before.zones.len()).map(|index| (index as u32, crossing(index))).filter(|(_, items)| !items.is_empty()).collect();
    if touched.is_empty() {
        return Vec::new();
    }
    let zones: Vec<u32> = touched.iter().map(|&(zone, _)| zone).collect();
    let (was, is) = rayon::join(|| missing_connections(file, before.clone(), &zones), || missing_connections(file, after.clone(), &zones));
    let nets: BTreeSet<i32> = zones.iter().map(|&zone| before.zones[zone as usize].net).filter(|&net| net > 0).collect();
    let of = |counts: &BTreeMap<i32, usize>, net: i32| counts.get(&net).copied().unwrap_or(0);
    nets.into_iter()
        .filter(|&net| of(&is, net) + of(routed, net) > of(&was, net))
        .map(|net| Breach {
            reason: format!("the route would cut a zone of {} off from its net", before.nets[net as usize]),
            items: touched.iter().filter(|&&(zone, _)| before.zones[zone as usize].net == net).flat_map(|(_, items)| items.iter().copied()).collect(),
            no_other_way: false,
        })
        .collect()
}

#[derive(Default)]
pub(super) struct Limit {
    pub(super) banned: Vec<PcbLayerId>,
    pub(super) no_vias: bool,
    pub(super) no_pair: bool,
    pub(super) refused: bool,
    pub(super) because: String,
}

pub(super) struct Holes {
    cells: FxHashMap<(i32, i32), Vec<(V2, i32)>>,
    pitch: i32,
    drill: i32,
    pub(super) gap: i32,
}

impl Holes {
    pub(super) fn of(board: &Board, laid: &[BoardChange], drill: i32, gap: i32) -> Holes {
        let pads = board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).map(|pad| (pad.pos, pad.padstack.drill.size));
        let vias = board.tracks.iter().chain(laid.iter().filter_map(written)).filter_map(|track| match track {
            BoardTrack::Via(via) => Some((via.pos, via.padstack.drill.size)),
            BoardTrack::Track(_) => None,
        });
        let found: Vec<(V2, i32)> = pads.chain(vias).map(|(at, size)| (at, size.x.max(size.y) / 2)).filter(|&(_, radius)| radius > 0).collect();
        let pitch = drill / 2 + gap + found.iter().map(|&(_, radius)| radius).max().unwrap_or(0) + 1;
        let mut cells: FxHashMap<(i32, i32), Vec<(V2, i32)>> = FxHashMap::default();
        for (at, radius) in found {
            cells.entry((at.x.div_euclid(pitch), at.y.div_euclid(pitch))).or_default().push((at, radius));
        }
        Holes { cells, pitch, drill, gap }
    }

    pub(super) fn clear(&self, at: V2) -> bool {
        let (x, y) = (at.x.div_euclid(self.pitch), at.y.div_euclid(self.pitch));
        (-1..=1).all(|dx| {
            (-1..=1).all(|dy| {
                self.cells.get(&(x + dx, y + dy)).is_none_or(|found| found.iter().all(|&(other, radius)| apart(at, other) >= f64::from(self.drill / 2 + radius + self.gap)))
            })
        })
    }
}

pub(super) fn apart(a: V2, b: V2) -> f64 {
    (f64::from(a.x) - f64::from(b.x)).hypot(f64::from(a.y) - f64::from(b.y))
}

pub(super) fn narrowed(plan: &Plan, limits: &BTreeMap<usize, Limit>) -> Vec<Layers> {
    plan.layers_for
        .iter()
        .enumerate()
        .map(|(index, layers)| {
            let mut layers = layers.clone();
            if let Some(limit) = limits.get(&index) {
                for side in [&mut layers.source, &mut layers.target, &mut layers.middle] {
                    side.retain(|layer| !limit.banned.contains(layer));
                }
                layers.vias &= !limit.no_vias;
            }
            layers
        })
        .collect()
}

pub(super) fn breaches(plan: &Plan, base_board: &Board, inputs: &RouterInputs, log: &[Entry]) -> Vec<(usize, Breach)> {
    let new: HashSet<Kiid> = log.iter().flat_map(|entry| &entry.changes).filter_map(written).map(BoardTrack::uuid).collect();
    if new.is_empty() {
        return Vec::new();
    }
    let mut board = base_board.clone();
    for entry in log {
        apply_to_board(&mut board, &entry.changes);
    }
    let mut found = broken_rules(&plan.file, inputs.project_file(), board.clone(), &new);
    if found.is_empty() {
        let mut routed: BTreeMap<i32, usize> = BTreeMap::new();
        for &index in log.iter().flat_map(|entry| &entry.of) {
            *routed.entry(plan.connections[index].net).or_insert(0) += 1;
        }
        found = cut_zones(&plan.file, base_board, &board, &new, &routed);
    }
    found
        .into_iter()
        .filter_map(|breach| {
            let at = log.iter().rposition(|entry| entry.changes.iter().filter_map(written).any(|item| breach.items.contains(&item.uuid())))?;
            Some((at, breach))
        })
        .collect()
}

pub(super) fn limit(limits: &mut BTreeMap<usize, Limit>, entry: &Entry, breach: &Breach) {
    let broke = entry.changes.iter().filter_map(written).find(|item| breach.items.contains(&item.uuid()));
    for &index in &entry.of {
        let limit = limits.entry(index).or_default();
        limit.because = breach.reason.clone();
        if entry.of.len() > 1 {
            limit.no_pair = true;
            continue;
        }
        match broke {
            _ if breach.no_other_way => limit.refused = true,
            Some(BoardTrack::Via(_)) if !limit.no_vias => limit.no_vias = true,
            Some(BoardTrack::Track(track)) if !limit.banned.contains(&track.layer) => limit.banned.push(track.layer),
            _ => limit.refused = true,
        }
    }
}
