use std::time::Instant;

use kelvin_engine::geom::V2;
use kelvin_render::pcb::paint::board_outline_loops;
use kelvin_render::pcb::{BoardScene, Inputs, ViewOptions};
use kelvin_render::{render_timings, Camera};

const USAGE: &str = "usage: pcb_bench <board.kicad_pcb> [--size WxH] [--frames N] [--zoom F (fit zoom times F, centred)] [--pan PX (camera moves by PX on every other frame; 0 draws a still view)] [--builds N] [--digest out.txt (write the scene digest and skip the GPU)]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(input) = args.first() else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let mut size = (1440u32, 900u32);
    let mut frames = 30usize;
    let mut zoom = 1.0f64;
    let mut build_count = 2usize;
    let mut digest_path: Option<String> = None;
    let mut pan = 1.0f64;
    let mut i = 1;
    while i < args.len() {
        let value = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--size" => {
                let (w, h) = value.split_once('x').expect("--size WxH");
                size = (w.parse().expect("width"), h.parse().expect("height"));
            }
            "--frames" => frames = value.parse().expect("--frames N"),
            "--zoom" => zoom = value.parse().expect("--zoom F"),
            "--builds" => build_count = value.parse().expect("--builds N"),
            "--digest" => digest_path = Some(value),
            "--pan" => pan = value.parse().expect("--pan PX"),
            other => panic!("unknown option {other}\n{USAGE}"),
        }
        i += 2;
    }
    if digest_path.is_none() {
        println!("adapters: {}", kelvin_render::adapter_names().join("; "));
    }
    let started = Instant::now();
    let text = std::fs::read_to_string(input).expect("read board");
    let mut board = kelvin_engine::pcb::parse_board(&text).expect("parse board");
    let parse_ms = started.elapsed().as_secs_f64() * 1e3;
    let started = Instant::now();
    let connectivity = kelvin_engine::pcb::connectivity::build_connectivity(&mut board);
    let connectivity_ms = started.elapsed().as_secs_f64() * 1e3;
    let inputs = Inputs::from_connectivity(&board, &connectivity);
    let pts: Vec<V2> = board_outline_loops(&board, board.design.max_error).into_iter().flatten().collect();
    let lo = pts.iter().fold(V2::new(i32::MAX, i32::MAX), |m, p| V2::new(m.x.min(p.x), m.y.min(p.y)));
    let hi = pts.iter().fold(V2::new(i32::MIN, i32::MIN), |m, p| V2::new(m.x.max(p.x), m.y.max(p.y)));
    let mut camera = Camera::fit(lo, hi, size, 24.0);
    camera.pixels_per_nm *= zoom;
    let options = ViewOptions::default();
    let mut builds = Vec::new();
    let mut built = None;
    for _ in 0..=build_count.max(2) {
        drop(built.take());
        let started = Instant::now();
        built = Some(BoardScene::build(&board, &inputs, options.clone(), camera.pixels_per_nm));
        builds.push(started.elapsed().as_secs_f64() * 1e3);
    }
    builds.remove(0);
    let scene = built.expect("a scene is built");
    if let Some(path) = digest_path {
        let started = Instant::now();
        scene.scene.build_hit_index();
        let hit_index_ms = started.elapsed().as_secs_f64() * 1e3;
        let mut text: String = scene.digest().iter().enumerate().map(|(k, h)| format!("{k} {h:016x}\n")).collect();
        text.push_str(&format!("layers {} primitives {}\n", scene.scene.layer_count(), scene.scene.primitive_count()));
        std::fs::write(&path, text).expect("write digest");
        let mut sorted = builds.clone();
        sorted.sort_by(f64::total_cmp);
        println!(
            "parse {parse_ms:.0} ms, connectivity {connectivity_ms:.0} ms, builds {builds:.0?} ms, p50 {:.0} ms, hit index {hit_index_ms:.0} ms, {} layers, {} primitives",
            sorted[sorted.len() / 2],
            scene.scene.layer_count(),
            scene.scene.primitive_count()
        );
        return;
    }
    let mut times = render_timings(&scene.scene, &camera, size, frames, pan);
    times.remove(0);
    let median = |pick: &dyn Fn(&(f64, f64, Option<f64>, f64, Option<f64>)) -> Option<f64>| {
        let mut values: Vec<f64> = times.iter().filter_map(pick).collect();
        values.sort_by(f64::total_cmp);
        values.get(values.len() / 2).copied()
    };
    let show = |value: Option<f64>| value.map_or("n/a".to_string(), |v| format!("{v:.2}"));
    println!(
        "parse {parse_ms:.0} ms, connectivity {connectivity_ms:.0} ms, build {:.0} / {:.0} ms, {} layers, {} primitives; encode p50 {} ms, submitted p50 {} ms, wall p50 {} ms, GPU p50 {} ms (layers {} ms) at {}x{} zoom {zoom} pan {pan}",
        builds[0],
        builds[1],
        scene.scene.layer_count(),
        scene.scene.primitive_count(),
        show(median(&|t| Some(t.0))),
        show(median(&|t| Some(t.3))),
        show(median(&|t| Some(t.1))),
        show(median(&|t| t.2)),
        show(median(&|t| t.4)),
        size.0,
        size.1
    );
}
