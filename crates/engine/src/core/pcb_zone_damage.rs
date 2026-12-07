// Port of KiCad 10.0.8 pcbnew/board_commit.cpp (BOARD_COMMIT::propagateDamage: the zones that a changed item makes stale)
// and of the dirty set of pcbnew/tools/zone_filler_tool.h (ZONE_FILLER_TOOL::DirtyZone, read by ZoneFillDirty).

use std::collections::BTreeSet;

use super::commit::Picker;
use super::design::{Design, DocId, Held, Slot};
use super::pcb_item::BoardRef;
use crate::geom::box2::Box2I;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::item_bbox::{drawing_bbox, footprint_bbox_with_pads, track_bbox};
use crate::pcb::layer::{EDGE_CUTS, Lset, MARGIN};
use crate::pcb::track::BoardTrack;
use crate::pcb::zone::Zone;

struct Damage {
    bbox: Box2I,
    layers: Lset,
}

pub(super) const FILL_COMMANDS: &[&str] = &["zone.fill", "zone.fill_selected", "zone.fill_dirty", "zone.unfill", "zone.merge_filled"];

fn copper_reach(layers: Lset) -> Lset {
    if layers.contains(EDGE_CUTS) || layers.contains(MARGIN) { Lset::all_cu() } else { layers.copper_only() }
}

fn damages(design: &Design, board: &Board, item: BoardRef, zones: &mut BTreeSet<Kiid>) -> Vec<Damage> {
    let mut list = Vec::new();
    match item {
        BoardRef::Footprint(footprint) => {
            let pads = design.pad_boxes(footprint, board.design.max_error);
            if copper_reach(Lset::of(&[footprint.layer])).any()
                && let Some(bbox) = footprint_bbox_with_pads(board, footprint, true, &pads)
            {
                list.push(Damage { bbox, layers: Lset::of(&[footprint.layer]) });
            }
            list.extend(footprint.pads.iter().zip(pads.iter()).filter(|(pad, _)| copper_reach(pad.padstack.layer_set).any()).map(|(pad, &bbox)| Damage { bbox, layers: pad.padstack.layer_set }));
            list.extend(
                footprint
                    .drawings
                    .iter()
                    .filter(|drawing| copper_reach(Lset::of(&[drawing.layer()])).any())
                    .filter_map(|drawing| drawing_bbox(board, Some(footprint), drawing).map(|bbox| Damage { bbox, layers: Lset::of(&[drawing.layer()]) })),
            );
            for zone in &footprint.zones {
                zones.insert(zone.uuid);
                list.push(Damage { bbox: zone_bbox(zone), layers: zone.layers });
            }
        }
        BoardRef::Drawing(drawing) => {
            if copper_reach(Lset::of(&[drawing.layer()])).any()
                && let Some(bbox) = drawing_bbox(board, None, drawing)
            {
                list.push(Damage { bbox, layers: Lset::of(&[drawing.layer()]) });
            }
        }
        BoardRef::Track(track) => {
            let layers = match track {
                BoardTrack::Track(track) => Lset::of(&[track.layer]),
                BoardTrack::Via(via) => via.layer_set(board.copper_layer_count, false, false),
            };
            list.push(Damage { bbox: track_bbox(board, track), layers });
        }
        BoardRef::Zone(zone) => {
            zones.insert(zone.uuid);
            list.push(Damage { bbox: zone_bbox(zone), layers: zone.layers });
        }
        BoardRef::Point(_) | BoardRef::Group(_) | BoardRef::Generator(_) => {}
    }
    list
}

fn stale_zones(design: &Design, board: &Board, zones: &[(&Zone, Box2I)], item: BoardRef, dirty: &mut BTreeSet<Kiid>) {
    let found = damages(design, board, item, dirty);
    let near: Vec<&(&Zone, Box2I)> = match found.iter().all(|damage| damage.bbox.is_valid()) {
        true => {
            let span = found.iter().fold(Box2I::default(), |mut span, damage| *span.merge(&damage.bbox));
            zones.iter().filter(|(_, bbox)| bbox.intersects(&span)).collect()
        }
        false => zones.iter().collect(),
    };
    for damage in found {
        let layers = copper_reach(damage.layers);
        if !layers.any() {
            continue;
        }
        for (zone, bbox) in &near {
            if zone.layers.and(layers).any() && bbox.intersects(&damage.bbox) {
                dirty.insert(zone.uuid);
            }
        }
    }
}

pub(super) fn mark_dirty(design: &Design, pickers: &[Picker], dirty: &mut BTreeSet<Kiid>) {
    let Some((_, board)) = &design.board else { return };
    let zones: Vec<(&Zone, Box2I)> = board.zones.iter().filter(|zone| !zone.is_rule_area).map(|zone| (zone, zone_bbox(zone))).collect();
    let after = |id: Kiid, at: Slot| design.locate_near(DocId::Board, id, at).map(|slot| design.board_ref(slot));
    for picker in pickers {
        if let Picker::Deleted { doc: DocId::Board, item: Held::Footprint(footprint), .. } | Picker::Changed { doc: DocId::Board, item: Held::Footprint(footprint), .. } = picker {
            design.held_pad_boxes(footprint, board.design.max_error);
        }
        match picker {
            Picker::New { doc: DocId::Board, id, slot, .. } => {
                if let Some(item) = after(*id, *slot) {
                    stale_zones(design, board, &zones, item, dirty);
                }
            }
            Picker::Deleted { doc: DocId::Board, item, .. } => stale_zones(design, board, &zones, item.board_ref().expect("a board picker holds a board item"), dirty),
            Picker::Changed { doc: DocId::Board, item: before, slot } => {
                stale_zones(design, board, &zones, before.board_ref().expect("a board picker holds a board item"), dirty);
                if let Some(item) = after(before.uuid(), *slot) {
                    stale_zones(design, board, &zones, item, dirty);
                }
            }
            _ => {}
        }
    }
}
