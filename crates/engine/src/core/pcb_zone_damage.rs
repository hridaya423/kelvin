// Port of KiCad 10.0.8 pcbnew/board_commit.cpp (BOARD_COMMIT::propagateDamage: the zones that a changed item makes stale)
// and of the dirty set of pcbnew/tools/zone_filler_tool.h (ZONE_FILLER_TOOL::DirtyZone, read by ZoneFillDirty).

use std::collections::BTreeSet;

use super::commit::Picker;
use super::design::{Design, DocId, Item};
use super::pcb_item::BoardItem;
use crate::geom::box2::Box2I;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::item_bbox::{drawing_bbox, footprint_bbox, pad_bbox, track_bbox};
use crate::pcb::layer::{EDGE_CUTS, Lset, MARGIN};
use crate::pcb::track::BoardTrack;
use crate::pcb::zone::Zone;

struct Damage {
    bbox: Box2I,
    layers: Lset,
}

pub(super) const FILL_COMMANDS: &[&str] = &["zone.fill", "zone.fill_selected", "zone.fill_dirty", "zone.unfill"];

fn damages(board: &Board, item: &BoardItem, zones: &mut BTreeSet<Kiid>) -> Vec<Damage> {
    let max_error = board.design.max_error;
    let mut list = Vec::new();
    match item {
        BoardItem::Footprint(footprint) => {
            if let Some(bbox) = footprint_bbox(board, footprint, true) {
                list.push(Damage { bbox, layers: Lset::of(&[footprint.layer]) });
            }
            list.extend(footprint.pads.iter().map(|pad| Damage { bbox: pad_bbox(pad, max_error), layers: pad.padstack.layer_set }));
            list.extend(footprint.drawings.iter().filter_map(|drawing| drawing_bbox(board, Some(footprint), drawing).map(|bbox| Damage { bbox, layers: Lset::of(&[drawing.layer()]) })));
            for zone in &footprint.zones {
                zones.insert(zone.uuid);
                list.push(Damage { bbox: zone_bbox(zone), layers: zone.layers });
            }
        }
        BoardItem::Drawing(drawing) => {
            if let Some(bbox) = drawing_bbox(board, None, drawing) {
                list.push(Damage { bbox, layers: Lset::of(&[drawing.layer()]) });
            }
        }
        BoardItem::Track(track) => {
            let layers = match track {
                BoardTrack::Track(track) => Lset::of(&[track.layer]),
                BoardTrack::Via(via) => via.layer_set(board.copper_layer_count, false, false),
            };
            list.push(Damage { bbox: track_bbox(board, track), layers });
        }
        BoardItem::Zone(zone) => {
            zones.insert(zone.uuid);
            list.push(Damage { bbox: zone_bbox(zone), layers: zone.layers });
        }
        BoardItem::Point(_) | BoardItem::Group(_) | BoardItem::Generator(_) => {}
    }
    list
}

fn stale_zones(board: &Board, zones: &[(&Zone, Box2I)], item: &BoardItem, dirty: &mut BTreeSet<Kiid>) {
    for damage in damages(board, item, dirty) {
        let layers = if damage.layers.contains(EDGE_CUTS) || damage.layers.contains(MARGIN) { Lset::all_cu() } else { damage.layers.copper_only() };
        if !layers.any() {
            continue;
        }
        for (zone, bbox) in zones {
            if zone.layers.and(layers).any() && bbox.intersects(&damage.bbox) {
                dirty.insert(zone.uuid);
            }
        }
    }
}

pub(super) fn mark_dirty(design: &Design, pickers: &[Picker], dirty: &mut BTreeSet<Kiid>) {
    let Some((_, board)) = &design.board else { return };
    let zones: Vec<(&Zone, Box2I)> = board.zones.iter().filter(|zone| !zone.is_rule_area).map(|zone| (zone, zone_bbox(zone))).collect();
    let after = |id: Kiid| match design.locate(DocId::Board, id).map(|slot| design.get(DocId::Board, slot)) {
        Some(Item::Board(item)) => Some(item),
        _ => None,
    };
    for picker in pickers {
        match picker {
            Picker::New { doc: DocId::Board, id, .. } => {
                if let Some(item) = after(*id) {
                    stale_zones(board, &zones, &item, dirty);
                }
            }
            Picker::Deleted { doc: DocId::Board, item: Item::Board(item), .. } => stale_zones(board, &zones, item, dirty),
            Picker::Changed { doc: DocId::Board, item: Item::Board(before), .. } => {
                stale_zones(board, &zones, before, dirty);
                if let Some(item) = after(before.as_ref().uuid()) {
                    stale_zones(board, &zones, &item, dirty);
                }
            }
            _ => {}
        }
    }
}
