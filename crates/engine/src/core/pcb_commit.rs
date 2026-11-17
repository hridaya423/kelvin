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

/// The connected items of the board item at `slot`: a footprint's pads, a track or a via, a zone, or a shape. The
/// connectivity adds only those on copper.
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

/// Renames the connected items of `list` at index `from` and after by `delta`, so that each `ItemRef` names the same
/// item after an insert or a removal before it.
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

/// `BOARD::Add`: the item at `slot` is new, and `len` is the length of its list with it.
pub(super) fn inserted(data: &mut ConnectivityData, board: &Board, slot: Slot, len: usize) {
    if slot.index + 1 < len {
        shift(data, slot.list, slot.index, 1);
    }
    for item in connected(board, slot) {
        data.add(board, item);
    }
}

/// `BOARD::Remove`, before the item at `slot` leaves its list of length `len`.
pub(super) fn removing(data: &mut ConnectivityData, board: &Board, slot: Slot, len: usize) {
    for item in connected(board, slot) {
        data.remove(board, item);
    }
    if slot.index + 1 < len {
        shift(data, slot.list, slot.index + 1, -1);
    }
}

/// The first half of `CONNECTIVITY_DATA::Update` for the item at `slot`, before it changes: the old item leaves and
/// marks its net dirty, as `MarkItemNetAsDirty( boardItemCopy )` does.
pub(super) fn changing(data: &mut ConnectivityData, board: &Board, slot: Slot) {
    for item in connected(board, slot) {
        data.remove(board, item);
    }
}

/// The second half of `CONNECTIVITY_DATA::Update`, after the item at `slot` changed.
pub(super) fn changed(data: &mut ConnectivityData, board: &Board, slot: Slot) {
    for item in connected(board, slot) {
        data.add(board, item);
    }
}

/// The board item that holds a connected item, and its slot.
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

/// `CONNECTIVITY_DATA::RecalculateRatsnest( aCommit )` at the end of `BOARD_COMMIT::Push`. Net propagation stages each
/// item whose net it changes into the commit (`propagateConnections` calls `aCommit->Modify`): an item that `pickers`
/// already holds needs nothing more; another one gets a `Changed` picker with its net before.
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
