use std::collections::BTreeMap;

use rustc_hash::FxHashMap;

use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::pad::{Pad, PadAttrib};
use crate::pcb::track::BoardTrack;
use crate::router::pns_kicad_iface::BoardChange;

use super::pcb_route_auto::{Connection, Entry, Layers, PAD_ERROR, Plan};
use super::pcb_route_verify::{Breach, Remedy};

#[derive(Default)]
pub(super) struct Limit {
    pub(super) banned: Vec<PcbLayerId>,
    pub(super) no_vias: bool,
    pub(super) no_pair: bool,
    pub(super) refused: bool,
    pub(super) because: String,
}

pub(super) struct ViaBan<'b> {
    cells: FxHashMap<(i32, i32), Vec<(V2, i32)>>,
    smd: FxHashMap<(i32, i32), Vec<&'b Pad>>,
    pitch: i32,
    smd_pitch: i32,
    diameter: i32,
    drill: i32,
    pub(super) gap: i32,
}

impl<'b> ViaBan<'b> {
    pub(super) fn of(board: &'b Board, laid: &[BoardChange], diameter: i32, drill: i32, gap: i32) -> ViaBan<'b> {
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
        let soldered: Vec<&Pad> = board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).filter(|pad| matches!(pad.attribute, PadAttrib::Smd | PadAttrib::Conn)).collect();
        let smd_pitch = diameter / 2 + soldered.iter().map(|pad| pad.bounding_radius(PAD_ERROR)).max().unwrap_or(0) + 1;
        let mut smd: FxHashMap<(i32, i32), Vec<&Pad>> = FxHashMap::default();
        for pad in soldered {
            smd.entry((pad.pos.x.div_euclid(smd_pitch), pad.pos.y.div_euclid(smd_pitch))).or_default().push(pad);
        }
        ViaBan { cells, smd, pitch, smd_pitch, diameter, drill, gap }
    }

    pub(super) fn clear(&self, at: V2) -> bool {
        let around = |pitch: i32| {
            let (x, y) = (at.x.div_euclid(pitch), at.y.div_euclid(pitch));
            (-1..=1).flat_map(move |dx| (-1..=1).map(move |dy| (x + dx, y + dy)))
        };
        around(self.pitch).all(|cell| self.cells.get(&cell).is_none_or(|found| found.iter().all(|&(other, radius)| apart(at, other) >= f64::from(self.drill / 2 + radius + self.gap))))
            && around(self.smd_pitch).all(|cell| self.smd.get(&cell).is_none_or(|pads| pads.iter().all(|pad| !pad.hit_test(at, self.diameter / 2, PAD_ERROR))))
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

pub(super) fn written(change: &BoardChange) -> Option<&BoardTrack> {
    match change {
        BoardChange::Add { item, .. } | BoardChange::Modify(item) => Some(item),
        _ => None,
    }
}

pub(super) fn apply_to_board(board: &mut Board, changes: &[BoardChange]) {
    for change in changes {
        match change {
            BoardChange::Add { item, .. } => board.tracks.push(item.clone()),
            BoardChange::Remove(uuid) => board.tracks.retain(|track| track.uuid() != *uuid),
            BoardChange::Modify(item) => {
                if let Some(slot) = board.tracks.iter_mut().find(|track| track.uuid() == item.uuid()) {
                    *slot = item.clone();
                }
            }
            BoardChange::MoveFootprint { .. } => {}
        }
    }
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
        match (breach.remedy, broke) {
            (Remedy::Elsewhere, Some(BoardTrack::Track(track))) if !limit.banned.contains(&track.layer) => limit.banned.push(track.layer),
            (Remedy::Elsewhere, Some(BoardTrack::Via(_))) | (Remedy::NoVias, _) if !limit.no_vias => limit.no_vias = true,
            _ => limit.refused = true,
        }
    }
}

pub(super) fn refuse(log: &mut Vec<Entry>, failed: &mut BTreeMap<usize, String>, connections: &[Connection], found: &[(usize, Breach)]) {
    let mut gone: BTreeMap<i32, (usize, String)> = BTreeMap::new();
    for (at, breach) in found.iter().filter(|(_, breach)| breach.remedy == Remedy::Refuse) {
        for &index in &log[*at].of {
            let first = gone.entry(connections[index].net).or_insert_with(|| (*at, breach.reason.clone()));
            first.0 = first.0.min(*at);
        }
    }
    let mut slot = 0;
    log.retain(|entry| {
        let lost = entry.of.iter().find_map(|&index| gone.get(&connections[index].net).filter(|(at, _)| slot >= *at));
        slot += 1;
        if let Some((_, reason)) = lost {
            failed.extend(entry.of.iter().map(|&index| (index, reason.clone())));
        }
        lost.is_none()
    });
}
