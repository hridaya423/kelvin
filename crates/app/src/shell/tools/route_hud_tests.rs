use kelvin_engine::geom::V2;
use serde_json::json;

use super::*;
use crate::shell::tools::smart_guides::tests::pic;
use crate::shell::tools::{Active, route};

fn hud(s: &State) -> &Hud {
    match &s.tools.active {
        Some(Active::Route(r)) => &r.hud,
        _ => panic!("the route tool is not active"),
    }
}

fn pads(s: &State) -> Vec<(V2, i32)> {
    let board = s.engine.as_ref().unwrap().design().pcb();
    board.footprints.iter().flat_map(|f| f.pads.iter().map(|p| (p.pos, p.net))).collect()
}

fn distance(a: V2, b: V2) -> f64 {
    f64::from(a.x - b.x).hypot(f64::from(a.y - b.y))
}

#[test]
fn the_meter_follows_the_head_and_names_the_copper_it_comes_near() {
    let mut s = pic("route-hud");
    route::scene(&mut s, "head");
    let (start, head) = match &s.tools.active {
        Some(Active::Route(r)) => (r.start_point().unwrap(), r.cursor_point().unwrap()),
        _ => panic!("the scene starts a route"),
    };
    let meter = hud(&s).meter().expect("routing has a meter").clone();
    let straight = distance(start, head);
    assert!(meter.length as f64 >= straight - 1000.0 && (meter.length as f64) < 2.0 * straight, "length {} for {straight} straight", meter.length);
    assert!(meter.width > 0 && meter.skew.is_none());
    let lines = lines(&s, hud(&s)).unwrap();
    assert!(lines.length.ends_with("mm"), "{}", lines.length);
    assert_eq!((meter.nets[0].length, lines.total), (meter.length, None), "the head reaches the other pad, so the router takes the old track out: the net is this route");
    let aside = V2::new(start.x + 2_500_000, start.y + 1_500_000);
    route::session_step(&mut s, "route.move", json!({ "at": [aside.x, aside.y] }), "Move").unwrap();
    let open = hud(&s).meter().unwrap().clone();
    let on_board: i64 = s.engine.as_ref().unwrap().design().pcb().tracks.iter().filter_map(|track| match track {
        kelvin_engine::pcb::track::BoardTrack::Track(track) if track.net == open.nets[0].code => Some(i64::from((track.end - track.start).euclidean_norm())),
        _ => None,
    }).sum();
    assert!(on_board > 0 && (open.nets[0].length - on_board - open.length).abs() < 1_000, "{} = {on_board} already there + {} drawn", open.nets[0].length, open.length);
    let said = super::lines(&s, hud(&s)).unwrap().total;
    assert!(said.as_deref().is_some_and(|total| total.starts_with("Whole net ")), "a net with other copper says its whole length: {said:?}");
    let lines = super::lines(&s, hud(&s)).unwrap();
    assert!(lines.impedance.as_deref().is_some_and(|z| z.starts_with('\u{2248}') && z.ends_with('\u{3a9}')), "{:?}", lines.impedance);
    assert!(lines.model.starts_with("Microstrip over "), "{}", lines.model);

    let own = pads(&s).into_iter().find(|(at, _)| distance(*at, start) < 1000.0).unwrap().1;
    let other = pads(&s)
        .into_iter()
        .filter(|(_, net)| *net != own && *net > 0)
        .map(|(at, _)| at)
        .min_by(|a, b| distance(*a, head).total_cmp(&distance(*b, head)))
        .unwrap();
    route::session_step(&mut s, "route.move", json!({ "at": [other.x, other.y] }), "Move").unwrap();
    let near = &hud(&s).meter().unwrap().near;
    let reach = hud(&s).meter().unwrap().near_reach;
    assert!(near.iter().any(|n| n.gap < reach && n.keep_out.iter().any(|o| o.len() > 3)), "a pad of another net under the pointer has a halo: {near:?}");

    route::session_step(&mut s, "route.cancel", json!({}), "Cancel").unwrap();
    assert!(hud(&s).meter().is_none(), "no meter once the route ends");
}

#[test]
fn a_differential_pair_reads_skew_and_does_not_ring_its_own_partner() {
    let mut s = pic("route-hud-pair");
    route::scene(&mut s, "pair");
    let meter = hud(&s).meter().expect("routing a pair has a meter").clone();
    assert!(meter.skew.is_some() && meter.pair_gap.is_some());
    assert!(meter.near.is_empty(), "the pair runs over empty board, so only its partner is near: {:?}", meter.near);
    let [p, n] = meter.nets.as_slice() else { panic!("a pair has two nets: {:?}", meter.nets) };
    assert_eq!(meter.skew, Some(p.length - n.length), "the skew keeps its sign");
    let lines = lines(&s, hud(&s)).unwrap();
    assert!(lines.size.ends_with("gap"), "{}", lines.size);
    assert_eq!((lines.impedance, lines.model.as_str()), (None, "No plane under the head"), "the fixture pads lie off the ground pour");
    let pair = lines.pair.expect("a pair names both lengths");
    assert!(pair.nets[0].starts_with("P ") && pair.nets[1].starts_with("N "), "{:?}", pair.nets);
}

#[test]
fn a_pair_continued_from_its_own_stubs_counts_them_in_both_net_lengths() {
    let mut s = pic("route-hud-stubs");
    route::scene(&mut s, "pair");
    let first = hud(&s).meter().expect("routing a pair has a meter").clone();
    let end = first.head_end;
    let fixed = s.engine.as_mut().unwrap().route_step("route.fix", &json!({ "at": [end.x, end.y] })).unwrap();
    assert!(fixed.applied.is_some(), "the router commits the fixed leg of a pair");
    let copper = |s: &State, code: i32| -> Vec<(V2, V2)> {
        s.engine.as_ref().unwrap().design().pcb().tracks.iter().filter_map(|track| match track {
            kelvin_engine::pcb::track::BoardTrack::Track(track) if track.net == code => Some((track.start, track.end)),
            _ => None,
        }).collect()
    };
    let stubs: Vec<i64> = first.nets.iter().map(|net| copper(&s, net.code).into_iter().map(|(a, b)| i64::from((b - a).euclidean_norm())).sum()).collect();
    let tip = copper(&s, first.nets[0].code).into_iter().flat_map(|(a, b)| [a, b]).max_by_key(|p| p.x).expect("a committed stub");
    s.engine.as_mut().unwrap().route_step("route.start", &json!({ "at": [tip.x, tip.y], "layer": "F.Cu", "mode": "walkaround", "diff_pair": true })).unwrap();
    route::session_step(&mut s, "route.move", json!({ "at": [tip.x + 6_000_000, tip.y] }), "Move").unwrap();
    let then = hud(&s).meter().expect("the pair routes on from its stubs").clone();
    assert!(then.length > 0, "new track is drawn");
    for (net, stub) in then.nets.iter().zip(&stubs) {
        assert!(*stub > 0 && net.length > stub + 1_000_000, "{}: {} with {stub} already there", net.name, net.length);
    }
    assert_eq!(then.skew, Some(then.nets[0].length - then.nets[1].length));
}

fn scene_pads(s: &State, meter: &RouteMeter, cursor: V2) -> (Vec<Rect>, Vec<Rect>) {
    let host = board::host(s).unwrap();
    let scene = &s.canvases[host.canvas].scene;
    let [x, y] = on_screen(s, cursor);
    let (a, b) = (world(s, [x - PADS_WITHIN, y - PADS_WITHIN]), world(s, [x + PADS_WITHIN, y + PADS_WITHIN]));
    let (lo, hi) = (V2::new(a.x.min(b.x), a.y.min(b.y)), V2::new(a.x.max(b.x), a.y.max(b.y)));
    let near = |(from, to): (V2, V2)| from.x <= hi.x && to.x >= lo.x && from.y <= hi.y && to.y >= lo.y;
    let (mut targets, mut pads) = (Vec::new(), Vec::new());
    for (f, footprint) in host.board.footprints.iter().enumerate().filter(|&(f, _)| board::footprint_shown(&host, f)) {
        for (p, pad) in footprint.pads.iter().enumerate() {
            let handles = host.pcb.handles(kelvin_render::pcb::ItemId::FpPad(f, p));
            let Some(bounds) = crate::shell::sheets::box_of(scene, handles).filter(|&bounds| near(bounds)) else { continue };
            let rect = spanned(screen(s, bounds.0), screen(s, bounds.1));
            if meter.nets.iter().any(|net| net.code > 0 && net.code == pad.net) { targets.push(rect) } else { pads.push(rect) }
        }
    }
    (targets, pads)
}

#[test]
fn the_card_keeps_clear_of_the_pads_of_the_board_model_and_reads_them_once_per_neighbourhood() {
    let mut s = pic("route-hud-pads");
    route::scene(&mut s, "head");
    let cursor = match &s.tools.active {
        Some(Active::Route(r)) => r.cursor_point().unwrap(),
        _ => panic!("the scene starts a route"),
    };
    let meter = hud(&s).meter().unwrap().clone();
    let got = around(&s, hud(&s), &meter, cursor, &[]);
    let (targets, pads) = scene_pads(&s, &meter, cursor);
    assert!(!got.pads.is_empty() && !got.targets.is_empty(), "the head starts on a pad among others: {} {}", got.pads.len(), got.targets.len());
    let same = |a: &[Rect], b: &[Rect]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.iter().zip(b).all(|(p, q)| (p - q).abs() <= 1.0));
    assert!(same(&got.targets, &targets) && same(&got.pads, &pads), "the pads of the model are the pads drawn:\n{:?}\n{:?}\n{:?}\n{:?}", got.targets, targets, got.pads, pads);

    let read = hud(&s).pads.borrow().around;
    around(&s, hud(&s), &meter, V2::new(cursor.x + 1_000, cursor.y), &[]);
    assert_eq!(hud(&s).pads.borrow().around, read, "a step inside the neighbourhood reads no pads again");
    around(&s, hud(&s), &meter, V2::new(cursor.x + 100_000_000, cursor.y), &[]);
    assert_ne!(hud(&s).pads.borrow().around, read, "a new neighbourhood reads the pads near it");
}

#[test]
fn the_card_counts_the_newer_floating_panels_as_obstacles() {
    for key in ["agent-bar", "assembly", "plugin", "ghost-drc", "sync", "bom"] {
        assert!(FLOATING.contains(&key), "{key}");
    }
}

fn crowded() -> kelvin_engine::core::Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-hud-index-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let footprints: String = (0..500)
        .map(|f| {
            let pads: String = (0..20).map(|p| format!("(pad \"{}\" smd rect (at {} {}) (size 0.6 0.9) (layers \"F.Cu\") (uuid \"{f:08x}-0000-4000-8000-{:012x}\"))", p + 1, f64::from(p % 10) * 0.8, f64::from(p / 10) * 2.0, p + 1)).collect();
            format!("(footprint \"U\" (layer \"F.Cu\") (uuid \"{f:08x}-1111-4000-8000-000000000000\") (at {} {}) {pads})", 20.0 + f64::from(f % 25) * 9.0, 20.0 + f64::from(f / 25) * 6.0)
        })
        .collect();
    let file = dir.join("t.kicad_pcb");
    std::fs::write(&file, format!("(kicad_pcb (version 20260206) (generator \"pcbnew\") (generator_version \"10.0\") (general (thickness 1.6)) (paper \"A4\") (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user)) (net 0 \"\") {footprints})")).unwrap();
    kelvin_engine::core::Engine::open(&file).unwrap()
}

fn scanned_by_hand(board: &Board, around: Neighbourhood) -> Vec<(usize, (V2, V2), i32)> {
    let (lo, hi) = ((around.cell.0 - 1) * around.size, (around.cell.0 + 2) * around.size);
    let (top, bottom) = ((around.cell.1 - 1) * around.size, (around.cell.1 + 2) * around.size);
    let side = |p: V2| if around.flipped { V2::new(-p.x, p.y) } else { p };
    let mut found = Vec::new();
    for (f, footprint) in board.footprints.iter().enumerate() {
        for pad in &footprint.pads {
            let b = pad_bbox(pad, board.design.max_error);
            let (a, c) = (side(V2::new(b.left(), b.top())), side(V2::new(b.right(), b.bottom())));
            let (from, to) = (V2::new(a.x.min(c.x), a.y.min(c.y)), V2::new(a.x.max(c.x), a.y.max(c.y)));
            if i64::from(from.x) < hi && i64::from(to.x) >= lo && i64::from(from.y) < bottom && i64::from(to.y) >= top {
                found.push((f, (from, to), pad.net));
            }
        }
    }
    found
}

#[test]
fn the_indexed_pads_near_the_head_are_those_of_a_scan_of_every_pad() {
    let engine = crowded();
    let board = engine.design().pcb();
    assert_eq!(board.footprints.iter().map(|footprint| footprint.pads.len()).sum::<usize>(), 10_000);
    for (flipped, size) in [(false, 4_000_000), (true, 4_000_000), (false, 70_000_000)] {
        let mut near = NearPads::default();
        let mut found = 0;
        let across = if flipped { -120_000_000 } else { 120_000_000 };
        let middle = (i64::div_euclid(across, size), 80_000_000 / size);
        for dx in -1..=1 {
            for dy in -1..=1 {
                let around = Neighbourhood { board: 1, revision: 1, flipped, size, cell: (middle.0 + dx, middle.1 + dy) };
                near.refresh(board, around);
                assert_eq!(near.pads, scanned_by_hand(board, around), "flipped {flipped}, cell {dx} {dy}");
                found += near.pads.len();
            }
        }
        assert!(found > 0, "flipped {flipped}: the cells hold pads");
        if size == 4_000_000 {
            assert!(near.looked_at < 9 * 1_000, "9 cells looked at {} pads, a scan of each would look at 90000", near.looked_at);
        }
    }
}
