// Port of KiCad 10.0.8 pcbnew/pad.cpp, pcbnew/footprint.h, pcbnew/footprint.cpp (BuildNetTieCache,
// MapPadNumbersToNetTieGroups), pcbnew/zone.h, pcbnew/pcb_track.h, pcbnew/pcb_shape.cpp and include/board_item.h:
// the item getters that DRC_ENGINE::EvalRules reads.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::libeval::drc_rule::ZoneConnection;
use crate::properties::ItemRef;

use super::super::board::Board;
use super::super::expr::item::ItemId;
use super::super::expr::ExprBoard;
use super::super::footprint::Footprint;
use super::super::item::Drawing;
use super::super::layer::{PcbLayerId, F_CU};
use super::super::pad::Pad;
use super::super::track::ViaType;
use super::super::zone::{TeardropType, Zone, ZoneConnection as ZoneZoneConnection};

/// The pad's net codes and those of the pads it may short, by item: `FOOTPRINT::m_netTieCache`.
pub type NetTieCache = HashMap<ItemId, BTreeSet<i32>>;

/// The footprint and the pad of a pad item.
pub fn pad_of(board: &Board, item: ItemId) -> Option<(&Footprint, &Pad)> {
    match item {
        ItemId::Pad { footprint, pad } => {
            let fp = &board.footprints[footprint as usize];
            Some((fp, &fp.pads[pad as usize]))
        }
        _ => None,
    }
}

pub fn zone_of(board: &Board, item: ItemId) -> Option<&Zone> {
    match item.view(board) {
        ItemRef::Zone(zone) => Some(zone),
        _ => None,
    }
}

/// `BOARD_ITEM::IsConnected`.
pub fn is_connected(board: &Board, item: ItemId) -> bool {
    match item.view(board) {
        ItemRef::Pad(_) | ItemRef::Track(_) | ItemRef::Via(_) => true,
        ItemRef::PcbShape(_) => item.parent_footprint().is_none() && item.layer(board).is_copper(),
        ItemRef::Zone(zone) => !zone.is_rule_area,
        _ => false,
    }
}

/// `BOARD_ITEM::IsOnCopperLayer` with the overrides of `PAD`, `PCB_TRACK`, `ZONE`, `PCB_GROUP` and `PCB_GENERATOR`.
pub fn is_on_copper_layer(board: &Board, item: ItemId) -> bool {
    match item.view(board) {
        ItemRef::Pad(pad) => pad.is_on_copper_layer(),
        ItemRef::Track(_) | ItemRef::Via(_) => true,
        ItemRef::Zone(zone) => zone.is_on_copper_layer(),
        ItemRef::PcbGroup(_) | ItemRef::TuningPattern(_) => false,
        _ => item.layer(board).is_copper(),
    }
}

/// `isKeepoutZone` of drc_engine.cpp: a rule area with a keepout flag. The flag test of `aCheckFlags` repeats
/// `ZONE::HasKeepoutParametersSet`, so both forms give the same result.
pub fn is_keepout_zone(board: &Board, item: ItemId) -> bool {
    zone_of(board, item).is_some_and(|zone| {
        zone.is_rule_area
            && (zone.do_not_allow_tracks
                || zone.do_not_allow_vias
                || zone.do_not_allow_pads
                || zone.do_not_allow_footprints
                || zone.do_not_allow_zone_fills)
    })
}

/// `BOARD_ITEM::HasDrilledHole`: a round pad hole or a via that is not a micro-via.
pub fn has_drilled_hole(board: &Board, item: ItemId) -> bool {
    match item.view(board) {
        ItemRef::Pad(pad) => {
            let size = pad.padstack.drill.size;
            size.x > 0 && size.y > 0 && size.x == size.y
        }
        ItemRef::Via(via) => via.via_type != ViaType::Micro,
        _ => false,
    }
}

/// `BOARD_ITEM::HasHole`: a pad with a drill in both directions, or a via.
pub fn has_hole(board: &Board, item: ItemId) -> bool {
    match item.view(board) {
        ItemRef::Pad(pad) => pad.padstack.drill.size.x > 0 && pad.padstack.drill.size.y > 0,
        ItemRef::Via(_) => true,
        _ => false,
    }
}

/// `ZONE::IsTeardropArea`.
pub fn is_teardrop_area(board: &Board, item: ItemId) -> bool {
    zone_of(board, item).is_some_and(|zone| zone.teardrop_type != TeardropType::None)
}

/// `FOOTPRINT::GetLocalClearance( aSource )`.
fn footprint_local_clearance(fp: &Footprint) -> Option<(i32, String)> {
    fp.clearance.map(|clearance| (clearance, format!("footprint {}", fp.reference())))
}

/// `BOARD_CONNECTED_ITEM::GetClearanceOverrides` with the override of `PAD`.
pub fn clearance_overrides(board: &Board, item: ItemId) -> Option<(i32, String)> {
    let (fp, pad) = pad_of(board, item)?;
    match pad.padstack.copper_layer(F_CU).clearance {
        Some(clearance) => Some((clearance, "pad".to_string())),
        None => footprint_local_clearance(fp),
    }
}

/// `BOARD_CONNECTED_ITEM::GetLocalClearance( aSource )` with the overrides of `PAD` and `ZONE`.
pub fn local_clearance(board: &Board, item: ItemId) -> Option<(i32, String)> {
    if let Some((_, pad)) = pad_of(board, item) {
        return pad.padstack.copper_layer(F_CU).clearance.map(|clearance| (clearance, "pad".to_string()));
    }
    match zone_of(board, item) {
        Some(zone) if !zone.is_rule_area => Some((zone.clearance, "zone".to_string())),
        _ => None,
    }
}

/// The `ZONE_CONNECTION` of a file value: -1 inherited, then none, thermal, full, THT thermal.
pub fn zone_connection_of(value: i32) -> ZoneConnection {
    match value {
        0 => ZoneConnection::None,
        1 => ZoneConnection::Thermal,
        2 => ZoneConnection::Full,
        3 => ZoneConnection::ThtThermal,
        _ => ZoneConnection::Inherited,
    }
}

/// `ZONE::GetPadConnection`.
pub fn zone_pad_connection(zone: &Zone) -> ZoneConnection {
    match zone.pad_connection {
        ZoneZoneConnection::Inherited => ZoneConnection::Inherited,
        ZoneZoneConnection::None => ZoneConnection::None,
        ZoneZoneConnection::Thermal => ZoneConnection::Thermal,
        ZoneZoneConnection::Full => ZoneConnection::Full,
        ZoneZoneConnection::ThtThermal => ZoneConnection::ThtThermal,
    }
}

/// `PAD::GetLocalZoneConnection`.
pub fn pad_local_zone_connection(pad: &Pad) -> ZoneConnection {
    zone_connection_of(pad.padstack.copper_layer(F_CU).zone_connection.unwrap_or(-1))
}

/// `GetLocalSolderMaskMargin` of a pad, a `PCB_SHAPE` or a `PCB_TRACK`.
pub fn local_solder_mask_margin(board: &Board, item: ItemId) -> Option<i32> {
    match item.view(board) {
        ItemRef::Pad(pad) => pad.padstack.solder_mask_margin,
        ItemRef::PcbShape(shape) => shape.local_solder_mask_margin,
        ItemRef::Track(track) => track.local_solder_mask_margin,
        _ => None,
    }
}

/// `FOOTPRINT::MapPadNumbersToNetTieGroups`. The group text splits at `,`, and `\` escapes the next character; KiCad
/// tests the low byte of each character.
pub fn map_pad_numbers_to_net_tie_groups(fp: &Footprint) -> BTreeMap<String, i32> {
    let mut map: BTreeMap<String, i32> = fp.pads.iter().map(|pad| (pad.number.clone(), -1)).collect();
    let mut process = |pad: &str, group: i32| {
        let pad = pad.trim_matches(|c: char| c == ' ' || ('\t'..='\r').contains(&c));
        if !pad.is_empty() {
            map.insert(pad.to_string(), group);
        }
    };
    for (index, group) in fp.net_tie_pad_groups.iter().enumerate() {
        let mut escaped = false;
        let mut pad = String::new();
        for ch in group.chars() {
            if escaped {
                escaped = false;
                pad.push(ch);
                continue;
            }
            match ch as u32 & 0xFF {
                0x5C => escaped = true,
                0x2C => {
                    process(&pad, index as i32);
                    pad.clear();
                }
                _ => pad.push(ch),
            }
        }
        process(&pad, index as i32);
    }
    map
}

/// `FOOTPRINT::BuildNetTieCache`.
pub fn build_net_tie_cache(board: &ExprBoard, index: u32) -> NetTieCache {
    let fp = &board.board.footprints[index as usize];
    let mut cache = NetTieCache::new();
    let map = map_pad_numbers_to_net_tie_groups(fp);
    let mut layer_shapes: BTreeMap<PcbLayerId, Vec<ItemId>> = BTreeMap::new();
    for (drawing, item) in fp.drawings.iter().enumerate() {
        if !matches!(item, Drawing::Shape(_)) {
            continue;
        }
        let shape = ItemId::FpDrawing { footprint: index, drawing: drawing as u32 };
        for layer in shape.layer_set(board.board).seq() {
            if layer.is_copper() && board.board.enabled_layers.contains(layer) {
                layer_shapes.entry(layer).or_default().push(shape);
            }
        }
    }
    let group = |pad: &Pad| map.get(&pad.number).copied().filter(|&group| group >= 0);
    for (ii, pad) in fp.pads.iter().enumerate() {
        let Some(pad_group) = group(pad) else { continue };
        let pad_item = ItemId::Pad { footprint: index, pad: ii as u32 };
        let mut has_net_tie = false;
        for (jj, other) in fp.pads.iter().enumerate() {
            if jj == ii || group(other) != Some(pad_group) {
                continue;
            }
            let other_item = ItemId::Pad { footprint: index, pad: jj as u32 };
            cache.entry(pad_item).or_default().extend([pad.net, other.net]);
            cache.entry(other_item).or_default().extend([other.net, pad.net]);
            has_net_tie = true;
        }
        if !has_net_tie {
            continue;
        }
        for (&layer, shapes) in &layer_shapes {
            let pad_shape = board.effective_shape(pad_item, layer);
            for &shape in shapes {
                let other_shape = board.effective_shape(shape, layer);
                if pad_shape.as_ref().collide(&other_shape.as_ref(), 0, None, None) {
                    let nets = cache.get(&pad_item).cloned().unwrap_or_default();
                    cache.entry(shape).or_default().extend(nets);
                }
            }
        }
    }
    cache
}

impl ExprBoard<'_> {
    /// `FOOTPRINT::GetNetTieCache`, built on first use as `DRC_CACHE_GENERATOR` builds it before the tests.
    pub fn net_tie_cache(&self, footprint: usize) -> &NetTieCache {
        self.net_ties[footprint].get_or_init(|| build_net_tie_cache(self, footprint as u32))
    }
}
