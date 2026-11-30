// Port of KiCad 10.0.8 pcbnew/board_commit.cpp: the connectivity part of BOARD_COMMIT::Push, with the connectivity
// calls of BOARD::Add and BOARD::Remove.

use crate::pcb::board::Board;
use crate::pcb::board_connected_item::ItemRef;
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::item::Drawing;
use crate::pcb::track::BoardTrack;

use super::commit::Picker;
use super::design::{Design, DocId, Item, List, Slot};
use super::pcb_item::BoardItem;

fn connected(board: &Board, slot: Slot) -> Vec<ItemRef> {
    let index = slot.index as u32;
    match slot.list {
        List::Footprints => (0..board.footprints[slot.index].pads.len() as u32).map(|pad| ItemRef::Pad { footprint: index, pad }).collect(),
        List::Tracks => vec![ItemRef::Track(index)],
        List::Zones => vec![ItemRef::Zone(index)],
        List::Drawings if matches!(board.drawings[slot.index], Drawing::Shape(_)) => vec![ItemRef::Shape(index)],
        _ => Vec::new(),
    }
}

fn shift(data: &mut ConnectivityData, list: List, from: usize, delta: i32) {
    if !matches!(list, List::Footprints | List::Tracks | List::Zones | List::Drawings) {
        return;
    }
    let from = from as u32;
    let step = |index: u32| if index >= from { index.wrapping_add_signed(delta) } else { index };
    let moved = |item: ItemRef| match (list, item) {
        (List::Footprints, ItemRef::Pad { footprint, pad }) => ItemRef::Pad { footprint: step(footprint), pad },
        (List::Tracks, ItemRef::Track(index)) => ItemRef::Track(step(index)),
        (List::Zones, ItemRef::Zone(index)) => ItemRef::Zone(step(index)),
        (List::Drawings, ItemRef::Shape(index)) => ItemRef::Shape(step(index)),
        _ => item,
    };
    for item in &mut data.algo.list.items {
        item.parent = moved(item.parent);
    }
    data.algo.item_map = std::mem::take(&mut data.algo.item_map).into_iter().map(|(item, ids)| (moved(item), ids)).collect();
}

pub(super) fn inserted(data: &mut ConnectivityData, board: &Board, slot: Slot, len: usize) {
    if slot.index + 1 < len {
        shift(data, slot.list, slot.index, 1);
    }
    add_connected(data, board, slot);
}

fn add_connected(data: &mut ConnectivityData, board: &Board, slot: Slot) {
    let items = connected(board, slot);
    if slot.list == List::Footprints {
        data.add_footprint_pads(board, &items);
    } else {
        for item in items {
            data.add(board, item);
        }
    }
}

pub(super) fn removing(data: &mut ConnectivityData, board: &Board, slot: Slot, len: usize) {
    for item in connected(board, slot) {
        data.remove(board, item);
    }
    if slot.index + 1 < len {
        shift(data, slot.list, slot.index + 1, -1);
    }
}

pub(super) fn changing(data: &mut ConnectivityData, board: &Board, slot: Slot) {
    for item in connected(board, slot) {
        data.remove(board, item);
    }
}

pub(super) fn changed(data: &mut ConnectivityData, board: &Board, slot: Slot) {
    add_connected(data, board, slot);
}

fn holder(item: ItemRef) -> Slot {
    match item {
        ItemRef::Pad { footprint, .. } => Slot { list: List::Footprints, index: footprint as usize },
        ItemRef::Track(index) => Slot { list: List::Tracks, index: index as usize },
        ItemRef::Zone(index) => Slot { list: List::Zones, index: index as usize },
        ItemRef::Shape(index) => Slot { list: List::Drawings, index: index as usize },
    }
}

fn set_net(item: &mut BoardItem, at: ItemRef, net: i32) {
    match (item, at) {
        (BoardItem::Footprint(footprint), ItemRef::Pad { pad, .. }) => footprint.pads[pad as usize].net = net,
        (BoardItem::Track(BoardTrack::Track(track)), _) => track.net = net,
        (BoardItem::Track(BoardTrack::Via(via)), _) => via.net = net,
        (BoardItem::Zone(zone), _) => zone.net = net,
        (BoardItem::Drawing(Drawing::Shape(shape)), _) => shape.net = net,
        (item, at) => panic!("{at:?} names no connected item in {}", item.as_ref().kind()),
    }
}

pub(super) fn recalculate(design: &mut Design, pickers: &mut Vec<Picker>) {
    if !pickers.iter().any(|picker| picker.doc() == Some(DocId::Board)) {
        return;
    }
    let Some(changes) = design.recalculate_board() else { return };
    for (at, net) in changes {
        let slot = holder(at);
        let Item::Board(mut item) = design.get(DocId::Board, slot) else { unreachable!("a board slot holds a board item") };
        let id = item.as_ref().uuid();
        let captured = pickers.iter().rev().find(|picker| picker.target() == Some((DocId::Board, id)));
        if matches!(captured, Some(Picker::New { .. } | Picker::Changed { .. })) {
            continue;
        }
        set_net(&mut item, at, net);
        pickers.push(Picker::Changed { doc: DocId::Board, slot, item: Item::Board(item) });
    }
}
