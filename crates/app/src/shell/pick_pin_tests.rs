use std::path::Path;

use kelvin_engine::geom::V2;
use kelvin_engine::pcb::track::BoardTrack;

use super::{State, View, open};

const BOARDS: [(&str, &str, usize, u64); 3] = [
    ("pic_programmer", "pic_programmer/pic_programmer.kicad_pro", 2947, 0xf80f_0849_32fd_317d),
    ("video", "video/video.kicad_pro", 5253, 0x278b_acda_e5ad_6075),
    ("jetson", "jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pro", 6289, 0xc4e4_08dd_49b5_1a5d),
];

fn opened(project: &str) -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(crate::test_ref::demo_for("pick-pin", project)), s.look(), None).unwrap());
    s.set_view(View::Board);
    while s.connecting.is_some() {
        s.take_connected();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    s
}

fn probe_points(s: &State, cap: usize) -> Vec<V2> {
    let pcb = s.pcb.as_ref().unwrap();
    let board = pcb.board();
    let boxes: Vec<(V2, V2)> = (0..board.footprints.len()).filter_map(|f| pcb.footprint_box(f, true)).collect();
    let lo = V2::new(boxes.iter().map(|b| b.0.x).min().unwrap(), boxes.iter().map(|b| b.0.y).min().unwrap());
    let hi = V2::new(boxes.iter().map(|b| b.1.x).max().unwrap(), boxes.iter().map(|b| b.1.y).max().unwrap());
    let grid = (0..40).flat_map(|i| (0..28).map(move |j| V2::new(lo.x + (hi.x - lo.x) / 39 * i, lo.y + (hi.y - lo.y) / 27 * j)));
    let centers = boxes.iter().map(|&(a, b)| V2::new((a.x + b.x) / 2, (a.y + b.y) / 2));
    let pads: Vec<V2> = board.footprints.iter().flat_map(|fp| fp.pads.iter().map(|pad| pad.pos)).collect();
    let tracks: Vec<V2> = board.tracks.iter().filter_map(|t| if let BoardTrack::Track(t) = t { Some(V2::new((t.start.x + t.end.x) / 2, (t.start.y + t.end.y) / 2)) } else { None }).collect();
    let stride = |all: &[V2], keep: usize| all.iter().copied().step_by((all.len() / keep.max(1)).max(1)).collect::<Vec<_>>();
    grid.chain(centers).chain(stride(&pads, cap / 2)).chain(stride(&tracks, cap / 3)).collect()
}

fn picks_at(s: &State, points: &[V2]) -> Vec<String> {
    let listed = |c: &[super::tools::select::Candidate]| c.iter().map(|c| format!("{} {}", c.id, c.label)).collect::<Vec<_>>();
    points
        .iter()
        .flat_map(|&at| [1000.0, 100_000.0].map(|accuracy| (at, accuracy)))
        .map(|(at, accuracy)| {
            let picked = super::tools::board::point(s, at, accuracy, super::tools::Modifiers::default());
            format!("{at:?} {accuracy}: {:?} / {:?}", listed(&picked.kept), listed(&picked.more))
        })
        .collect()
}

fn digest(lines: &[String]) -> u64 {
    lines.iter().flat_map(|line| line.bytes().chain(std::iter::once(b'\n'))).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn a_click_on_pic_programmer_video_and_jetson_picks_the_items_it_picked_before_the_pick_geometry_changed() {
    let mut found = Vec::new();
    for (name, project, _, _) in BOARDS {
        let mut s = opened(project);
        let points = probe_points(&s, 1500);
        let started = std::time::Instant::now();
        let cold = picks_at(&s, &points);
        let cold_ms = started.elapsed().as_secs_f64() * 1000.0;
        s.pcb.as_mut().unwrap().complete_pick_data();
        let started = std::time::Instant::now();
        let filled = picks_at(&s, &points);
        let filled_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(cold, filled, "{name}: a click picks as a complete pick fill does");
        let hits = filled.iter().filter(|line| !line.contains(": [] / []")).count();
        eprintln!("pick pin {name}: points {} lines {} hits {hits} digest {:#018x} cold {cold_ms:.0} ms filled {filled_ms:.0} ms", points.len(), filled.len(), digest(&filled));
        assert!(hits > filled.len() / 20, "{name}: the probe points reach items");
        found.push((name, hits, digest(&filled)));
    }
    for ((name, _, expected_hits, expected_digest), (_, hits, digest)) in BOARDS.into_iter().zip(found) {
        assert_eq!((hits, digest), (expected_hits, expected_digest), "{name}: the picks of every probe point");
    }
}
