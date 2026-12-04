use std::collections::{BTreeSet, HashMap};

use crate::font::strings::unescape_string;
use crate::geom::V2;
use crate::geom::convex_hull::build_convex_hull;
use crate::pcb::board::Board;
use crate::pcb::drc::dp_suffix::match_dp_suffix;
use crate::pcb::footprint::Footprint;
use crate::pcb::track::BoardTrack;

use super::rails::Rails;
use super::super::geometry::arc_points;
use super::{CRYSTAL_LOOP_MM2, CRYSTAL_REACH_MM, PAIR_SKEW_MM, Pass, Raw, Severity, distance_mm, letters, round, track_length_mm};

const COUPLED_SHARE: f64 = 0.5;
const COUPLED_GAP_WIDTHS: f64 = 4.0;
const COUPLED_GAP_MM: f64 = 0.6;
const COUPLED_STEP_MM: f64 = 0.25;

fn is_crystal(footprint: &Footprint, rails: &Rails) -> bool {
    let library = footprint.fpid.format().to_ascii_lowercase();
    let named = letters(footprint.reference()) == "Y" || library.contains("crystal");
    named && !library.contains("oscillator") && !footprint.pads.iter().any(|pad| rails.is_power(pad.net))
}

fn hull_area_mm2(points: &[V2]) -> f64 {
    let mut hull = Vec::new();
    build_convex_hull(&mut hull, points);
    let twice: f64 = hull.iter().zip(hull.iter().cycle().skip(1)).map(|(a, b)| f64::from(a.x) * f64::from(b.y) - f64::from(b.x) * f64::from(a.y)).sum();
    (twice / 2.0).abs() / 1e12
}

pub(super) fn crystals(board: &Board, rails: &Rails) -> Pass {
    let mut looked_at = 0;
    let mut found = Vec::new();
    for crystal in board.footprints.iter().filter(|footprint| is_crystal(footprint, rails)) {
        let nets: BTreeSet<i32> = crystal.pads.iter().map(|pad| pad.net).filter(|&net| net > 0 && !rails.is_ground(net)).collect();
        if nets.len() != 2 {
            continue;
        }
        let mut loop_points: Vec<V2> = crystal.pads.iter().filter(|pad| nets.contains(&pad.net)).map(|pad| pad.pos).collect();
        let mut drivers: Vec<(String, V2, i32)> = Vec::new();
        let mut load_caps = Vec::new();
        for other in board.footprints.iter().filter(|other| other.uuid != crystal.uuid) {
            let on: Vec<_> = other.pads.iter().filter(|pad| nets.contains(&pad.net)).collect();
            if on.is_empty() {
                continue;
            }
            match letters(other.reference()).as_str() {
                "C" if other.pads.len() == 2 && other.pads.iter().any(|pad| rails.is_ground(pad.net)) => {
                    load_caps.push(other.reference().to_owned());
                    loop_points.extend(other.pads.iter().map(|pad| pad.pos));
                }
                "R" | "C" => loop_points.extend(on.iter().map(|pad| pad.pos)),
                _ => {
                    for pad in on {
                        drivers.push((other.reference().to_owned(), pad.pos, pad.net));
                        loop_points.push(pad.pos);
                    }
                }
            }
        }
        if drivers.is_empty() {
            continue;
        }
        looked_at += 1;
        let reach = crystal
            .pads
            .iter()
            .filter(|pad| nets.contains(&pad.net))
            .filter_map(|pad| drivers.iter().filter(|driver| driver.2 == pad.net).map(|driver| distance_mm(pad.pos, driver.1)).min_by(f64::total_cmp))
            .fold(0.0, f64::max);
        let area = hull_area_mm2(&loop_points);
        let vias: usize = nets.iter().map(|&net| track_length_mm(board, net).1).sum();
        let driver = drivers[0].0.clone();
        let mut items = vec![crystal.reference().to_owned(), driver.clone()];
        items.extend(load_caps.iter().cloned());
        if area > CRYSTAL_LOOP_MM2 || reach > CRYSTAL_REACH_MM {
            let mut detail = format!("loop of {} with {driver} and its load capacitors spans {} mm2 (limit {CRYSTAL_LOOP_MM2}); {driver}'s pin is {} mm away (limit {CRYSTAL_REACH_MM})", crystal.reference(), round(area, 1), round(reach, 1));
            if vias > 0 {
                detail.push_str(&format!("; the crystal nets pass {}", super::count(vias, "via")));
            }
            found.push(Raw::new(Severity::Warning, crystal.pos, items.clone(), detail));
        }
        if load_caps.is_empty() {
            found.push(Raw::new(Severity::Info, crystal.pos, items, format!("no load capacitor joins {}'s pins to ground; right only if {driver} has internal load capacitance", crystal.reference())));
        }
    }
    Pass { looked_at, found }
}

pub(super) fn pairs(board: &Board) -> Pass {
    let codes: HashMap<&str, i32> = board.nets.iter().enumerate().skip(1).map(|(code, name)| (name.as_str(), code as i32)).collect();
    let mut seen = BTreeSet::new();
    let mut looked_at = 0;
    let mut found = Vec::new();
    for (code, name) in board.nets.iter().enumerate().skip(1) {
        let (polarity, complement, _) = match_dp_suffix(name);
        if polarity != 1 {
            continue;
        }
        let Some(&other) = codes.get(complement.as_str()) else { continue };
        let positive = code as i32;
        if !seen.insert((positive, other)) {
            continue;
        }
        let (p_length, p_vias) = track_length_mm(board, positive);
        let (n_length, n_vias) = track_length_mm(board, other);
        if p_length == 0.0 || n_length == 0.0 || coupled_share(board, positive, other) < COUPLED_SHARE {
            continue;
        }
        looked_at += 1;
        let skew = (p_length - n_length).abs();
        let (p_name, n_name) = (unescape_string(name), unescape_string(&complement));
        let at = middle_of_longest(board, if p_length < n_length { positive } else { other });
        if skew > PAIR_SKEW_MM {
            let mut detail = format!("{p_name} is {} mm, {n_name} {} mm: skew {} mm (limit {PAIR_SKEW_MM})", round(p_length, 2), round(n_length, 2), round(skew, 2));
            if p_vias != n_vias {
                detail.push_str(&format!("; vias {p_vias} and {n_vias}"));
            }
            found.push(Raw::new(Severity::Warning, at, vec![p_name, n_name], detail));
        } else if p_vias != n_vias {
            found.push(Raw::new(Severity::Info, at, vec![p_name.clone(), n_name.clone()], format!("{p_name} passes {} and {n_name} {n_vias}; lengths match within {} mm", super::count(p_vias, "via"), round(skew, 2))));
        }
    }
    Pass { looked_at, found }
}

fn segments(board: &Board, net: i32) -> Vec<(V2, V2, i32)> {
    let mut out = Vec::new();
    for track in &board.tracks {
        let BoardTrack::Track(track) = track else { continue };
        if track.net != net {
            continue;
        }
        let points = match track.mid {
            Some(mid) => arc_points(track.start, mid, track.end),
            None => vec![track.start, track.end],
        };
        out.extend(points.windows(2).map(|pair| (pair[0], pair[1], track.width)));
    }
    out
}

fn point_segment_mm(p: V2, a: V2, b: V2) -> f64 {
    let (px, py, ax, ay, bx, by) = (f64::from(p.x), f64::from(p.y), f64::from(a.x), f64::from(a.y), f64::from(b.x), f64::from(b.y));
    let (dx, dy) = (bx - ax, by - ay);
    let length = dx * dx + dy * dy;
    let t = if length == 0.0 { 0.0 } else { (((px - ax) * dx + (py - ay) * dy) / length).clamp(0.0, 1.0) };
    (ax + t * dx - px).hypot(ay + t * dy - py) / 1e6
}

fn coupled_share(board: &Board, positive: i32, negative: i32) -> f64 {
    let (mine, theirs) = (segments(board, positive), segments(board, negative));
    let (mut near, mut all) = (0usize, 0usize);
    for &(a, b, width) in &mine {
        let reach = (COUPLED_GAP_WIDTHS * f64::from(width) / 1e6).max(COUPLED_GAP_MM);
        let steps = (distance_mm(a, b) / COUPLED_STEP_MM).ceil().max(1.0) as i32;
        for k in 0..=steps {
            let t = f64::from(k) / f64::from(steps);
            let p = V2::new(a.x + (f64::from(b.x - a.x) * t) as i32, a.y + (f64::from(b.y - a.y) * t) as i32);
            all += 1;
            if theirs.iter().any(|&(c, d, _)| point_segment_mm(p, c, d) <= reach) {
                near += 1;
            }
        }
    }
    if all == 0 { 0.0 } else { near as f64 / all as f64 }
}

fn middle_of_longest(board: &Board, net: i32) -> V2 {
    board
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Track(track) if track.net == net => Some(track),
            _ => None,
        })
        .max_by_key(|track| (i64::from(track.end.x - track.start.x)).pow(2) + (i64::from(track.end.y - track.start.y)).pow(2))
        .map_or(V2::ZERO, |track| track.mid.unwrap_or(V2::new(track.start.x / 2 + track.end.x / 2, track.start.y / 2 + track.end.y / 2)))
}
