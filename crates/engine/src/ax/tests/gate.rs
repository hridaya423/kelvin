use std::collections::{BTreeMap, HashSet};

use super::super::check::{Found, capped_codes, drc_options, found, gate_found};
use super::super::sought::Sought;
use super::*;
use crate::core::checks::DrcInput;
use crate::pcb::drc::marker_list::DrcMarkers;
use crate::pcb::drc::provider::RunOptions;

type Counted = BTreeMap<(&'static str, i32, Vec<String>), i64>;

fn counted(list: &[Found], capped: &HashSet<&'static str>) -> Counted {
    let mut counted = Counted::new();
    for one in list.iter().filter(|one| !capped.contains(one.code)) {
        let mut uuids: Vec<String> = one.uuids.iter().map(ToString::to_string).collect();
        uuids.sort();
        *counted.entry((one.code, one.severity, uuids)).or_default() += 1;
    }
    counted
}

fn compare(engine: &Engine, about: &str) -> usize {
    let ax = engine.ax();
    let board = engine.design().board.as_ref().unwrap().1.clone();
    let items = Sought::with_map(board.clone(), engine.board_items());
    let options = RunOptions { report_all_track_errors: true, ..drc_options() };
    let (full, mut capped) = DrcInput::new(engine).unwrap().run(options, None, |context, checker, violations, parity| {
        let markers = DrcMarkers::new(context, checker, violations, parity);
        (found(&markers, parity, &board, &ax.names, &items), capped_codes(checker, context.board.design, &markers))
    });
    let (gate, gate_capped) = gate_found(&engine.ax_cache.0, ax.scene_input().unwrap(), DrcInput::new(engine).unwrap(), &board, &ax.names, engine.board_items());
    capped.extend(gate_capped);
    let (full, gate) = (counted(&full, &capped), counted(&gate, &capped));
    let missed: Vec<_> = full.iter().filter(|(key, count)| gate.get(*key).copied().unwrap_or(0) < **count).collect();
    let added: Vec<_> = gate.iter().filter(|(key, count)| full.get(*key).copied().unwrap_or(0) < **count).collect();
    println!("{about}: full {} kinds, gate {}, missed {}, added {}, capped {capped:?}", full.len(), gate.len(), missed.len(), added.len());
    assert!(missed.is_empty() && added.is_empty(), "{about}\nonly the full DRC: {missed:#?}\nonly the gate: {added:#?}");
    full.len()
}

fn gate_equals_full(project: &str, stem: &str) {
    let mut engine = Engine::open(&copied(project, stem)).unwrap();
    compare(&engine, &format!("{stem} as opened"));
    let board = engine.ax().board().unwrap().clone();
    let names = engine.ax().names;
    let parts: Vec<(String, f64, f64)> = board
        .footprints
        .iter()
        .filter(|footprint| !footprint.pads.is_empty() && !footprint.locked && !names.is_duplicate(footprint.reference()))
        .map(|footprint| (footprint.reference().to_owned(), f64::from(footprint.pads[0].pos.x) / 1e6, f64::from(footprint.pads[0].pos.y) / 1e6))
        .collect();
    assert!(parts.len() > 3, "{stem} has parts to edit");
    let (_, x, y) = parts[parts.len() / 2].clone();
    edited(&mut engine, serde_json::json!([{ "command": "board.add_track", "args": { "layer": "F.Cu", "start": [x, y], "end": [x + 3.0, y + 0.4] } }]));
    compare(&engine, &format!("{stem} with a track across other copper"));
    edited(&mut engine, serde_json::json!([{ "command": "item.move", "args": { "ids": [parts[1].0], "dx": 0.7, "dy": 0.3 } }]));
    compare(&engine, &format!("{stem} with {} moved", parts[1].0));
    let track = format!("id:{}", engine.ax().board().unwrap().tracks[0].uuid());
    edited(&mut engine, serde_json::json!([{ "command": "item.delete", "args": { "ids": [track] } }]));
    compare(&engine, &format!("{stem} with a track deleted"));
}

#[test]
fn the_incremental_gate_reports_what_a_full_drc_reports() {
    gate_equals_full("pic_programmer", "pic_programmer");
    gate_equals_full("multichannel", "multichannel_mixer");
    gate_equals_full("video", "video");
}

#[test]
#[ignore = "large boards; run with an optimised build"]
fn the_incremental_gate_reports_what_a_full_drc_reports_on_large_boards() {
    gate_equals_full("royalblue54L_feather", "RoyalBlue54L-Feather");
    gate_equals_full("cm5_minima", "CM5_MINIMA_3");
    gate_equals_full("jetson-agx-thor-baseboard", "jetson-agx-thor-baseboard");
}

#[test]
fn the_saved_check_is_the_live_one_after_a_save_and_a_read_of_the_files_after_another_write() {
    let path = copied("pic_programmer", "pic_programmer");
    let mut engine = Engine::open(&path).unwrap();
    let args = |saved| CheckArgs { identities: true, saved, ..CheckArgs::default() };
    edited(&mut engine, serde_json::json!([{ "command": "board.add_via", "args": { "at": [20.0, 20.0], "allow_drc_violations": true, "diameter": 0.6, "drill": 0.3 } }]));
    let before = std::fs::read(&path).unwrap();
    let saved = checked(&engine, args(true));
    let live = checked(&engine, args(false));
    assert_eq!(std::fs::read(&path).unwrap(), before, "a check of the saved files writes nothing");
    assert_ne!(saved.revision, live.revision);
    assert!(live.warnings + live.errors > saved.warnings + saved.errors, "the new via dangles, and only the live design has it");
    engine.save().unwrap();
    engine.remember_saved_check();
    assert_eq!(checked(&engine, args(true)).revision, live.revision);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("{text}\n")).unwrap();
    assert_ne!(checked(&engine, args(true)).revision, live.revision);
}
