use std::time::Instant;

use serde_json::json;

use super::*;
use crate::kiid::Kiid;
use crate::pcb::track::BoardTrack;

use super::super::scene::Scene;

fn ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1e3
}

fn apply(engine: &mut Engine, call: serde_json::Value) {
    let calls: Vec<crate::core::Call> = serde_json::from_value(json!([call])).unwrap();
    let calls = engine.ax().resolve(&calls).unwrap();
    engine.apply_batch(&calls).unwrap();
}

fn middle_track(engine: &Engine, skip: usize) -> Kiid {
    let tracks: Vec<Kiid> = engine.ax().board().unwrap().tracks.iter().filter(|track| matches!(track, BoardTrack::Track(_))).map(BoardTrack::uuid).collect();
    tracks[tracks.len() / 2 + skip]
}

#[test]
#[ignore = "profile: KELVIN_PROFILE_BOARD=<demo>:<stem> KELVIN_DRC_TRACE=1 cargo test --profile perf -p kelvin-engine --lib -- --ignored --nocapture a_profile_of_one_edit"]
fn a_profile_of_one_edit() {
    let spec = std::env::var("KELVIN_PROFILE_BOARD").unwrap_or_else(|_| "cm5_minima:CM5_MINIMA_3".to_string());
    let (project, stem) = spec.split_once(':').unwrap();
    let mut engine = Engine::open(&copied(project, stem)).unwrap();
    let started = Instant::now();
    let input = engine.ax().scene_input().unwrap();
    eprintln!("== scene input: {:.1} ms", ms(started));
    let started = Instant::now();
    let mut base = Scene::of(input, None);
    eprintln!("== full scene: {:.1} ms, {} markers", ms(started), base.global.len() + base.local.len());
    let steps = std::env::var("KELVIN_PROFILE_STEPS").ok().and_then(|steps| steps.parse().ok()).unwrap_or(4usize);
    for step in 0..steps {
        let track = middle_track(&engine, step * 7);
        apply(&mut engine, json!({ "command": "item.move", "args": { "ids": [format!("id:{track}")], "dx": "0.1mm", "dy": "0.05mm" } }));
        let started = Instant::now();
        let input = engine.ax().scene_input().unwrap();
        let input_ms = ms(started);
        let started = Instant::now();
        let scene = Scene::of(input, Some(&base));
        eprintln!("== step {step}: input {input_ms:.1} ms, scene {:.1} ms, dirty {:?}", ms(started), scene.dirty());
        base = scene;
    }
}
