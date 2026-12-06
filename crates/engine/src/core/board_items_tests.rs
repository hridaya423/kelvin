use std::collections::HashMap;

use super::{BoardItems, board_item_map};
use crate::kiid::Kiid;
use crate::pcb::expr::item::{ItemId, all_items};

fn old_map(board: &crate::pcb::board::Board) -> (HashMap<Kiid, ItemId>, HashMap<Kiid, Vec<ItemId>>) {
    use std::collections::hash_map::Entry;
    let mut first = HashMap::new();
    let mut shared: HashMap<Kiid, Vec<ItemId>> = HashMap::new();
    for item in all_items(board) {
        match first.entry(item.uuid(board)) {
            Entry::Vacant(slot) => {
                slot.insert(item);
            }
            Entry::Occupied(slot) => shared.entry(*slot.key()).or_insert_with(|| vec![*slot.get()]).push(item),
        }
    }
    (first, shared)
}

fn same(board: &crate::pcb::board::Board) -> (usize, usize) {
    let (first, shared) = old_map(board);
    let new: BoardItems = board_item_map(board);
    for (uuid, item) in &first {
        assert_eq!(new.get(uuid), Some(item));
        assert!(new.contains_key(uuid));
        assert_eq!(new.sharing(uuid), shared.get(uuid).map_or(&[][..], Vec::as_slice));
    }
    assert_eq!(new.keys.len(), first.len());
    assert_eq!(new.shared.len(), shared.len());
    assert_eq!(new.get(&Kiid([0xAB; 16])), None);
    (first.len(), shared.len())
}

#[test]
fn the_sorted_item_table_answers_what_the_hash_maps_answered_on_the_corpus() {
    let demos = crate::test_ref::reference("kicad/demos");
    let mut counts = Vec::new();
    for relative in ["video/video.kicad_pcb", "pic_programmer/pic_programmer.kicad_pcb", "jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pcb"] {
        let path = demos.join(relative);
        let board = crate::pcb::parse_board(&std::fs::read_to_string(&path).unwrap()).unwrap();
        counts.push((relative, same(&board)));
    }
    assert_eq!(counts.len(), 3);
    eprintln!("board items compared: {counts:?}");
}
