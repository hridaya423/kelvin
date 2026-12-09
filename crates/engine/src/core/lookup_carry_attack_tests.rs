use serde_json::{Value, json};

use super::pcb_snap::{SnapIndex, snap_index};
use super::pcb_tests::call;
use super::{Engine, board_item_map};
use crate::kiid::Kiid;

fn demo(name: &str) -> Engine {
    static COPIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let from = crate::test_ref::reference(&format!("kicad/demos/{name}"));
    let dir = std::env::temp_dir().join(format!("kelvin-carry-attack-{}-{}", std::process::id(), COPIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(&from).unwrap().flatten() {
        if entry.path().is_file() {
            let to = dir.join(entry.file_name());
            std::fs::copy(entry.path(), &to).unwrap();
            let mut permissions = std::fs::metadata(&to).unwrap().permissions();
            permissions.set_readonly(false);
            std::fs::set_permissions(&to, permissions).unwrap();
        }
    }
    let project = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "kicad_pro")).unwrap();
    Engine::open(&project).unwrap()
}

fn text_of(engine: &Engine, id: Kiid) -> String {
    engine.query("item", &json!({ "id": id.to_string() })).unwrap()["text"].as_str().unwrap().to_string()
}

fn replace_footprint(engine: &mut Engine, id: Kiid, text: String) {
    engine.apply_batch(&[call("item.replace", json!({ "id": id.to_string(), "text": text }))]).unwrap();
}

fn with_new_pad_uuids(engine: &Engine, footprint: Kiid) -> String {
    let mut text = text_of(engine, footprint);
    let pads: Vec<Kiid> = engine.design().pcb().footprints.iter().find(|f| f.uuid == footprint).unwrap().pads.iter().map(|p| p.uuid).collect();
    for (n, pad) in pads.iter().enumerate() {
        text = text.replace(&pad.to_string(), &format!("00000000-0000-4000-8000-{:012x}", n + 1));
    }
    text
}

fn with_two_pad_uuids_swapped(engine: &Engine, footprint: Kiid) -> String {
    let text = text_of(engine, footprint);
    let pads = &engine.design().pcb().footprints.iter().find(|f| f.uuid == footprint).unwrap().pads;
    let (a, b) = (pads[0].uuid.to_string(), pads[1].uuid.to_string());
    text.replace(&a, "@@A@@").replace(&b, &a).replace("@@A@@", &b)
}

fn busiest(engine: &Engine) -> Kiid {
    engine.design().pcb().footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid
}

#[test]
fn item_replace_that_gives_pads_new_uuids_then_a_snap() {
    let mut engine = demo("pic_programmer");
    let id = busiest(&engine);
    let _warm = (engine.board_items(), snap_index(&engine));
    let text = with_new_pad_uuids(&engine, id);
    replace_footprint(&mut engine, id, text);
    let _ = snap_index(&engine);
    check(&engine, "after the snap");
}

#[test]
fn item_replace_that_swaps_two_pad_uuids_then_a_snap() {
    let mut engine = demo("pic_programmer");
    let id = busiest(&engine);
    let _warm = (engine.board_items(), snap_index(&engine));
    let text = with_two_pad_uuids_swapped(&engine, id);
    replace_footprint(&mut engine, id, text);
    let _ = snap_index(&engine);
    check(&engine, "after the snap");
}

fn delete_and_add_back(engine: &mut Engine, id: Kiid) -> Result<(), String> {
    let shown = engine.query("item", &json!({ "id": id.to_string() })).map_err(|error| format!("{error:?}"))?;
    let (text, doc) = (shown["text"].as_str().unwrap().to_string(), shown["document"].as_str().unwrap().to_string());
    engine
        .apply_batch(&[call("item.delete", json!({ "ids": [id.to_string()] })), call("item.add", json!({ "document": doc, "text": text }))])
        .map(|_| ())
        .map_err(|error| format!("{error:?}"))
}

fn repair_board_engine() -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-carry-attack-repair-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("b.kicad_pcb");
    let empty = crate::pcb::write_board(&crate::pcb::board::Board::default());
    let end = empty.trim_end().rfind(')').unwrap();
    let segment = |id: u32, y: u32| format!("(segment (start 0 {y}) (end 10 {y}) (width 0.25) (layer \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-{id:012}\"))\n");
    let items: String = [(1, 5), (2, 10), (2, 15), (3, 20), (4, 25)].iter().map(|&(id, y)| segment(id, y)).collect();
    std::fs::write(&file, format!("{}\n{items})\n", &empty[..end])).unwrap();
    Engine::open(&file).unwrap()
}

#[test]
fn repair_board_on_shared_uuids_then_a_snap() {
    let mut engine = repair_board_engine();
    check(&engine, "open");
    engine.apply_batch(&[call("board.repair_board", json!({}))]).unwrap();
    check(&engine, "repair");
}

fn reordered_library() -> (Engine, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("kelvin-carry-attack-exchange-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("test.pretty")).unwrap();
    std::fs::write(dir.join("p.kicad_pro"), "{}").unwrap();
    std::fs::write(dir.join("fp-lib-table"), "(fp_lib_table (version 7) (lib (name \"Test\") (type \"KiCad\") (uri \"${KIPRJMOD}/test.pretty\") (options \"\") (descr \"\")))").unwrap();
    let file = dir.join("p.kicad_pcb");
    std::fs::write(&file, crate::pcb::write_board(&crate::pcb::board::Board::default())).unwrap();
    let library = dir.join("test.pretty").join("R.kicad_mod");
    std::fs::write(&library, resistor(["1", "2"])).unwrap();
    (Engine::open(&file).unwrap(), library)
}

fn resistor(order: [&str; 2]) -> String {
    let pad = |number: &str| {
        let x = if number == "1" { -1 } else { 1 };
        format!("(pad \"{number}\" smd rect (at {x} 0) (size 1 1) (layers \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-00000000010{number}\"))")
    };
    format!(
        "(footprint \"R\" (version 20241229) (generator \"pcbnew\") (layer \"F.Cu\") \
         (property \"Reference\" \"REF**\" (at 0 -2 0) (layer \"F.SilkS\") (uuid \"dddddddd-0000-4000-8000-000000000001\") (effects (font (size 1 1) (thickness 0.15)))) \
         (property \"Value\" \"R\" (at 0 2 0) (layer \"F.Fab\") (uuid \"dddddddd-0000-4000-8000-000000000002\") (effects (font (size 1 1) (thickness 0.15)))) \
         {} {})",
        pad(order[0]),
        pad(order[1])
    )
}

#[test]
fn update_footprint_from_a_library_that_lists_the_pads_in_another_order_then_a_snap() {
    let (mut engine, library) = reordered_library();
    for x in [5_000_000, 15_000_000, 25_000_000] {
        engine.apply_batch(&[call("board.place_footprint", json!({ "footprint": "Test:R", "at": [x, 5_000_000] }))]).unwrap();
    }
    std::fs::write(&library, resistor(["2", "1"])).unwrap();
    check(&engine, "before the exchange");
    engine.apply_batch(&[call("board.exchange_footprints", json!({ "mode": "change", "match": "all", "footprint": "Test:R" }))]).unwrap();
    check(&engine, "exchange");
}

fn check(engine: &Engine, what: &str) {
    let board = engine.design().pcb();
    let table = engine.board_items();
    let fresh = board_item_map(board);
    assert!(table.keys == fresh.keys && table.items == fresh.items && table.shared == fresh.shared, "{what}: the item table differs");
    assert_eq!(snap_index(engine).difference(&SnapIndex::build(board)), None, "{what}");
}

#[test]
fn many_commands_in_a_row_keep_the_lookups_equal() {
    for name in ["pic_programmer", "video", "stickhub", "kit-dev-coldfire-xilinx_5213", "royalblue54L_feather", "tiny_tapeout"] {
        let mut engine = demo(name);
        check(&engine, "open");
        let (mut ran, mut refused) = (0, Vec::new());
        let board = engine.design().pcb();
        let alone = board_item_map(board);
        let footprints: Vec<String> = board.footprints.iter().filter(|f| alone.sharing(&f.uuid).is_empty()).take(6).map(|f| f.uuid.to_string()).collect();
        let tracks: Vec<String> = board.tracks.iter().take(6).map(|t| t.uuid().to_string()).collect();
        let zones: Vec<String> = board.zones.iter().take(3).map(|z| z.uuid.to_string()).collect();
        let mut steps: Vec<(&str, Value)> = vec![
            ("board_item.group", json!({ "ids": [footprints[0], footprints[1]] })),
            ("item.move", json!({ "ids": [footprints[0]], "dx": 5_000_000, "dy": 0 })),
            ("board_item.flip", json!({ "ids": [footprints[2]] })),
            ("board_item.rotate", json!({ "ids": [footprints[1]], "angle": 37.0 })),
            ("board_item.lock", json!({ "ids": [footprints[3]] })),
            ("zone.fill", json!({})),
            ("board.set_title_block", json!({ "title": "a much longer title than any before" })),
            ("board_item.mirror", json!({ "ids": [tracks.first().cloned().unwrap_or_default()], "flip": "left_right" })),
            ("board.swap_layers", json!({ "map": { "F.SilkS": "B.SilkS" } })),
        ];
        if let Some(track) = tracks.first() {
            steps.push(("item.move", json!({ "ids": [track], "dx": 100_000, "dy": 100_000 })));
            steps.push(("board_item.change_track_width", json!({ "ids": [track], "increase": true })));
        }
        if let Some(zone) = zones.first() {
            steps.push(("item.move", json!({ "ids": [zone], "dx": 500_000, "dy": 0 })));
            steps.push(("zone.unfill", json!({})));
        }
        for (command, args) in steps {
            match engine.apply_batch(&[call(command, args)]) {
                Ok(_) => {
                    ran += 1;
                    check(&engine, &format!("{name}: {command}"));
                }
                Err(error) => refused.push(format!("{command}: {error:?}")),
            }
        }
        let mut undone = 0;
        while engine.undo().is_some() {
            undone += 1;
            check(&engine, &format!("{name}: undo {undone}"));
        }
        let mut redone = 0;
        while engine.redo().is_some() {
            redone += 1;
            check(&engine, &format!("{name}: redo {redone}"));
        }
        eprintln!("attack {name}: {ran} commands, {undone} undone, {redone} redone, all equal; refused {}", refused.len());
        for line in refused {
            eprintln!("attack   refused {:.160}", line);
        }
    }
}

#[test]
fn a_variant_value_that_names_another_footprint_is_read_through_a_value_text() {
    use crate::pcb::item::Drawing;
    use crate::pcb::text::FieldId;
    let engine = demo("pic_programmer");
    let mut board = engine.design().pcb().clone();
    let plain = |f: &crate::pcb::footprint::Footprint| f.fields.iter().all(|field| !field.text.base.text.contains("${")) && f.drawings.iter().all(|d| matches!(d, Drawing::Shape(_) | Drawing::Text(_)));
    let reader = board.footprints.iter().position(|f| plain(f) && f.drawings.iter().any(|d| matches!(d, Drawing::Text(_)))).unwrap();
    let named = (0..board.footprints.len()).find(|&f| f != reader && plain(&board.footprints[f])).unwrap();
    let reference = board.footprints[named].reference().to_string();
    {
        let footprint = &mut board.footprints[reader];
        for drawing in &mut footprint.drawings {
            if let Drawing::Text(text) = drawing {
                text.base.text = "${VALUE}".to_string();
            }
        }
        footprint.add_variant("V").unwrap().fields.insert("Value".to_string(), format!("${{{reference}:VALUE}}"));
    }
    board.current_variant = "V".to_string();
    let table = board_item_map(&board);
    let mut index = SnapIndex::build(&board);
    let mut changed = board.clone();
    let value = changed.footprints[named].fields.iter_mut().find(|field| field.id == FieldId::Value).unwrap();
    value.text.base.text = "a value that is very much longer than before ".repeat(8);
    let touched = table.still_holds(&changed, &[changed.footprints[named].uuid]).unwrap();
    assert!(index.patch(&changed, &touched));
    assert_eq!(index.difference(&SnapIndex::build(&changed)), None);
}

fn brute_board(tag: &str, items: &str) -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-carry-attack-brute-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("b.kicad_pcb");
    let empty = crate::pcb::write_board(&crate::pcb::board::Board::default());
    let end = empty.trim_end().rfind(')').unwrap();
    std::fs::write(&file, format!("{}\n{items})\n", &empty[..end])).unwrap();
    Engine::open(&file).unwrap()
}

fn numbered_segment(id: u32, y: u32) -> String {
    format!("(segment (start 0 {y}) (end 10 {y}) (width 0.25) (layer \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-{id:012}\"))\n")
}

#[test]
fn real_path_delete_and_add_of_footprints_and_tracks_then_undo() {
    for name in ["pic_programmer", "video", "stickhub", "kit-dev-coldfire-xilinx_5213"] {
        let mut engine = demo(name);
        let board = engine.design().pcb();
        let ids: Vec<Kiid> = board.footprints.iter().map(|f| f.uuid).take(30).chain(board.tracks.iter().map(|t| t.uuid()).rev().take(30)).collect();
        let mut batches = 0;
        check(&engine, "open");
        for id in ids {
            if delete_and_add_back(&mut engine, id).is_err() {
                continue;
            }
            batches += 1;
            check(&engine, &format!("{name}: delete and add {id}"));
            engine.undo().unwrap();
            check(&engine, &format!("{name}: undo {id}"));
        }
        eprintln!("attack real delete-add {name}: {batches} batches and undos equal");
    }
}

#[test]
fn real_path_brute_cases() {
    for n in 2..=24u32 {
        let items: String = (0..n).map(|i| numbered_segment(i + 1, 5 * (i + 1))).collect();
        for k in 0..n - 1 {
            let mut engine = brute_board(&format!("real-da-{n}-{k}"), &items);
            check(&engine, "open");
            let id = engine.design().pcb().tracks[k as usize].uuid();
            delete_and_add_back(&mut engine, id).unwrap();
            check(&engine, "delete-add");
        }
    }
    for n in 3..=20u32 {
        for twin in 0..n - 1 {
            for kept in 0..=twin {
                let items: String = (0..n).map(|i| numbered_segment(if i == twin + 1 { kept + 1 } else { i + 1 }, 5 * (i + 1))).collect();
                let mut engine = brute_board(&format!("real-rep-{n}-{twin}-{kept}"), &items);
                check(&engine, "open");
                engine.apply_batch(&[call("board.repair_board", json!({}))]).unwrap();
                check(&engine, "repair");
            }
        }
    }
    let (mut engine, library) = reordered_library();
    for n in 0..24 {
        engine.apply_batch(&[call("board.place_footprint", json!({ "footprint": "Test:R", "at": [5_000_000 + n * 5_000_000, 5_000_000] }))]).unwrap();
    }
    std::fs::write(&library, resistor(["2", "1"])).unwrap();
    let ids: Vec<Kiid> = engine.design().pcb().footprints.iter().map(|f| f.uuid).collect();
    for id in ids {
        check(&engine, "before exchange");
        engine.apply_batch(&[call("board.exchange_footprints", json!({ "mode": "change", "match": "selected", "selection": [id.to_string()], "footprint": "Test:R" }))]).unwrap();
        check(&engine, "exchange");
        engine.undo().unwrap();
    }
}
