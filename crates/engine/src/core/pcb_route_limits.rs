use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use rustc_hash::FxHashMap;

use crate::geom::shape::ErrorLoc;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::drc::geometry::Courtyard;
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

const SQUARE: i32 = 1_000_000;

struct Soldered<'b> {
    pad: &'b Pad,
    reach: i64,
    shapes: OnceCell<Vec<ShapePolySet>>,
}

impl Soldered<'_> {
    fn under(&self, at: V2, accuracy: i32) -> bool {
        let (dx, dy) = (i64::from(at.x) - i64::from(self.pad.pos.x), i64::from(at.y) - i64::from(self.pad.pos.y));
        dx * dx + dy * dy <= self.reach * self.reach
            && self
                .shapes
                .get_or_init(|| {
                    self.pad
                        .padstack
                        .unique_layers()
                        .into_iter()
                        .map(|layer| {
                            let mut shape = ShapePolySet::new();
                            self.pad.transform_shape_to_polygon(&mut shape, layer, 0, PAD_ERROR, ErrorLoc::Inside, PAD_ERROR);
                            shape
                        })
                        .collect()
                })
                .iter()
                .any(|shape| shape.contains(at, -1, accuracy, false))
    }
}

pub(super) struct ViaBan<'b> {
    holes: FxHashMap<(i32, i32), Vec<(V2, i32)>>,
    pads: Vec<Soldered<'b>>,
    on_pads: FxHashMap<(i32, i32), Vec<u32>>,
    contacts: Vec<ShapePolySet>,
    accuracy: i32,
    pub(super) gap: i32,
}

fn square(at: V2) -> (i32, i32) {
    (at.x.div_euclid(SQUARE), at.y.div_euclid(SQUARE))
}

fn covered(at: V2, reach: i32) -> impl Iterator<Item = (i32, i32)> {
    let (low, high) = (square(V2::new(at.x - reach, at.y - reach)), square(V2::new(at.x + reach, at.y + reach)));
    (low.0..=high.0).flat_map(move |x| (low.1..=high.1).map(move |y| (x, y)))
}

impl<'b> ViaBan<'b> {
    pub(super) fn of(board: &'b Board, laid: &[BoardChange], diameter: i32, drill: i32, gap: i32) -> ViaBan<'b> {
        let drilled = board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).map(|pad| (pad.pos, pad.padstack.drill.size));
        let vias = board.tracks.iter().chain(laid.iter().filter_map(written)).filter_map(|track| match track {
            BoardTrack::Via(via) => Some((via.pos, via.padstack.drill.size)),
            BoardTrack::Track(_) => None,
        });
        let mut holes: FxHashMap<(i32, i32), Vec<(V2, i32)>> = FxHashMap::default();
        for (at, size) in drilled.chain(vias) {
            let radius = size.x.max(size.y) / 2;
            if radius > 0 {
                let keep = drill / 2 + radius + gap;
                for cell in covered(at, keep) {
                    holes.entry(cell).or_default().push((at, keep));
                }
            }
        }
        let accuracy = diameter / 2;
        let mut pads = Vec::new();
        let mut on_pads: FxHashMap<(i32, i32), Vec<u32>> = FxHashMap::default();
        for pad in board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).filter(|pad| matches!(pad.attribute, PadAttrib::Smd | PadAttrib::Conn)) {
            let reach = pad.bounding_radius(PAD_ERROR) + accuracy;
            for cell in covered(pad.pos, reach) {
                on_pads.entry(cell).or_default().push(pads.len() as u32);
            }
            pads.push(Soldered { pad, reach: i64::from(reach), shapes: OnceCell::new() });
        }
        let connectors = board.footprints.iter().filter(|footprint| footprint.pads.iter().any(|pad| pad.attribute == PadAttrib::Conn));
        let courtyards = connectors.map(|footprint| Courtyard::build(footprint, board.design.max_error));
        let contacts = courtyards.flat_map(|courtyard| [courtyard.front, courtyard.back]).filter(|area| area.outline_count() > 0).collect();
        ViaBan { holes, pads, on_pads, contacts, accuracy, gap }
    }

    pub(super) fn clear(&self, at: V2) -> bool {
        let cell = square(at);
        self.holes.get(&cell).is_none_or(|found| found.iter().all(|&(other, keep)| apart(at, other) >= f64::from(keep)))
            && self.on_pads.get(&cell).is_none_or(|found| found.iter().all(|&index| !self.pads[index as usize].under(at, self.accuracy)))
            && self.contacts.iter().all(|area| !area.contains(at, -1, self.accuracy, false))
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

pub(super) fn refuse(log: &mut Vec<Entry>, failed: &mut BTreeMap<usize, String>, connections: &[Connection], closed: &BTreeSet<i32>, found: &[(usize, Breach)]) {
    let mut gone: BTreeMap<i32, (usize, String)> = BTreeMap::new();
    for (at, breach) in found.iter().filter(|(_, breach)| breach.remedy == Remedy::Refuse) {
        for &index in &log[*at].of {
            let net = connections[index].net;
            let at = if closed.contains(&net) { 0 } else { *at };
            let first = gone.entry(net).or_insert_with(|| (at, breach.reason.clone()));
            first.0 = first.0.min(at);
        }
    }
    let mut slot = 0;
    let mut taken: BTreeMap<Kiid, String> = BTreeMap::new();
    log.retain(|entry| {
        let own = entry.of.iter().find_map(|&index| gone.get(&connections[index].net).filter(|(at, _)| slot >= *at).map(|(_, reason)| reason.clone()));
        let lost = own.or_else(|| entry.changes.iter().find_map(|change| taken.get(&replaced(change)?).cloned()));
        slot += 1;
        if let Some(reason) = &lost {
            failed.extend(entry.of.iter().map(|&index| (index, reason.clone())));
            taken.extend(entry.changes.iter().filter_map(written).map(|item| (item.uuid(), reason.clone())));
        }
        lost.is_none()
    });
}

pub(super) fn replaced(change: &BoardChange) -> Option<Kiid> {
    match change {
        BoardChange::Remove(uuid) => Some(*uuid),
        BoardChange::Modify(item) => Some(item.uuid()),
        _ => None,
    }
}
