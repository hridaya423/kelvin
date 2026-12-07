use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::json;

use super::design::{DocId, Item};
use super::{Call, Engine};
use crate::geom::V2;
use crate::sch::screen::SchItem;

const JETSON: &str = "jetson-agx-thor-baseboard";

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if text.starts_with('~') || text.ends_with(".lck") {
            continue;
        }
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to.join(&name));
        } else {
            std::fs::copy(entry.path(), to.join(&name)).unwrap();
        }
    }
}

fn copied(demo: &str, project: &str, tag: &str) -> (Engine, PathBuf) {
    let from = crate::test_ref::reference(&format!("kicad/demos/{demo}"));
    let dir = std::env::temp_dir().join(format!("kelvin-edit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&from, &dir);
    let mut engine = Engine::open(&dir.join(project)).unwrap();
    engine.set_ratsnest_later(true);
    (engine, dir)
}

fn call(command: &str, args: serde_json::Value) -> Call {
    Call { command: command.into(), args }
}

enum Step {
    Apply(Call),
    Undo,
    Redo,
}

fn edits(engine: &Engine) -> Vec<Step> {
    let design = engine.design();
    let pcb = design.pcb();
    let footprint = json!([pcb.footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid.to_string()]);
    let first_track = json!([pcb.tracks[0].uuid().to_string()]);
    let middle_track = json!([pcb.tracks[pcb.tracks.len() / 2].uuid().to_string()]);
    let small_footprint = json!([pcb.footprints.iter().find(|f| (8..=16).contains(&f.pads.len())).unwrap_or(&pcb.footprints[0]).uuid.to_string()]);
    let some_track = json!([pcb.tracks[pcb.tracks.len() / 3].uuid().to_string()]);
    let symbol = design.documents().into_iter().find_map(|doc| match doc {
        DocId::Screen(_) => design.entries(doc).into_iter().find(|(slot, _, _)| matches!(design.get(doc, *slot), Item::Sch(SchItem::Symbol(_)))).map(|(_, id, _)| id.to_string()),
        _ => None,
    });
    let mut steps = vec![
        Step::Apply(call("item.move", json!({ "ids": footprint, "dx": 1_270_000, "dy": -635_000 }))),
        Step::Apply(call("board_item.rotate", json!({ "ids": footprint, "angle": 90.0 }))),
        Step::Apply(call("board_item.flip", json!({ "ids": footprint, "direction": "left_right" }))),
        Step::Undo,
        Step::Redo,
        Step::Apply(call("board_item.lock", json!({ "ids": footprint, "mode": "toggle" }))),
        Step::Apply(call("board_item.lock", json!({ "ids": footprint, "mode": "toggle" }))),
        Step::Apply(call("item.delete", json!({ "ids": footprint }))),
        Step::Undo,
        Step::Apply(call("item.delete", json!({ "ids": middle_track }))),
        Step::Apply(call("item.delete", json!({ "ids": first_track }))),
        Step::Undo,
        Step::Apply(call("board.add_line", json!({ "layer": "F.Cu", "start": [1_000_000, 1_000_000], "end": [9_000_000, 1_000_000] }))),
        Step::Undo,
        Step::Redo,
        Step::Undo,
        Step::Undo,
        Step::Apply(call("item.move", json!({ "ids": small_footprint, "dx": 1_270_000, "dy": -635_000 }))),
        Step::Apply(call("board_item.rotate", json!({ "ids": small_footprint, "angle": 90.0 }))),
        Step::Undo,
        Step::Apply(call("item.move", json!({ "ids": some_track, "dx": 254_000, "dy": 0 }))),
        Step::Undo,
        Step::Apply(call("item.delete", json!({ "ids": some_track }))),
        Step::Undo,
    ];
    if let Some(symbol) = symbol {
        steps.push(Step::Apply(call("item.move", json!({ "ids": [symbol], "dx": 1_270_000, "dy": 0 }))));
        steps.push(Step::Undo);
        steps.push(Step::Redo);
    }
    steps
}

fn run(engine: &mut Engine, step: &Step) {
    match step {
        Step::Apply(call) => {
            engine.apply_batch(std::slice::from_ref(call)).unwrap();
        }
        Step::Undo => {
            engine.undo().unwrap();
        }
        Step::Redo => {
            engine.redo().unwrap();
        }
    }
}

#[test]
fn the_uuid_index_of_find_equals_a_scan_of_every_document_after_each_edit_undo_and_redo() {
    let boards = [("video", "video.kicad_pro"), ("complex_hierarchy", "complex_hierarchy.kicad_pro")];
    for (name, project) in boards {
        let (mut engine, dir) = copied(name, project, name);
        let probes: Vec<_> = {
            let design = engine.design();
            design.documents().into_iter().filter_map(|doc| design.entries(doc).into_iter().nth(3).map(|(_, id, _)| id)).collect()
        };
        for (at, step) in edits(&engine).iter().enumerate() {
            run(&mut engine, step);
            for &id in &probes {
                engine.design().find(id);
            }
            assert!(engine.design().uuid_index_is_current(), "{name}: step {at}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
#[ignore = "times and compares edits on the jetson board, which takes minutes"]
fn the_engine_time_of_each_edit_on_jetson() {
    let (mut engine, dir) = copied(JETSON, "jetson-agx-thor-baseboard.kicad_pro", "speed");
    let names = ["move", "rotate", "flip", "undo", "redo", "lock", "unlock", "delete", "undo-delete", "track-delete", "track-delete-2", "undo-track", "add-line", "undo-line", "redo-line", "undo-line-2", "undo-track-2", "move-small", "rotate-small", "undo-small", "move-track", "undo-move-track", "delete-track", "undo-delete-track"];
    let steps = edits(&engine);
    for round in 0..3 {
        for (name, step) in names.iter().zip(&steps) {
            let held = engine.design().board.as_ref().map(|(_, board)| board.clone());
            let _ = engine.design().connectivity();
            eprintln!("kstep {name} round {round}");
            let start = Instant::now();
            run(&mut engine, step);
            eprintln!("kframe {name} {:.3}", start.elapsed().as_secs_f64() * 1000.0);
            drop(held);
        }
        while engine.undo_depth() > 0 {
            engine.undo().unwrap();
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[ignore = "times and compares edits on the jetson board, which takes minutes"]
fn the_courtyard_shades_of_a_drag_on_jetson_equal_those_of_a_fresh_cache() {
    let (engine, dir) = copied(JETSON, "jetson-agx-thor-baseboard.kicad_pro", "courtyard");
    let pcb = engine.design().pcb();
    let moving = [pcb.footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid];
    let path: Vec<V2> = (0..40).map(|step| V2::new(step * 250_000, (step % 7) * -180_000)).collect();
    let mut shown = Vec::new();
    for &offset in &path {
        let start = Instant::now();
        shown.push(engine.courtyard_conflicts(&moving, offset, true).unwrap());
        eprintln!("kdrag {:.3}", start.elapsed().as_secs_f64() * 1000.0);
    }
    for (&offset, shown) in path.iter().zip(&shown) {
        *engine.courtyard_cache.0.lock().unwrap() = None;
        assert_eq!(*shown, engine.courtyard_conflicts(&moving, offset, true).unwrap(), "{offset:?}");
    }
    eprintln!("kdrag positions in conflict: {}", shown.iter().filter(|conflicts| !conflicts.is_empty()).count());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[ignore = "times the first drag position on the jetson board after a warm-up, which takes minutes"]
fn the_first_drag_position_after_a_warm_up_costs_what_the_later_ones_cost() {
    let (engine, dir) = copied(JETSON, "jetson-agx-thor-baseboard.kicad_pro", "courtyard-warm");
    let pcb = engine.design().pcb();
    let moving = [pcb.footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid];
    let warm = Instant::now();
    engine.warm_courtyards();
    while !engine.courtyard_cache.0.lock().unwrap().as_ref().is_some_and(|cached| cached.revision == engine.revision()) {
        assert!(warm.elapsed().as_secs() < 120, "the session is built");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    eprintln!("kwarm built in the background in {:.1} ms", warm.elapsed().as_secs_f64() * 1000.0);
    for step in 0..6 {
        let start = Instant::now();
        engine.courtyard_conflicts(&moving, V2::new(step * 250_000, (step % 7) * -180_000), true).unwrap();
        eprintln!("kdrag-warm {:.3}", start.elapsed().as_secs_f64() * 1000.0);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[ignore = "times the courtyard facts on the jetson board"]
fn the_courtyard_facts_of_jetson_cost_a_build_once_and_a_pointer_diff_after_an_edit() {
    let (mut engine, dir) = copied(JETSON, "jetson-agx-thor-baseboard.kicad_pro", "facts");
    let footprint = engine.design().pcb().footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid.to_string();
    let track = engine.design().pcb().tracks[0].uuid().to_string();
    let timed = |engine: &Engine, what: &str| {
        let start = Instant::now();
        let facts = engine.courtyard_facts();
        eprintln!("kfacts {what}: {:.3} ms, {} of {} rebuilt", start.elapsed().as_secs_f64() * 1000.0, facts.rebuilt, facts.courtyards().len());
    };
    timed(&engine, "build");
    engine.apply_batch(&[call("item.move", json!({ "ids": [footprint], "dx": 1_000_000, "dy": 0 }))]).unwrap();
    timed(&engine, "after a footprint move");
    engine.apply_batch(&[call("item.move", json!({ "ids": [track], "dx": 200_000, "dy": 0 }))]).unwrap();
    timed(&engine, "after a track move");
    engine.undo().unwrap();
    timed(&engine, "after undo of the track move");
    engine.undo().unwrap();
    timed(&engine, "after undo of the footprint move");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[ignore = "times the rebuild of the item table on the jetson board"]
fn the_rebuild_of_the_item_table_after_an_appended_track_on_jetson() {
    let (engine, dir) = copied(JETSON, "jetson-agx-thor-baseboard.kicad_pro", "items");
    let board = engine.design().pcb();
    for round in 0..5 {
        let start = Instant::now();
        let table = super::board_item_map(board);
        eprintln!("kitems rebuild {round}: {:.1} ms for {} keys", start.elapsed().as_secs_f64() * 1000.0, table.keys.len());
    }
    let _ = std::fs::remove_dir_all(dir);
}

fn sequential_clusters(algo: &crate::pcb::connectivity::algo::ConnectivityAlgo, board: &crate::pcb::board::Board, within_any_net: bool, exclude_zones: bool, single_net: i32) -> Vec<(u64, Vec<usize>, i32, bool, bool)> {
    use crate::pcb::connectivity::items::CnCluster;
    use crate::pcb::item::PCB_ZONE_T;
    let items = &algo.list.items;
    let nets: Vec<i32> = items.iter().map(|item| item.net()).collect();
    let mut visited = vec![false; items.len()];
    let mut clusters = Vec::new();
    for &root in &algo.list.order {
        let (item, net) = (&items[root], nets[root]);
        if (within_any_net && net <= 0) || !item.valid() || (single_net >= 0 && net != single_net) || (exclude_zones && item.kicad_type == PCB_ZONE_T) || visited[root] {
            continue;
        }
        let mut cluster = CnCluster::new(clusters.len() as u64);
        visited[root] = true;
        let mut queue = std::collections::VecDeque::from([root]);
        while let Some(current) = queue.pop_front() {
            cluster.add(current, nets[current], items, board);
            for &n in items[current].connected_items() {
                if (within_any_net && nets[n] != net) || (exclude_zones && items[n].kicad_type == PCB_ZONE_T) || visited[n] || !items[n].valid() {
                    continue;
                }
                visited[n] = true;
                queue.push_back(n);
            }
        }
        clusters.push(cluster);
    }
    let mut order: Vec<usize> = (0..clusters.len()).collect();
    crate::geom::stl_sort::sort_by(&mut order, |&a, &b| clusters[a].origin_net() < clusters[b].origin_net());
    order.into_iter().map(|at| &clusters[at]).map(|c| (c.serial, c.items().to_vec(), c.origin_net(), c.is_conflicting(), c.is_orphaned())).collect()
}

fn clusters_match_the_sequential_search(engine: &Engine) -> bool {
    use crate::pcb::connectivity::algo::ClusterSearchMode;
    let design = engine.design();
    let (algo, board) = (&design.connectivity().unwrap().algo, design.pcb());
    let some_net = board.footprints.iter().flat_map(|f| &f.pads).map(|pad| pad.net).find(|&net| net > 0).unwrap_or(1);
    let searches = [(ClusterSearchMode::Propagate, true, -1), (ClusterSearchMode::Ratsnest, false, -1), (ClusterSearchMode::ConnectivityCheck, false, -1), (ClusterSearchMode::Ratsnest, false, some_net), (ClusterSearchMode::Propagate, true, some_net)];
    searches.iter().all(|&(mode, exclude_zones, single_net)| {
        let parallel = algo.search_clean_clusters(board, mode, exclude_zones, single_net);
        let first = parallel.iter().map(|c| c.serial).min().unwrap_or(0);
        let parallel: Vec<_> = parallel.iter().map(|c| (c.serial - first, c.items().to_vec(), c.origin_net(), c.is_conflicting(), c.is_orphaned())).collect();
        parallel == sequential_clusters(algo, board, mode != ClusterSearchMode::Propagate, exclude_zones, single_net)
    })
}

#[test]
fn the_parallel_cluster_search_equals_the_sequential_search_after_each_edit_undo_and_redo() {
    let boards = [("video", "video.kicad_pro"), ("complex_hierarchy", "complex_hierarchy.kicad_pro"), ("kit-dev-coldfire-xilinx_5213", "kit-dev-coldfire-xilinx_5213.kicad_pro")];
    for (name, project) in boards {
        let (mut engine, dir) = copied(name, project, &format!("clusters-{name}"));
        assert!(clusters_match_the_sequential_search(&engine), "{name}: opened");
        for (at, step) in edits(&engine).iter().enumerate() {
            run(&mut engine, step);
            assert!(clusters_match_the_sequential_search(&engine), "{name}: step {at}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
#[ignore = "times and compares edits on the jetson board, which takes minutes"]
fn the_parallel_cluster_search_equals_the_sequential_search_on_jetson() {
    let (mut engine, dir) = copied(JETSON, "jetson-agx-thor-baseboard.kicad_pro", "clusters");
    assert!(clusters_match_the_sequential_search(&engine), "opened");
    for (at, step) in edits(&engine).iter().enumerate() {
        run(&mut engine, step);
        assert!(clusters_match_the_sequential_search(&engine), "step {at}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

fn propagated_state(engine: &Engine) -> (String, Vec<crate::pcb::connectivity::UnconnectedEdge>) {
    let design = engine.design();
    (design.render(DocId::Board), design.connectivity().unwrap().unconnected_edges())
}

fn with_new_uuids_blank(render: &str, known: &std::collections::HashSet<&str>) -> String {
    let marker = "(uuid \"";
    let mut out = String::with_capacity(render.len());
    let mut rest = render;
    while let Some(at) = rest.find(marker) {
        let start = at + marker.len();
        let end = start + rest[start..].find('"').unwrap_or(0);
        out.push_str(&rest[..start]);
        out.push_str(if known.contains(&rest[start..end]) { &rest[start..end] } else { "new" });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn incremental_equals_full(from: &str, project: &str, tag: &str) {
    let ((mut incremental, first), (mut full, second)) = (copied(from, project, &format!("{tag}-a")), copied(from, project, &format!("{tag}-b")));
    let (opened, other) = (propagated_state(&incremental), propagated_state(&full));
    let uuids = |render: &str| render.split("(uuid \"").skip(1).filter_map(|rest| rest.split('"').next()).map(str::to_string).collect::<std::collections::HashSet<String>>();
    let shared = uuids(&opened.0).intersection(&uuids(&other.0)).cloned().collect::<std::collections::HashSet<String>>();
    let known: std::collections::HashSet<&str> = shared.iter().map(String::as_str).collect();
    let difference = |a: &Engine, b: &Engine| -> Option<String> {
        let (a, b) = (propagated_state(a), propagated_state(b));
        if let Some(edges) = a.1.iter().zip(&b.1).find(|(x, y)| x != y) {
            return Some(format!("unconnected edge {edges:?}"));
        }
        if a.1.len() != b.1.len() {
            return Some(format!("{} and {} unconnected edges", a.1.len(), b.1.len()));
        }
        let (a, b) = (with_new_uuids_blank(&a.0, &known), with_new_uuids_blank(&b.0, &known));
        let compared = |render: &str| render.lines().filter(|line| !line.trim_start().starts_with("(priority ")).map(str::to_string).collect::<Vec<_>>();
        let (a, b) = (compared(&a), compared(&b));
        a.iter().zip(&b).find(|(x, y)| x != y).map(|(x, y)| format!("{x} / {y}")).or_else(|| (a.len() != b.len()).then(|| "line count".to_string()))
    };
    assert_eq!(difference(&incremental, &full), None, "{tag}: opened");
    for (at, step) in edits(&incremental).iter().enumerate() {
        full.design.board_and_connectivity_mut();
        run(&mut incremental, step);
        run(&mut full, step);
        assert_eq!(difference(&incremental, &full), None, "{tag}: step {at}");
    }
    let _ = std::fs::remove_dir_all(first);
    let _ = std::fs::remove_dir_all(second);
}

#[test]
fn the_incremental_net_propagation_equals_a_full_propagation_after_each_edit_undo_and_redo() {
    let boards = [("video", "video.kicad_pro"), ("pic_programmer", "pic_programmer.kicad_pro"), ("stickhub", "StickHub.kicad_pro"), ("kit-dev-coldfire-xilinx_5213", "kit-dev-coldfire-xilinx_5213.kicad_pro")];
    for (name, project) in boards {
        incremental_equals_full(name, project, &format!("nets-{name}"));
    }
}

#[test]
#[ignore = "times and compares edits on the jetson board, which takes minutes"]
fn the_incremental_net_propagation_equals_a_full_propagation_on_jetson() {
    incremental_equals_full(JETSON, "jetson-agx-thor-baseboard.kicad_pro", "nets-jetson");
}

#[test]
#[ignore]
fn the_cost_of_the_board_copy_that_an_edit_makes_while_a_snapshot_is_held_on_jetson() {
    let (engine, dir) = copied(JETSON, "jetson-agx-thor-baseboard.kicad_pro", "copy");
    let board = engine.design().pcb().clone();
    eprintln!("kcount tracks {} footprints {} zones {} drawings {}", board.tracks.len(), board.footprints.len(), board.zones.len(), board.drawings.len());
    for round in 0..5 {
        let start = Instant::now();
        let whole = board.clone();
        let whole_ms = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        let tracks: Vec<_> = (*board.tracks).clone();
        let tracks_ms = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        let footprints: Vec<_> = board.footprints.iter().map(|footprint| (**footprint).clone()).collect();
        let footprints_ms = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        let zones: Vec<_> = (*board.zones).clone();
        let zones_ms = start.elapsed().as_secs_f64() * 1000.0;
        eprintln!("kcopy round {round} board (shared parts) {whole_ms:.3} ms, deep copies: tracks {tracks_ms:.2} ms, every footprint {footprints_ms:.2} ms, zones {zones_ms:.2} ms");
        drop((whole, tracks, footprints, zones));
    }
    let _ = std::fs::remove_dir_all(dir);
}
