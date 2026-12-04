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
    let Some(mut s) = pic("route-hud") else { return };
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
fn the_card_sits_off_the_head_and_stays_put_while_the_heading_only_wavers() {
    let right = side(None, [10.0, 0.0]);
    assert!(right[0] < 0.0 && right[1] > 0.0, "heading right, the card is behind and below: {right:?}");
    let diagonal = side(None, [7.0, 7.0]);
    assert_eq!(diagonal[0] * 1.0 + diagonal[1] * 1.0, 0.0, "heading down-right, the card is across the track: {diagonal:?}");
    assert_eq!(side(Some(right), [10.0, 1.0]), right);
    assert_eq!(side(Some(right), [10.0, -1.0]), right);
    let left = side(Some(right), [-10.0, 0.0]);
    assert!(left[0] > 0.0, "reversing moves the card out of the way: {left:?}");
    let climbing = side(Some(right), [7.0, -7.0]);
    assert_eq!(climbing[0] * 7.0 - climbing[1] * 7.0, 0.0, "a card left on the incoming track moves across it: {climbing:?}");
    let smoothed = heading(&[[0.0, 0.0], [100.0, 0.0], [103.0, -3.0]]);
    assert!(smoothed[0] > 50.0 && smoothed[1] == -3.0, "a short last jog does not turn the heading: {smoothed:?}");
}

#[test]
fn a_differential_pair_reads_skew_and_does_not_ring_its_own_partner() {
    let Some(mut s) = pic("route-hud-pair") else { return };
    route::scene(&mut s, "pair");
    let meter = hud(&s).meter().expect("routing a pair has a meter").clone();
    assert!(meter.skew.is_some() && meter.pair_gap.is_some());
    assert!(meter.near.is_empty(), "the pair runs over empty board, so only its partner is near: {:?}", meter.near);
    let lines = lines(&s, hud(&s)).unwrap();
    assert!(lines.size.ends_with("gap") && lines.impedance.as_deref().is_some_and(|z| z.ends_with("diff")), "{} {:?}", lines.size, lines.impedance);
}
