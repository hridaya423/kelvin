use std::time::Instant;

use kelvin_engine::vcs::diff::{diff_boards, resolve_pair, DocKind};

use super::{inputs, view_options, BoardViews, DiffColors};
use crate::pcb::paint::view_scale;
use crate::{render_timings, Camera};

const SIZE: (u32, u32) = (2880, 1800);
const STILL: u32 = 6;
const PANNED: u32 = 6;

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

#[test]
#[ignore = "times the boards that KELVIN_SWITCH_BOARDS names as older;newer"]
fn switching_between_two_built_versions() {
    let boards = std::env::var("KELVIN_SWITCH_BOARDS").expect("KELVIN_SWITCH_BOARDS names two board files");
    let files: Vec<String> = boards.split(';').map(str::to_owned).collect();
    let started = Instant::now();
    let pair = resolve_pair(DocKind::Board, &files, &std::env::current_dir().expect("a working folder")).expect("two board files");
    let (before, after) = (pair.before.board().expect("the older board"), pair.after.board().expect("the newer board"));
    eprintln!("read {:.0} ms", ms(started));
    let started = Instant::now();
    let diff = diff_boards(&before, &after);
    eprintln!("compare {:.0} ms, {} entries", ms(started), diff.entries.len());
    let started = Instant::now();
    let views = BoardViews::build((&before, &inputs(&before)), (&after, &inputs(&after)), &diff, &view_options(false), DiffColors::porcelain(), 1600.0 / 100_000_000.0);
    eprintln!("scenes {:.0} ms", ms(started));
    let whole = Camera::fit(views.extent.0, views.extent.1, SIZE, 40.0);
    let near = Camera { pixels_per_nm: whole.pixels_per_nm * 8.0, ..whole };
    for (side, mut drawing) in [("before", views.before), ("after", views.after)] {
        for (zoom, camera) in [("whole board", whole), ("8x", near)] {
            let panned = (1..=PANNED).map(|step| Camera { center: [camera.center[0] + f64::from(step) * 40.0 / camera.pixels_per_nm, camera.center[1]], ..camera });
            let frames: Vec<(Camera, (u32, u32))> = (0..STILL).map(|_| camera).chain(panned).map(|camera| (camera, SIZE)).collect();
            drawing.scene.lod_scale = view_scale(camera.pixels_per_nm) as f32;
            let timings = render_timings(&mut drawing.scene, &frames, false, &mut |_, _| {});
            let walls = |from: u32, to: u32| median(timings[from as usize..to as usize].iter().map(|timing| timing.wall).collect());
            eprintln!("{side}, {zoom}: first {:.1} ms, unmoved {:.1} ms, moved {:.1} ms", timings[0].wall, walls(1, STILL), walls(STILL, STILL + PANNED));
        }
    }
}
