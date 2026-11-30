use std::path::Path;
use std::time::Instant;

use kelvin_engine::geom::V2;
use rune::{Mods, Tx};

use super::super::{pointer_snapped, world};
use crate::shell::{BOARD, State, View, open};

const JETSON: &str = "D:/kelvin/shell/projects/jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pro";

fn dragging(path: &str) -> Option<State> {
    Path::new(path).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(path), s.look(), None).unwrap());
    s.canvases[BOARD].set_viewport([1440.0, 900.0]);
    s.set_view(View::Board);
    super::super::bench_drag_scene(&mut s);
    Some(s)
}

fn circle(k: usize, n: usize) -> [f32; 2] {
    let a = k as f32 / n as f32 * std::f32::consts::TAU;
    [720.0 + 150.0 * a.cos(), 450.0 + 150.0 * a.sin()]
}

fn pct(mut v: Vec<f64>, q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((q / 100.0) * (v.len() - 1) as f64).round() as usize]
}

#[test]
#[ignore = "opens the jetson project; prints the parts of a drag frame"]
fn the_parts_of_a_drag_frame_on_jetson() {
    let Some(mut s) = dragging(JETSON) else { return };
    let n = 240;
    let (mut moved, mut cursor, mut anchors, mut hover) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..n {
        let point = circle(k, n);
        s.ui.pointer = Some(point);
        let t = Instant::now();
        super::super::moved(&mut s, point, &mut Tx::default());
        moved.push(t.elapsed().as_secs_f64() * 1e3);
        let t = Instant::now();
        let _ = pointer_snapped(&s);
        cursor.push(t.elapsed().as_secs_f64() * 1e3);
        let at = world(&s, point);
        let half = (super::SNAP_SIZE * super::super::per_point(&s) / 2.0) as i32;
        let t = Instant::now();
        let _ = super::board_anchors(&s, V2::new(at.x - half, at.y - half), V2::new(at.x + half, at.y + half), &|_| true);
        anchors.push(t.elapsed().as_secs_f64() * 1e3);
        let t = Instant::now();
        let _ = super::construction::hover_batch(&s, at, &|_| true);
        hover.push(t.elapsed().as_secs_f64() * 1e3);
    }
    let _ = Mods::default();
    for (name, v) in [("moved", moved), ("cursor snap", cursor), ("anchors", anchors), ("hover", hover)] {
        eprintln!("{name}: p50 {:.3} p95 {:.3} max {:.3} ms", pct(v.clone(), 50.0), pct(v.clone(), 95.0), pct(v, 100.0));
    }
}
