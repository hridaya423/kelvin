use std::collections::BTreeMap;

use super::*;

const TILE_PX: f64 = 64.0;
const DEVICE_PX: [f64; 2] = [2880.0, 1744.0];
const SCALE: f64 = 2.0;
const MARGIN_POINTS: f64 = 24.0;

#[test]
#[ignore = "a one-off measurement on a large board: KELVIN_OCCUPANCY_BOARD=<file.kicad_pcb>"]
fn coverage_tiles_occupied_per_layer_and_slice_at_fit() {
    let Ok(path) = std::env::var("KELVIN_OCCUPANCY_BOARD") else { return };
    let board = kelvin_engine::pcb::parse_board(&std::fs::read_to_string(path).unwrap()).unwrap();
    let view = ViewOptions::default();
    let built = BoardScene::build(&board, &Inputs::default(), view, 1e-5);
    let scene = &built.scene;
    scene.build_hit_index();
    let far = V2::new(i32::MAX / 2, i32::MAX / 2);
    let handles = scene.query(V2::new(-far.x, -far.y), far);
    let boxes: Vec<(usize, (V2, V2))> = handles.iter().filter_map(|&h| Some((scene.shape_of(h).0 .0 as usize, scene.bounds(h)?))).collect();
    let (lo, hi) = boxes.iter().fold((V2::new(i32::MAX, i32::MAX), V2::new(i32::MIN, i32::MIN)), |(lo, hi), (_, (a, b))| (V2::new(lo.x.min(a.x), lo.y.min(a.y)), V2::new(hi.x.max(b.x), hi.y.max(b.y))));
    let room = [DEVICE_PX[0] / SCALE - 2.0 * MARGIN_POINTS, DEVICE_PX[1] / SCALE - 2.0 * MARGIN_POINTS];
    let size = [f64::from(hi.x) - f64::from(lo.x), f64::from(hi.y) - f64::from(lo.y)];
    let px_per_nm = (room[0] / size[0]).min(room[1] / size[1]) * SCALE;
    let centre = [(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0];
    let columns = (DEVICE_PX[0] / TILE_PX).ceil() as i64;
    let rows = (DEVICE_PX[1] / TILE_PX).ceil() as i64;
    let tile = |x: f64, y: f64| (((x - centre[0]) * px_per_nm + DEVICE_PX[0] / 2.0) / TILE_PX, ((y - centre[1]) * px_per_nm + DEVICE_PX[1] / 2.0) / TILE_PX);
    let mut per_layer: BTreeMap<usize, std::collections::BTreeSet<(i64, i64)>> = BTreeMap::new();
    for (layer, (a, b)) in &boxes {
        let (x0, y0) = tile(f64::from(a.x), f64::from(a.y));
        let (x1, y1) = tile(f64::from(b.x), f64::from(b.y));
        let tiles = per_layer.entry(*layer).or_default();
        for ty in (y0.floor() as i64).max(0)..=(y1.floor() as i64).min(rows - 1) {
            for tx in (x0.floor() as i64).max(0)..=(x1.floor() as i64).min(columns - 1) {
                tiles.insert((tx, ty));
            }
        }
    }
    let total = (columns * rows) as usize;
    let visible: Vec<usize> = scene.draw_order().into_iter().filter(|&l| scene.layers[l].style.visible && per_layer.contains_key(&l)).collect();
    let mut slices = Vec::new();
    for group in visible.chunks(4) {
        let union: std::collections::BTreeSet<(i64, i64)> = group.iter().flat_map(|l| per_layer[l].iter().copied()).collect();
        slices.push(union.len());
    }
    for l in &visible {
        eprintln!("layer {l}: {} of {total} tiles", per_layer[l].len());
    }
    let occupied: usize = slices.iter().sum();
    eprintln!("visible layers with shapes {}, slices {}, occupied slice tiles {occupied} of {} ({:.1} %)", visible.len(), slices.len(), slices.len() * total, 100.0 * occupied as f64 / (slices.len() * total) as f64);
    eprintln!("dense store {:.0} MB, tile store {:.0} MB", (slices.len() * total) as f64 * TILE_PX * TILE_PX * 4.0 / 1e6, occupied as f64 * TILE_PX * TILE_PX * 4.0 / 1e6);
}
