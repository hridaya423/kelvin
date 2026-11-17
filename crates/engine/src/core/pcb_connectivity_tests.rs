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

/// An engine on a private copy of a corpus board.
fn corpus_board(relative: &str) -> Engine {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    let source = Path::new(&reference).join("kicad").join(relative);
    let dir = std::env::temp_dir().join(format!("kelvin-connectivity-{}-{}", std::process::id(), source.file_stem().unwrap().to_string_lossy()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(source.file_name().unwrap());
    std::fs::copy(&source, &file).unwrap();
    Engine::open(&file).unwrap()
}

fn assert_kept_equals_fresh(engine: &Engine) {
    let kept = edges(engine.design().connectivity().unwrap());
    let mut board = engine.design().pcb().clone();
    let fresh = edges(&ConnectivityData::build(&mut board));
    assert_eq!(kept, fresh);
}

#[test]
fn a_zone_moved_off_a_pad_leaves_it_unconnected() {
    let mut engine = corpus_board("qa/data/pcbnew/issue25521_zone_names.kicad_pcb");
    let ids = ["abb342e1-416d-4767-957a-5c7bd8834c2c", "089effef-08a7-40f1-9011-fde5e3cdd368"];
    let moved = Call { command: "item.move".to_string(), args: json!({ "ids": ids, "dx": 6_350_000, "dy": -5_080_000 }) };
    engine.apply_batch(&[moved]).unwrap();
    assert_kept_equals_fresh(&engine);
}
