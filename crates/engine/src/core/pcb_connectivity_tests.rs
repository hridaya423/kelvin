use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use crate::pcb::connectivity::ConnectivityData;

use super::*;

type Edge = (i32, (i32, i32), (i32, i32));

fn edges(data: &ConnectivityData) -> Vec<Edge> {
    let mut edges: Vec<Edge> = data
        .unconnected_edges()
        .into_iter()
        .map(|e| {
            let (a, b) = ((e.source_pos.x, e.source_pos.y), (e.target_pos.x, e.target_pos.y));
            (e.net, a.min(b), a.max(b))
        })
        .collect();
    edges.sort();
    edges
}

/// An engine on a private copy of a corpus board, one copy per call, since tests on the same board run in parallel.
pub(super) fn corpus_board(relative: &str) -> Engine {
    static COPIES: AtomicUsize = AtomicUsize::new(0);
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    let source = Path::new(&reference).join("kicad").join(relative);
    let copy = COPIES.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("kelvin-connectivity-{}-{copy}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(source.file_name().unwrap());
    std::fs::copy(&source, &file).unwrap();
    Engine::open(&file).unwrap()
}

fn named_edges(board: &crate::pcb::board::Board, data: &ConnectivityData) -> Vec<String> {
    let mut edges: Vec<String> = data
        .unconnected_edges()
        .into_iter()
        .map(|e| {
            let a = (board.item_uuid(e.source).to_string(), e.source_pos.x, e.source_pos.y);
            let b = (board.item_uuid(e.target).to_string(), e.target_pos.x, e.target_pos.y);
            format!("{} {:?} {:?}", e.net, a.clone().min(b.clone()), a.max(b))
        })
        .collect();
    edges.sort();
    edges
}

fn fresh_edges(engine: &Engine) -> Vec<Edge> {
    let mut board = engine.design().pcb().clone();
    edges(&ConnectivityData::build(&mut board))
}

fn assert_kept_equals_fresh(engine: &Engine) {
    let kept = edges(engine.design().connectivity().unwrap());
    let mut board = engine.design().pcb().clone();
    let fresh_data = ConnectivityData::build(&mut board);
    let fresh = edges(&fresh_data);
    assert_eq!(kept, fresh);
    assert_eq!(named_edges(engine.design().pcb(), engine.design().connectivity().unwrap()), named_edges(&board, &fresh_data));
}

#[test]
fn a_zone_moved_off_a_pad_leaves_it_unconnected() {
    let mut engine = corpus_board("qa/data/pcbnew/issue25521_zone_names.kicad_pcb");
    let ids = ["abb342e1-416d-4767-957a-5c7bd8834c2c", "089effef-08a7-40f1-9011-fde5e3cdd368"];
    let moved = Call { command: "item.move".to_string(), args: json!({ "ids": ids, "dx": 6_350_000, "dy": -5_080_000 }) };
    engine.apply_batch(&[moved]).unwrap();
    assert_kept_equals_fresh(&engine);
}

/// `pcb-edit-oracle` #1005: the zone `bigger` alone, moved off pad 2 of C1 so that its fill overlaps the zones
/// `smaller` and the board-wide one. `CN_LIST::Add( ZONE* )` gives the re-added zone its outline points as anchors,
/// and `CN_CONNECTIVITY_ALGO::Build` gives a loaded zone none. So the kept ratsnest line of the pad ends at the
/// nearest vertex of a zone that the moved zone touches, and a load's line goes to pad 2 of C2 and ends at the
/// nearest vertex of `smaller`.
#[test]
fn a_zone_moved_by_an_edit_keeps_anchors_that_a_load_does_not_give() {
    let mut engine = corpus_board("qa/data/pcbnew/issue25521_zone_names.kicad_pcb");
    let ids = ["abb342e1-416d-4767-957a-5c7bd8834c2c"];
    let moved = Call { command: "item.move".to_string(), args: json!({ "ids": ids, "dx": 6_350_000, "dy": -1_270_000 }) };
    engine.apply_batch(&[moved]).unwrap();
    let vcc = (1, (122_000_000, 100_000_000), (132_000_000, 100_000_000));
    let kept = edges(engine.design().connectivity().unwrap());
    assert_eq!(kept, [vcc, (2, (118_000_000, 100_000_000), (120_000_000, 100_098_543))]);
    assert_eq!(fresh_edges(&engine), [vcc, (2, (118_000_000, 100_000_000), (126_092_292, 99_874_999))]);
}
