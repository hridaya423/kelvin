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
#[ignore = "release: loads corpus boards and replays edit scripts on two engines; subtle cache logic"]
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

fn block_at(text: &str, from: usize) -> (usize, usize) {
    let mut depth = 0i32;
    for (at, ch) in text[from..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return (from, from + at + 1);
                }
            }
            _ => {}
        }
    }
    panic!("unbalanced")
}

fn compare(label: &str, board: &crate::pcb::board::Board) -> (usize, usize) {
    let (first, shared) = old_map(board);
    let new: BoardItems = board_item_map(board);
    for (uuid, item) in &first {
        assert_eq!(new.get(uuid), Some(item), "{label}: get");
        assert!(new.contains_key(uuid), "{label}: contains");
        assert_eq!(new.sharing(uuid), shared.get(uuid).map_or(&[][..], Vec::as_slice), "{label}: sharing {uuid}");
    }
    assert_eq!(new.keys.len(), first.len(), "{label}: key count");
    assert_eq!(new.shared.len(), shared.len(), "{label}: shared count");
    for probe in [[0u8; 16], [0xFF; 16], [0x5A; 16]] {
        let id = Kiid(probe);
        assert_eq!(new.get(&id), first.get(&id), "{label}: absent id");
        assert_eq!(new.contains_key(&id), first.contains_key(&id));
        assert_eq!(new.sharing(&id), shared.get(&id).map_or(&[][..], Vec::as_slice));
    }
    (first.len(), shared.len())
}

#[test]
fn duplicate_uuids_in_a_board_file_answer_as_the_hash_maps_answered() {
    let demos = crate::test_ref::reference("kicad/demos");
    let path = demos.join("pic_programmer/pic_programmer.kicad_pcb");
    let text = std::fs::read_to_string(&path).unwrap();
    let plain = crate::pcb::parse_board(&text).unwrap();
    let base = compare("plain", &plain);

    let seg = text.find("(segment").expect("a track");
    let (a, b) = block_at(&text, seg);
    let mut dup_track = text.clone();
    dup_track.insert_str(b, &format!("\n{}", &text[a..b]));
    let board = crate::pcb::parse_board(&dup_track).unwrap();
    let with_track = compare("duplicate track", &board);

    let fp = text.find("(footprint").expect("a footprint");
    let (a, b) = block_at(&text, fp);
    let mut dup_fp = text.clone();
    dup_fp.insert_str(b, &format!("\n{}", &text[a..b]));
    let board = crate::pcb::parse_board(&dup_fp).unwrap();
    let with_fp = compare("duplicate footprint (every child id twice, across two footprints)", &board);

    let mut triple = text.clone();
    triple.insert_str(b, &format!("\n{}\n{}", &text[a..b], &text[a..b]));
    let board = crate::pcb::parse_board(&triple).unwrap();
    let with_three = compare("triplicate footprint", &board);
    assert!(with_track.1 > base.1 && with_fp.1 > with_track.1 && with_three.1 >= with_fp.1);
}

#[test]
#[ignore = "release: loads corpus boards and replays edit scripts on two engines; subtle cache logic"]
fn the_lazy_courtyard_session_equals_a_fresh_engine_after_every_kind_of_edit() {
    use serde_json::json;
    use super::pcb_tests::call;
    let path = crate::test_ref::reference("kicad/demos").join("pic_programmer/pic_programmer.kicad_pcb");
    enum Step {
        Edit(&'static str, serde_json::Value),
        Undo,
        Redo,
    }
    let probe = |engine: &mut super::Engine, ids: &[String]| -> Vec<serde_json::Value> {
        let mut out = Vec::new();
        for id in ids {
            for offset in [json!([0, 0]), json!([4_000_000, 0]), json!([0, -6_000_000])] {
                out.push(engine.query("pcb.courtyard_conflicts", &json!({ "items": [id], "offset": offset, "highlight_moved": true })).unwrap());
            }
        }
        out
    };
    let mut cached = super::Engine::open(&path).unwrap();
    let ids: Vec<String> = cached.design().pcb().footprints.iter().take(12).map(|footprint| footprint.uuid.to_string()).collect();
    let script = vec![
        Step::Edit("item.move", json!({ "ids": [ids[0]], "dx": 2_000_000, "dy": 1_000_000 })),
        Step::Edit("board_item.rotate", json!({ "ids": [ids[1]], "angle": 90 })),
        Step::Edit("board_item.flip", json!({ "ids": [ids[2]], "direction": "top_bottom" })),
        Step::Undo,
        Step::Redo,
        Step::Edit("item.delete", json!({ "ids": [ids[3]] })),
        Step::Undo,
        Step::Undo,
        Step::Redo,
        Step::Redo,
        Step::Edit("item.move", json!({ "ids": [ids[4]], "dx": -3_000_000, "dy": 0 })),
    ];
    probe(&mut cached, &ids);
    for upto in 0..script.len() {
        let mut fresh = super::Engine::open(&path).unwrap();
        for (k, step) in script.iter().enumerate() {
            for engine in if k == upto { vec![&mut cached, &mut fresh] } else if k < upto { vec![&mut fresh] } else { vec![] } {
                match step {
                    Step::Edit(name, args) => {
                        let _ = engine.apply_batch(&[call(name, args.clone())]);
                    }
                    Step::Undo => {
                        engine.undo();
                    }
                    Step::Redo => {
                        engine.redo();
                    }
                }
            }
        }
        let live: Vec<String> = cached.design().pcb().footprints.iter().take(12).map(|footprint| footprint.uuid.to_string()).collect();
        let usable: Vec<String> = ids.iter().filter(|id| live.contains(id)).cloned().collect();
        let (a, b) = (probe(&mut cached, &usable), probe(&mut fresh, &usable));
        assert_eq!(a, b, "after step {upto}");
    }
}
