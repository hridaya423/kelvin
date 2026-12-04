use std::collections::{BTreeMap, HashMap};

use crate::font::strings::unescape_string;
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::track::BoardTrack;

use super::rails::{Rail, Rails};
use super::{DECOUPLING_REACH_MM, POWER_TRACK_MM, Pass, RailRow, Raw, Severity, distance_mm, is_ic, letters, listed, pad_name, round};

struct Decoupler {
    reference: String,
    value: String,
    at: V2,
}

pub(super) fn power(board: &Board, rails: &Rails) -> (Pass, Vec<RailRow>) {
    let mut pads: BTreeMap<i32, Vec<(usize, usize)>> = BTreeMap::new();
    for (f, footprint) in board.footprints.iter().enumerate() {
        for (p, pad) in footprint.pads.iter().enumerate() {
            if rails.is_power(pad.net) {
                pads.entry(pad.net).or_default().push((f, p));
            }
        }
    }
    let mut found = Vec::new();
    let name = |net: i32| unescape_string(board.net_name(net));
    for (&net, on) in &pads {
        if let [(f, p)] = on[..] {
            let footprint = &board.footprints[f];
            found.push(Raw::new(Severity::Warning, footprint.pads[p].pos, vec![pad_name(footprint, p), name(net)], format!("{} reaches one pad only; a rail with one pad feeds nothing", name(net))));
        }
    }
    let mut by_volts: BTreeMap<i64, Vec<i32>> = BTreeMap::new();
    for &net in pads.keys().filter(|net| pads[net].len() > 1) {
        if let Rail::Power(Some(volts)) = rails.rail(net) {
            by_volts.entry((volts * 1000.0).round() as i64).or_default().push(net);
        }
    }
    for (millivolts, nets) in &by_volts {
        let spelled: Vec<String> = nets.iter().map(|&net| name(net)).collect();
        let mut forms: Vec<String> = spelled.iter().map(|net| net.trim_start_matches('+').replace(['.', '_'], "").to_ascii_uppercase()).collect();
        forms.sort();
        forms.dedup();
        if nets.len() > 1 && forms.len() < nets.len() {
            let (f, p) = pads[&nets[0]][0];
            found.push(Raw::new(
                Severity::Info,
                board.footprints[f].pads[p].pos,
                spelled.clone(),
                format!("{} all name {} V; if they are one rail they are not joined, if they are two rails name them apart", spelled.join(" and "), *millivolts as f64 / 1000.0),
            ));
        }
    }
    let mut narrowest: HashMap<i32, (i32, V2, usize)> = HashMap::new();
    let limit = (POWER_TRACK_MM * 1e6) as i32;
    for track in &board.tracks {
        let BoardTrack::Track(track) = track else { continue };
        if track.width >= limit || !rails.is_power(track.net) {
            continue;
        }
        let entry = narrowest.entry(track.net).or_insert((track.width, track.start, 0));
        entry.2 += 1;
        if track.width < entry.0 {
            entry.0 = track.width;
            entry.1 = track.start;
        }
    }
    let mut thin: Vec<(&i32, &(i32, V2, usize))> = narrowest.iter().collect();
    thin.sort_by_key(|(net, _)| **net);
    for (&net, &(width, at, count)) in thin {
        found.push(Raw::new(Severity::Info, at, vec![name(net)], format!("{count} track(s) of {} are under {POWER_TRACK_MM} mm, narrowest {} mm; check the current they carry", name(net), round(f64::from(width) / 1e6, 3))));
    }
    let rows = pads
        .iter()
        .map(|(&net, on)| RailRow {
            net: name(net),
            volts: match rails.rail(net) {
                Rail::Power(volts) => volts,
                _ => None,
            },
            pads: on.len(),
            fed_by: fed_by(board, rails, net),
        })
        .collect();
    (Pass { looked_at: pads.len(), found }, rows)
}

fn fed_by(board: &Board, rails: &Rails, net: i32) -> String {
    let mut feeds = Vec::new();
    for footprint in board.footprints.iter().filter(|footprint| is_ic(footprint)) {
        let function = |pad: &crate::pcb::pad::Pad| pad.pin_function.to_ascii_uppercase();
        let output = footprint.pads.iter().any(|pad| pad.net == net && {
            let name = function(pad);
            name.contains("OUT") || name == "SW" || name == "LX" || name == "VO"
        });
        let input = footprint.pads.iter().find(|pad| pad.net != net && rails.is_power(pad.net) && function(pad).contains("IN"));
        if let (true, Some(input)) = (output, input) {
            feeds.push(format!("{} from {}", footprint.reference(), unescape_string(board.net_name(input.net))));
        }
    }
    if feeds.is_empty() {
        let connector = board.footprints.iter().find(|footprint| matches!(letters(footprint.reference()).as_str(), "J" | "P" | "CN" | "USB" | "BT") && footprint.pads.iter().any(|pad| pad.net == net));
        return connector.map_or_else(String::new, |footprint| format!("{} (connector)", footprint.reference()));
    }
    feeds.join("; ")
}

pub(super) fn decoupling(board: &Board, rails: &Rails) -> Pass {
    let mut decouplers: HashMap<i32, Vec<Decoupler>> = HashMap::new();
    for footprint in board.footprints.iter().filter(|footprint| letters(footprint.reference()) == "C" && footprint.pads.len() == 2) {
        let [a, b] = [&footprint.pads[0], &footprint.pads[1]];
        for (rail, ground) in [(a, b), (b, a)] {
            if rails.is_power(rail.net) && rails.is_ground(ground.net) {
                decouplers.entry(rail.net).or_default().push(Decoupler { reference: footprint.reference().to_owned(), value: footprint.value().to_owned(), at: rail.pos });
            }
        }
    }
    let mut looked_at = 0;
    let mut found = Vec::new();
    for footprint in board.footprints.iter().filter(|footprint| is_ic(footprint) && footprint.pads.len() >= 3) {
        if !footprint.pads.iter().any(|pad| rails.is_ground(pad.net)) {
            continue;
        }
        let mut by_rail: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
        for (p, pad) in footprint.pads.iter().enumerate() {
            if rails.is_power(pad.net) {
                by_rail.entry(pad.net).or_default().push(p);
            }
        }
        for (net, pins) in by_rail {
            looked_at += pins.len();
            let rail = unescape_string(board.net_name(net));
            let Some(caps) = decouplers.get(&net) else {
                let at = footprint.pads[pins[0]].pos;
                let names: Vec<String> = pins.iter().map(|&p| pad_name(footprint, p)).collect();
                found.push(Raw::new(Severity::Warning, at, vec![listed(&names, 3), rail.clone()], format!("no capacitor joins {rail} to ground anywhere on the board; {} has {} on it", footprint.reference(), count(pins.len(), "pin"))));
                continue;
            };
            let mut far: Vec<(usize, f64, &Decoupler)> = Vec::new();
            for &p in &pins {
                let pos = footprint.pads[p].pos;
                let nearest = caps.iter().map(|cap| (distance_mm(pos, cap.at), cap)).min_by(|a, b| a.0.total_cmp(&b.0)).expect("a rail with decouplers has one");
                if nearest.0 > DECOUPLING_REACH_MM {
                    far.push((p, nearest.0, nearest.1));
                }
            }
            if let Some(&(worst, distance, cap)) = far.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
                let names: Vec<String> = far.iter().map(|(p, _, _)| pad_name(footprint, *p)).collect();
                found.push(Raw::new(
                    Severity::Warning,
                    footprint.pads[worst].pos,
                    vec![listed(&names, 3), cap.reference.clone()],
                    format!("{} on {rail} {} no capacitor within {DECOUPLING_REACH_MM} mm; nearest is {} ({}) at {} mm", if far.len() == pins.len() { count(pins.len(), "pin") } else { format!("{} of {} pins", far.len(), pins.len()) }, if far.len() == 1 { "has" } else { "have" }, cap.reference, cap.value, round(distance, 1)),
                ));
            }
        }
    }
    Pass { looked_at, found }
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 { format!("1 {noun}") } else { format!("{n} {noun}s") }
}
