use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;
use std::fs;

use kelvin_engine::geom::shape_poly_set::{ShapePolySet, Threads};
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::layer::{Lset, PcbLayerId};
use kelvin_engine::pcb::{self};

fn read_board(path: &str) -> Result<Board, String> {
    fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|s| pcb::parse_board(&s).map_err(|e| e.to_string()))
}

fn fill_jobs(board: &Board) -> Vec<(usize, PcbLayerId, usize)> {
    let mut jobs = Vec::new();
    for (zi, zone) in board.zones.iter().enumerate() {
        for layer in board.enabled_layers.and(zone.layers).and(Lset::all_cu()).seq() {
            let points = zone.fills.get(&layer).map_or(0, |fill| fill.outlines.iter().map(|o| o.points.len()).sum());
            jobs.push((zi, layer, points));
        }
    }
    jobs
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn triangles_text(text: &mut String, poly: &ShapePolySet) {
    let _ = writeln!(text, "polys {}", poly.triangulated_poly_count());
    for index in 0..poly.triangulated_poly_count() as i32 {
        let tri = poly.triangulated_polygon(index);
        let mut body = String::new();
        for v in tri.vertices() {
            let _ = write!(body, "{} {};", v.x, v.y);
        }
        for t in tri.triangles() {
            let _ = write!(body, "{} {} {};", t.a, t.b, t.c);
        }
        let _ = writeln!(text, "poly {index} source {} vertices {} triangles {} hash {:016x}", tri.get_source_outline_index(), tri.get_vertex_count(), tri.get_triangle_count(), fnv(&body));
    }
}

pub fn digest(args: &[&str]) -> ExitCode {
    let (unpartitioned, args) = match args {
        ["--unpartitioned", rest @ ..] => (true, rest),
        rest => (false, rest),
    };
    let [out, boards @ ..] = args else {
        eprintln!("usage: xtask triangulation-digest [--unpartitioned] <out-dir> <board.kicad_pcb>...");
        return ExitCode::FAILURE;
    };
    let out = PathBuf::from(out);
    if let Err(e) = fs::create_dir_all(&out) {
        eprintln!("{}: {e}", out.display());
        return ExitCode::FAILURE;
    }
    let mut failed = false;
    let memo = crate::zones::gate_memo();
    for board_path in boards {
        let board = match read_board(board_path) {
            Ok(board) => board,
            Err(e) => {
                println!("ERROR {board_path}: {e}");
                failed = true;
                continue;
            }
        };
        let mut text = String::new();
        let started = Instant::now();
        let mut slowest = (0.0f64, 0usize);
        for (zi, layer, points) in fill_jobs(&board) {
            for partition in [true, false] {
                if !partition && !unpartitioned {
                    continue;
                }
                let mut poly = board.zones[zi].fill_poly_set(layer);
                let fill_started = Instant::now();
                poly.cache_triangulation_memo(partition, false, Threads::Pool, memo.as_ref());
                let seconds = fill_started.elapsed().as_secs_f64();
                if memo.is_some() {
                    let mut warm = board.zones[zi].fill_poly_set(layer);
                    warm.cache_triangulation_memo(partition, false, Threads::Pool, memo.as_ref());
                    let (mut cold_text, mut warm_text) = (String::new(), String::new());
                    triangles_text(&mut cold_text, &poly);
                    triangles_text(&mut warm_text, &warm);
                    if cold_text != warm_text || poly.is_triangulation_up_to_date() != warm.is_triangulation_up_to_date() {
                        println!("ERROR {board_path}: zone {zi} layer {layer:?}: the triangulation from the memo differs from the computed one");
                        failed = true;
                    }
                }
                if seconds > slowest.0 {
                    slowest = (seconds, points);
                }
                let _ = writeln!(text, "zone {zi} layer {layer:?} partition {partition} points {points} valid {}", poly.is_triangulation_up_to_date());
                triangles_text(&mut text, &poly);
            }
        }
        let seconds = started.elapsed().as_secs_f64();
        let name = PathBuf::from(board_path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if let Err(e) = fs::write(out.join(format!("{name}.txt")), &text) {
            println!("ERROR {board_path}: {e}");
            failed = true;
        }
        println!("{:016x} {seconds:.3} s slowest {:.3} s ({} points) {name}", fnv(&text), slowest.0, slowest.1);
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

pub fn time(args: &[&str]) -> ExitCode {
    let (board_path, runs, rank) = match args {
        [board] => (*board, 3, 0),
        [board, runs] => (*board, runs.parse().unwrap_or(3), 0),
        [board, runs, rank] => (*board, runs.parse().unwrap_or(3), rank.parse().unwrap_or(0)),
        _ => {
            eprintln!("usage: xtask triangulation-time <board.kicad_pcb> [runs] [rank of the fill by size]");
            return ExitCode::FAILURE;
        }
    };
    let board = match read_board(board_path) {
        Ok(board) => board,
        Err(e) => {
            println!("ERROR {board_path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut jobs = fill_jobs(&board);
    jobs.sort_by_key(|&(_, _, points)| std::cmp::Reverse(points));
    let Some(&(zi, layer, points)) = jobs.get(rank) else {
        println!("ERROR {board_path}: no fill of rank {rank}");
        return ExitCode::FAILURE;
    };
    for run in 0..runs {
        let mut poly = board.zones[zi].fill_poly_set(layer);
        let started = Instant::now();
        poly.cache_triangulation(true, false);
        println!("run {run} zone {zi} layer {layer:?} points {points} outlines {} triangulated {} {:.3} s", poly.outline_count(), poly.triangulated_poly_count(), started.elapsed().as_secs_f64());
    }
    ExitCode::SUCCESS
}
