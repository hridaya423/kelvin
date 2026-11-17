use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use kelvin_engine::core::{Call, Engine};
use kelvin_engine::pcb::connectivity::ConnectivityData;
use serde_json::json;

type Edge = (i32, (i32, i32), (i32, i32));

/// The unconnected edges as a sorted list of net and end positions, the smaller end first, so that two builds that
/// order co-located anchors differently compare equal.
fn edge_set(data: &ConnectivityData) -> Vec<Edge> {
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

fn report(name: &str, times: &mut [Duration]) {
    times.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    println!("{name}: {} runs, median {:.2} ms, max {:.2} ms", times.len(), ms(times[times.len() / 2]), ms(times[times.len() - 1]));
}

/// Opens a board through `Engine`, moves single footprints with undo after each, and checks that the connectivity
/// that the commits kept equals a fresh build of the board.
pub fn bench(path: &str) -> ExitCode {
    let started = Instant::now();
    let mut engine = match Engine::open(Path::new(path)) {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    println!("open: {:.2} s", started.elapsed().as_secs_f64());
    let ids: Vec<String> = engine.design().pcb().footprints.iter().take(20).map(|f| f.uuid.to_string()).collect();
    let (mut moves, mut undos) = (Vec::new(), Vec::new());
    for id in &ids {
        let call = Call { command: "item.move".to_string(), args: json!({ "ids": [id], "dx": 1_000_000 }) };
        let at = Instant::now();
        engine.apply_batch(&[call]).expect("a footprint moves");
        moves.push(at.elapsed());
        let at = Instant::now();
        engine.undo().expect("the move undoes");
        undos.push(at.elapsed());
    }
    report("move one footprint", &mut moves);
    report("undo", &mut undos);
    let (mut finds, mut recalcs) = (Vec::new(), Vec::new());
    let mut board = engine.design().pcb().clone();
    let mut data = ConnectivityData::build(&mut board);
    for (fi, id) in ids.iter().enumerate() {
        let at = Instant::now();
        engine.design().find_one(kelvin_engine::kiid::Kiid::parse(id).unwrap()).unwrap();
        finds.push(at.elapsed());
        let at = Instant::now();
        for pad in 0..board.footprints[fi].pads.len() {
            data.update(&board, kelvin_engine::pcb::board_connected_item::ItemRef::Pad { footprint: fi as u32, pad: pad as u32 });
        }
        data.recalculate_ratsnest(&mut board);
        recalcs.push(at.elapsed());
    }
    report("find_one", &mut finds);
    report("update pads and recalculate", &mut recalcs);
    use kelvin_engine::pcb::connectivity::algo::ClusterSearchMode;
    let (mut props, mut clusters) = (Vec::new(), Vec::new());
    for _ in 0..10 {
        let at = Instant::now();
        data.propagate_nets(&mut board);
        props.push(at.elapsed());
        let at = Instant::now();
        data.algo.search_clusters(&mut board, ClusterSearchMode::Ratsnest);
        clusters.push(at.elapsed());
    }
    report("propagate_nets", &mut props);
    report("search_clusters", &mut clusters);
    println!("items {}, anchors {}", data.algo.list.items.len(), data.algo.list.anchors.len());
    let calls: Vec<Call> = ids.iter().map(|id| Call { command: "item.move".to_string(), args: json!({ "ids": [id], "dy": 2_000_000 }) }).collect();
    engine.apply_batch(&calls).expect("the footprints move");
    let kept = edge_set(engine.design().connectivity().expect("a board has connectivity"));
    let mut board = engine.design().pcb().clone();
    let at = Instant::now();
    let fresh = edge_set(&ConnectivityData::build(&mut board));
    println!("fresh build: {:.2} s", at.elapsed().as_secs_f64());
    println!("unconnected edges: kept {}, fresh {}", kept.len(), fresh.len());
    if kept == fresh {
        ExitCode::SUCCESS
    } else {
        for edge in kept.iter().filter(|e| !fresh.contains(e)).take(5) {
            println!("only kept: {edge:?}");
        }
        for edge in fresh.iter().filter(|e| !kept.contains(e)).take(5) {
            println!("only fresh: {edge:?}");
        }
        ExitCode::FAILURE
    }
}
