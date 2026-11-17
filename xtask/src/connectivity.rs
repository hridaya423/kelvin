use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;
use std::{env, fs};

use kelvin_engine::geom::V2;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::board_connected_item::ItemRef;
use kelvin_engine::pcb::connectivity::{build_connectivity, ConnectivityData};
use kelvin_engine::pcb::{self};
use serde_json::Value;

const EXTENDED_ERROR_LIMIT: usize = 499;

type Point = (i64, i64);
type Anchors = HashMap<String, Vec<Point>>;

/// An item of a DRC report: its uuid and `GetPosition`.
struct Theirs {
    pos: Point,
    uuid: String,
}

/// An end of our edge: the item's uuid and `GetPosition`, and the anchor where the edge ends.
struct Ours {
    pos: Point,
    uuid: String,
    anchor: Point,
}

struct Report {
    shown: String,
    has_fills: bool,
    expected: usize,
    differences: Vec<String>,
    ties: usize,
}

/// Compares the missing connections of each corpus board with the `unconnected_items` of the stored kicad-cli DRC report.
/// It runs what kicad-cli runs: the load builds connectivity and propagates nets, then DRC builds it again. Neither refills zones.
pub fn compare(filter: Option<&str>) -> ExitCode {
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("drc");
    let (mut reports, mut missing, mut errors) = (Vec::new(), 0, Vec::new());
    for path in super::corpus(&["kicad_pcb"]) {
        let relative = path.strip_prefix(&ref_root).expect("corpus files are under the reference root");
        let shown = relative.to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|f| !shown.contains(f)) {
            continue;
        }
        let Ok(oracle) = fs::read_to_string(oracle_root.join(relative).with_extension("json")) else {
            missing += 1;
            continue;
        };
        let oracle: Value = serde_json::from_str(&oracle).expect("kicad-cli writes valid JSON");
        let source = match fs::read_to_string(&path) {
            Ok(source) => source,
            Err(e) => {
                errors.push(format!("{shown}: {e}"));
                continue;
            }
        };
        let mut board = match pcb::parse_board(&source) {
            Ok(board) => board,
            Err(e) => {
                errors.push(format!("{shown}: {e}"));
                continue;
            }
        };
        let started = Instant::now();
        let (ours, anchors) = unconnected(&mut board, &oracle);
        let elapsed = started.elapsed();
        if filter.is_some() {
            println!("{shown}: {} edges in {:.2} s", ours.len(), elapsed.as_secs_f64());
        }
        let expected = expected_edges(&oracle);
        let has_fills = board.zones.iter().any(|z| z.fills.values().any(|f| !f.outlines.is_empty()));
        let (differences, ties) = differences(&expected, &ours, &anchors);
        reports.push(Report { shown, has_fills, expected: expected.len(), differences, ties });
    }
    for zones in [false, true] {
        let group: Vec<&Report> = reports.iter().filter(|r| r.has_fills == zones).collect();
        let different: Vec<&&Report> = group.iter().filter(|r| !r.differences.is_empty()).collect();
        let label = if zones { "boards with zone fills" } else { "boards without zone fills" };
        let edges: usize = group.iter().map(|r| r.expected).sum();
        let ties: usize = group.iter().map(|r| r.ties).sum();
        println!(
            "{label}: equal {}, different {} ({edges} expected edges, {ties} co-located ties)",
            group.len() - different.len(),
            different.len()
        );
        for report in different {
            println!("DIFF {} ({} expected, {} differences)", report.shown, report.expected, report.differences.len());
            for line in report.differences.iter().take(3) {
                println!("    {line}");
            }
        }
    }
    println!("no oracle: {missing}, errors: {}", errors.len());
    for e in &errors {
        println!("ERROR {e}");
    }
    let all_equal = reports.iter().all(|r| r.differences.is_empty()) && errors.is_empty();
    if all_equal { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn ignored(oracle: &Value) -> bool {
    oracle["ignored_checks"].as_array().is_some_and(|checks| checks.iter().any(|c| c["key"] == "unconnected_items"))
}

/// Our unconnected edges, and the anchor positions of every item in connectivity by uuid.
fn unconnected(board: &mut Board, oracle: &Value) -> (Vec<(Ours, Ours)>, Anchors) {
    build_connectivity(board);
    let mut data = ConnectivityData::build(board);
    let mut anchors: Anchors = HashMap::new();
    for item in data.algo.list.items.iter().filter(|i| i.valid()) {
        let entry = anchors.entry(board.item_uuid(item.parent).to_string()).or_default();
        entry.extend(item.anchors().iter().map(|&a| {
            let p = data.algo.list.anchors[a].pos;
            (p.x as i64, p.y as i64)
        }));
    }
    if ignored(oracle) {
        return (Vec::new(), anchors);
    }
    let end = |board: &Board, item: ItemRef, anchor: V2| {
        let pos = board.item_position(item);
        Ours { pos: (pos.x as i64, pos.y as i64), uuid: board.item_uuid(item).to_string(), anchor: (anchor.x as i64, anchor.y as i64) }
    };
    let edges = data
        .unconnected_edges()
        .into_iter()
        .take(EXTENDED_ERROR_LIMIT)
        .map(|e| (end(board, e.source, e.source_pos), end(board, e.target, e.target_pos)))
        .collect();
    (edges, anchors)
}

fn expected_edges(oracle: &Value) -> Vec<(Theirs, Theirs)> {
    let end = |item: &Value| {
        let nm = |v: &Value| (v.as_f64().expect("a coordinate") * 1e6).round() as i64;
        Theirs { pos: (nm(&item["pos"]["x"]), nm(&item["pos"]["y"])), uuid: item["uuid"].as_str().unwrap_or_default().to_string() }
    };
    oracle["unconnected_items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| {
            let items = v["items"].as_array().expect("an unconnected item names two items");
            (end(&items[0]), end(&items[1]))
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    Exact,
    Tie,
}

/// How KiCad's end matches ours. A tie: KiCad names another item with an anchor where our edge ends. KiCad orders co-located
/// anchors by heap address. A uuid that the board does not have (a legacy board without stored uuids) matches by position.
fn end_match(theirs: &Theirs, ours: &Ours, anchors: &Anchors) -> Option<Match> {
    if theirs.uuid == ours.uuid && theirs.pos == ours.pos {
        return Some(Match::Exact);
    }
    match anchors.get(&theirs.uuid) {
        Some(points) if points.contains(&ours.anchor) => Some(Match::Tie),
        None if theirs.pos == ours.pos => Some(Match::Exact),
        _ => None,
    }
}

/// The edges that only one side has, and the number of ties. Exact matches pair first, then ties.
fn differences(expected: &[(Theirs, Theirs)], ours: &[(Ours, Ours)], anchors: &Anchors) -> (Vec<String>, usize) {
    let mut used = vec![false; ours.len()];
    let mut unmatched: Vec<&(Theirs, Theirs)> = expected.iter().collect();
    let mut ties = 0;
    let edge_match = |t: &(Theirs, Theirs), o: &(Ours, Ours)| {
        Some(end_match(&t.0, &o.0, anchors)?.max(end_match(&t.1, &o.1, anchors)?))
    };
    for wanted in [Match::Exact, Match::Tie] {
        unmatched.retain(|t| match (0..ours.len()).find(|&j| !used[j] && edge_match(t, &ours[j]) == Some(wanted)) {
            Some(j) => {
                used[j] = true;
                ties += usize::from(wanted == Match::Tie);
                false
            }
            None => true,
        });
    }
    let mut out: Vec<String> = unmatched
        .iter()
        .map(|t| format!("only kicad: {} ({}, {}) - {} ({}, {})", t.0.uuid, t.0.pos.0, t.0.pos.1, t.1.uuid, t.1.pos.0, t.1.pos.1))
        .collect();
    out.extend(ours.iter().zip(&used).filter(|(_, u)| !**u).map(|(o, _)| {
        format!("only ours: {} ({}, {}) - {} ({}, {})", o.0.uuid, o.0.pos.0, o.0.pos.1, o.1.uuid, o.1.pos.0, o.1.pos.1)
    }));
    (out, ties)
}

