// Port of KiCad 10.0.8 pcbnew/router/pns_kicad_iface.cpp (PNS_KICAD_IFACE::AddItem, createBoardItem, RemoveItem,
// UpdateItem, modifyBoardItem and Commit), as changes for the caller's transaction.

use std::collections::BTreeMap;

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::expr::item::ItemId as BoardId;
use crate::pcb::layer::{PcbLayerId, F_CU, UNDEFINED_LAYER};
use crate::pcb::padstack::{PostMachiningMode, UnconnectedLayerMode as PcbUnconnectedLayerMode};
use crate::pcb::track::{BoardTrack, Track, Via as PcbVia, ViaType as PcbViaType};
use crate::router::pns_item::{ItemRef, ARC_T, MK_LOCKED, SEGMENT_T, SOLID_T, VIA_T};
use crate::router::pns_via::{PadDrillPostMachiningMode, UnconnectedLayerMode, Via, ViaType};

use super::{net_code, KicadIface};

/// One change of a router commit, in the order `BOARD_COMMIT` stages it.
#[derive(Clone, Debug, PartialEq)]
pub enum BoardChange {
    /// `createBoardItem` and `m_commit->Add`. `group` is the group or generator that the item joins.
    Add { item: BoardTrack, group: Option<Kiid> },
    /// `m_commit->Remove( parent )`.
    Remove(Kiid),
    /// `modifyBoardItem`: the board item with the router item's geometry.
    Modify(BoardTrack),
    /// The footprint move of `Commit` from the pad offsets of a component drag.
    MoveFootprint { uuid: Kiid, position: V2 },
}

/// `m_commit`, `m_fpOffsets`, `m_itemGroups` and `m_replacementMap` between two `Commit` calls.
#[derive(Default)]
pub struct BoardChanges {
    pending: Vec<BoardChange>,
    fp_offsets: BTreeMap<Kiid, (Option<V2>, Option<V2>)>,
    pub(super) committed: Vec<Vec<BoardChange>>,
}

fn board_via_type(via_type: ViaType) -> PcbViaType {
    match via_type {
        ViaType::Blind => PcbViaType::Blind,
        ViaType::Buried => PcbViaType::Buried,
        ViaType::Microvia => PcbViaType::Micro,
        ViaType::Through | ViaType::NotDefined => PcbViaType::Through,
    }
}

fn board_unconnected_layer_mode(mode: UnconnectedLayerMode) -> PcbUnconnectedLayerMode {
    match mode {
        UnconnectedLayerMode::KeepAll => PcbUnconnectedLayerMode::KeepAll,
        UnconnectedLayerMode::StartEndOnly => PcbUnconnectedLayerMode::StartEndOnly,
        UnconnectedLayerMode::RemoveAll => PcbUnconnectedLayerMode::RemoveAll,
        UnconnectedLayerMode::RemoveExceptStartAndEnd => PcbUnconnectedLayerMode::RemoveExceptStartAndEnd,
    }
}

fn board_post_machining(mode: Option<PadDrillPostMachiningMode>) -> Option<PostMachiningMode> {
    match mode {
        Some(PadDrillPostMachiningMode::Counterbore) => Some(PostMachiningMode::Counterbore),
        Some(PadDrillPostMachiningMode::Countersink) => Some(PostMachiningMode::Countersink),
        _ => None,
    }
}

impl KicadIface<'_> {
    fn board_layer_id(&self, pns_layer: i32) -> PcbLayerId {
        PcbLayerId(super::board_layer_from_pns(self.copper_layer_count(), pns_layer))
    }

    /// The group or generator of a board item, `GetParentGroup`.
    fn parent_group(&self, uuid: Kiid) -> Option<Kiid> {
        let groups = self.board.groups.iter().map(|g| (g.uuid, &g.members));
        let generators = self.board.generators.iter().map(|g| (g.uuid, &g.members));
        groups.chain(generators).find(|(_, members)| members.contains(&uuid)).map(|(group, _)| group)
    }

    fn board_track(&self, uuid: Kiid) -> Option<&BoardTrack> {
        match self.board_id(uuid)? {
            BoardId::Track(index) => self.board.tracks.get(index as usize),
            _ => None,
        }
    }

    /// The via fields that `createBoardItem` and `modifyBoardItem` set from a router via.
    fn apply_via(&self, board_via: &mut PcbVia, via: &Via) {
        board_via.pos = via.pos;
        let size = via.diameter(0);
        board_via.padstack.copper_layer_mut(F_CU).shape.size = V2::new(size, size);
        board_via.padstack.drill.size = V2::new(via.drill, via.drill);
        board_via.via_type = board_via_type(via.via_type);
        board_via.padstack.unconnected_layer_mode = board_unconnected_layer_mode(via.unconnected_layer_mode);
        board_via.is_free = via.is_free;
        board_via.padstack.drill.start = self.board_layer_id(via.base.layers.start());
        board_via.padstack.drill.end = self.board_layer_id(via.base.layers.end());
        board_via.sanitize_layers(self.copper_layer_count());

        let hole = via.hole_layers;
        if hole.start() >= 0 && hole.end() >= 0 {
            board_via.padstack.drill.start = self.board_layer_id(hole.start());
            board_via.padstack.drill.end = self.board_layer_id(hole.end());
        }

        board_via.padstack.front_post_machining.mode = board_post_machining(via.primary_post_machining);
        let secondary = &mut board_via.padstack.secondary_drill;
        let drill = via.secondary_drill.unwrap_or(0);
        secondary.size = V2::new(drill, drill);
        match via.secondary_hole_layers {
            Some(layers) => {
                secondary.start = self.board_layer_id(layers.start());
                secondary.end = self.board_layer_id(layers.end());
            }
            None => {
                secondary.start = UNDEFINED_LAYER;
                secondary.end = UNDEFINED_LAYER;
            }
        }
    }

    /// `createBoardItem`: the new board item, or `None` for a pad, whose offset goes to the footprint move.
    fn create_board_item(&self, item: ItemRef<'_>) -> Option<BoardTrack> {
        let net = if item.net().is_null() { 0 } else { net_code(item.net()).max(0) };
        let source = item.base().source_item;
        let source_track = source.and_then(|s| match self.board_track(s.uuid) {
            Some(BoardTrack::Track(track)) => Some(track),
            _ => None,
        });

        let mut new_item = match item.kind() {
            ARC_T => {
                let arc = item.as_arc().expect("an arc item is an arc");
                let shape = &arc.arc;
                BoardTrack::Track(Track {
                    start: shape.p0(),
                    mid: Some(shape.arc_mid()),
                    end: shape.p1(),
                    width: arc.width(),
                    layer: self.board_layer_id(item.layers().start()),
                    has_solder_mask: source_track.is_some_and(|t| t.has_solder_mask),
                    local_solder_mask_margin: source_track.and_then(|t| t.local_solder_mask_margin),
                    net,
                    locked: false,
                    uuid: Kiid::random(),
                })
            }
            SEGMENT_T => {
                let segment = item.as_segment().expect("a segment item is a segment");
                let seg = segment.seg();
                BoardTrack::Track(Track {
                    start: seg.a,
                    mid: None,
                    end: seg.b,
                    width: segment.width(),
                    layer: self.board_layer_id(item.layers().start()),
                    has_solder_mask: source_track.is_some_and(|t| t.has_solder_mask),
                    local_solder_mask_margin: source_track.and_then(|t| t.local_solder_mask_margin),
                    net,
                    locked: false,
                    uuid: Kiid::random(),
                })
            }
            VIA_T => {
                let via = item.as_via().expect("a via item is a via");
                let mut board_via = PcbVia::new();
                board_via.net = net;
                self.apply_via(&mut board_via, via);
                if let Some(BoardTrack::Via(source_via)) = source.and_then(|s| self.board_track(s.uuid)) {
                    board_via.padstack.front_mask = source_via.padstack.front_mask;
                    board_via.padstack.back_mask = source_via.padstack.back_mask;
                }
                BoardTrack::Via(board_via)
            }
            SOLID_T => {
                let solid = item.as_solid().expect("a solid item is a solid");
                if let Some(pad) = item.parent() {
                    self.changes.borrow_mut().fp_offsets.entry(pad.uuid).or_default().1 = Some(solid.pos);
                }
                return None;
            }
            _ => return None,
        };

        if item.base().marker & MK_LOCKED != 0 {
            match &mut new_item {
                BoardTrack::Track(track) => track.locked = true,
                BoardTrack::Via(via) => via.locked = true,
            }
        }

        Some(new_item)
    }

    /// `PNS_KICAD_IFACE::AddItem`.
    pub(super) fn record_add(&self, item: ItemRef<'_>) {
        let Some(new_item) = self.create_board_item(item) else { return };
        let group = item.base().source_item.and_then(|source| self.parent_group(source.uuid));
        self.changes.borrow_mut().pending.push(BoardChange::Add { item: new_item, group });
    }

    /// `PNS_KICAD_IFACE::RemoveItem`.
    pub(super) fn record_remove(&self, item: ItemRef<'_>) {
        let Some(parent) = item.parent() else { return };
        if item.kind() == SOLID_T && matches!(self.board_id(parent.uuid), Some(BoardId::Pad { .. })) {
            let pos = item.as_solid().expect("a solid item is a solid").pos;
            self.changes.borrow_mut().fp_offsets.entry(parent.uuid).or_default().0 = Some(pos);
            return;
        }
        self.changes.borrow_mut().pending.push(BoardChange::Remove(parent.uuid));
    }

    /// `PNS_KICAD_IFACE::UpdateItem`, which is `modifyBoardItem`.
    pub(super) fn record_update(&self, item: ItemRef<'_>) {
        let Some(parent) = item.parent() else { return };
        let modified = match item.kind() {
            ARC_T => {
                let Some(BoardTrack::Track(track)) = self.board_track(parent.uuid) else { return };
                let arc = item.as_arc().expect("an arc item is an arc");
                BoardTrack::Track(Track { start: arc.arc.p0(), end: arc.arc.p1(), mid: Some(arc.arc.arc_mid()), width: arc.width(), ..track.clone() })
            }
            SEGMENT_T => {
                let Some(BoardTrack::Track(track)) = self.board_track(parent.uuid) else { return };
                let segment = item.as_segment().expect("a segment item is a segment");
                BoardTrack::Track(Track { start: segment.seg().a, end: segment.seg().b, width: segment.width(), ..track.clone() })
            }
            VIA_T => {
                let Some(BoardTrack::Via(board_via)) = self.board_track(parent.uuid) else { return };
                let via = item.as_via().expect("a via item is a via");
                let mut board_via = board_via.clone();
                board_via.net = if via.base.net.is_null() { -1 } else { net_code(via.base.net) };
                self.apply_via(&mut board_via, via);
                BoardTrack::Via(board_via)
            }
            SOLID_T => {
                if let Some(BoardId::Pad { footprint, pad }) = self.board_id(parent.uuid) {
                    let pad_pos = self.board.footprints[footprint as usize].pads[pad as usize].pos;
                    let solid = item.as_solid().expect("a solid item is a solid");
                    let entry = &mut self.changes.borrow_mut().fp_offsets;
                    *entry.entry(parent.uuid).or_default() = (Some(pad_pos), Some(solid.pos));
                }
                return;
            }
            _ => return,
        };
        self.changes.borrow_mut().pending.push(BoardChange::Modify(modified));
    }

    /// `PNS_KICAD_IFACE::Commit`: the footprint moves of the pad offsets first, then the staged changes.
    pub(super) fn record_commit(&self) {
        let mut changes = self.changes.borrow_mut();
        let mut moves = Vec::new();
        let mut processed = Vec::new();
        for (pad_uuid, (old, new)) in std::mem::take(&mut changes.fp_offsets) {
            let Some(BoardId::Pad { footprint, .. }) = self.board_id(pad_uuid) else { continue };
            let footprint = &self.board.footprints[footprint as usize];
            if processed.contains(&footprint.uuid) {
                continue;
            }
            processed.push(footprint.uuid);
            let offset = new.unwrap_or_default() - old.unwrap_or_default();
            moves.push(BoardChange::MoveFootprint { uuid: footprint.uuid, position: footprint.pos + offset });
        }
        let mut commit = moves;
        commit.append(&mut changes.pending);
        changes.committed.push(commit);
    }
}
