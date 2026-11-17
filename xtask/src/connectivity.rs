use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;
use std::{env, fs};

use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::board_connected_item::ItemRef;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::connectivity::{build_connectivity, ConnectivityData};
use kelvin_engine::pcb::{self};
use serde_json::Value;

const EXTENDED_ERROR_LIMIT: usize = 499;

type End = (i64, i64, String);
type Edge = (End, End);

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
        let ours = unconnected(&mut board, &oracle);
        let elapsed = started.elapsed();
        if filter.is_some() {
            println!("{shown}: {} edges in {:.2} s", ours.len(), elapsed.as_secs_f64());
        }
        let expected = expected_edges(&oracle);
        let has_fills = board.zones.iter().any(|z| z.fills.values().any(|f| !f.outlines.is_empty()));
        let (differences, ties) = differences(&expected, &ours, &item_positions(&board));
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

fn unconnected(board: &mut Board, oracle: &Value) -> Vec<Edge> {
    build_connectivity(board);
    let mut data = ConnectivityData::build(board);
    if ignored(oracle) {
        return Vec::new();
    }
    let end = |board: &Board, item: ItemRef| {
        let pos = board.item_position(item);
        (pos.x as i64, pos.y as i64, board.item_uuid(item).to_string())
    };
    data.unconnected_edges().into_iter().take(EXTENDED_ERROR_LIMIT).map(|e| (end(board, e.source), end(board, e.target))).collect()
}

fn expected_edges(oracle: &Value) -> Vec<Edge> {
    let end = |item: &Value| {
        let nm = |v: &Value| (v.as_f64().expect("a coordinate") * 1e6).round() as i64;
        (nm(&item["pos"]["x"]), nm(&item["pos"]["y"]), item["uuid"].as_str().unwrap_or_default().to_string())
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

/// The position of every connectable item, by uuid.
fn item_positions(board: &Board) -> HashMap<String, (i64, i64)> {
    let mut refs: Vec<ItemRef> = Vec::new();
    for (fi, footprint) in board.footprints.iter().enumerate() {
        refs.extend((0..footprint.pads.len()).map(|pi| ItemRef::Pad { footprint: fi as u32, pad: pi as u32 }));
    }
    refs.extend((0..board.tracks.len()).map(|i| ItemRef::Track(i as u32)));
    refs.extend((0..board.zones.len()).map(|i| ItemRef::Zone(i as u32)));
    refs.extend(
        board.drawings.iter().enumerate().filter(|(_, d)| matches!(d, Drawing::Shape(_))).map(|(i, _)| ItemRef::Shape(i as u32)),
    );
    refs.into_iter()
        .map(|r| {
            let p = board.item_position(r);
            (board.item_uuid(r).to_string(), (p.x as i64, p.y as i64))
        })
        .collect()
}

/// The edges that only one side has, compared as multisets by position. At equal positions a different uuid is a tie when
/// KiCad's item lies at that position too: KiCad orders co-located anchors by heap address. Ties are counted, not listed.
fn differences(expected: &[Edge], ours: &[Edge], positions: &HashMap<String, (i64, i64)>) -> (Vec<String>, usize) {
    let key = |e: &Edge| ((e.0 .0, e.0 .1), (e.1 .0, e.1 .1));
    let same_place = |theirs: &End, mine: &End| theirs.2 == mine.2 || positions.get(&theirs.2) == Some(&(mine.0, mine.1));
    let mut ties = 0;
    let mut theirs: Vec<&Edge> = expected.iter().collect();
    let mut mine: Vec<&Edge> = ours.iter().collect();
    theirs.sort_by_key(|e| key(e));
    mine.sort_by_key(|e| key(e));
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    let show = |e: &Edge| format!("{} ({}, {}) - {} ({}, {})", e.0 .2, e.0 .0, e.0 .1, e.1 .2, e.1 .0, e.1 .1);
    while i < theirs.len() || j < mine.len() {
        match (theirs.get(i), mine.get(j)) {
            (Some(a), Some(b)) if key(a) == key(b) => {
                if !same_place(&a.0, &b.0) || !same_place(&a.1, &b.1) {
                    out.push(format!("uuid: kicad {} ours {}", show(a), show(b)));
                } else if a.0 .2 != b.0 .2 || a.1 .2 != b.1 .2 {
                    ties += 1;
                }
                i += 1;
                j += 1;
            }
            (Some(a), Some(b)) if key(a) < key(b) => {
                out.push(format!("only kicad: {}", show(a)));
                i += 1;
            }
            (Some(a), None) => {
                out.push(format!("only kicad: {}", show(a)));
                i += 1;
            }
            (_, Some(b)) => {
                out.push(format!("only ours: {}", show(b)));
                j += 1;
            }
            (None, None) => unreachable!(),
        }
    }
    (out, ties)
}
