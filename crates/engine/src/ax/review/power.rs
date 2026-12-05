use std::collections::{BTreeMap, HashMap};

use crate::font::strings::unescape_string;
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::track::BoardTrack;

use super::super::names::pad_label;
use super::parts::{Class, Parts, is_power_in, pin_type};
use super::rails::{Rail, Rails};
use super::{DECOUPLING_REACH_MM, POWER_TRACK_LENGTH_MM, POWER_TRACK_MM, Pass, RailRow, Raw, Severity, count, distance_mm, listed, round};

struct Decoupler {
    reference: String,
    value: String,
    at: V2,
}

pub(super) fn power(board: &Board, rails: &Rails, parts: &Parts) -> (Pass, Vec<RailRow>) {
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
            found.push(Raw::new(Severity::Advisory, footprint.pads[p].pos, vec![pad_label(footprint, p), name(net)], format!("{} reaches one pad only; a rail with one pad feeds nothing", name(net))));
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
                Severity::Advisory,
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
        if track.width >= limit || !rails.is_power(track.net) || distance_mm(track.start, track.end) < POWER_TRACK_LENGTH_MM {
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
    for (&net, &(width, at, many)) in thin {
        let detail = format!("{} of {} over {POWER_TRACK_LENGTH_MM} mm long {} under {POWER_TRACK_MM} mm wide, narrowest {} mm; check the current they carry", count(many, "track"), name(net), if many == 1 { "is" } else { "are" }, round(f64::from(width) / 1e6, 3));
        found.push(Raw::new(Severity::Advisory, at, vec![name(net)], detail).sized(many as f64));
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
            fed_by: fed_by(board, parts, net),
        })
        .collect();
    (Pass { looked_at: pads.len(), found }, rows)
}

fn is_test_point(footprint: &Footprint) -> bool {
    super::letters(footprint.reference()) == "TP" || footprint.fpid.format().to_ascii_lowercase().contains("testpoint")
}

fn fed_by(board: &Board, parts: &Parts, net: i32) -> String {
    let mut feeds: Vec<String> = board
        .footprints
        .iter()
        .filter(|footprint| footprint.pads.iter().any(|pad| pad.net == net && pin_type(pad) == "power_out"))
        .map(|footprint| footprint.reference().to_owned())
        .collect();
    if feeds.is_empty() {
        feeds = board.footprints.iter().enumerate().filter(|(f, footprint)| parts.is(*f, Class::Connector) && !is_test_point(footprint) && footprint.pads.iter().any(|pad| pad.net == net)).map(|(_, footprint)| format!("{} (connector)", footprint.reference())).take(1).collect();
    }
    feeds.join(", ")
}

pub(super) fn decoupling(board: &Board, rails: &Rails, parts: &Parts) -> Pass {
    let mut decouplers: HashMap<i32, Vec<Decoupler>> = HashMap::new();
    for (f, footprint) in board.footprints.iter().enumerate().filter(|(f, _)| parts.is(*f, Class::Capacitor)) {
        let [a, b] = [&footprint.pads[0], &footprint.pads[1]];
        for (rail, ground) in [(a, b), (b, a)] {
            if rails.is_power(rail.net) && rails.is_ground(ground.net) {
                decouplers.entry(rail.net).or_default().push(Decoupler { reference: board.footprints[f].reference().to_owned(), value: footprint.value().to_owned(), at: rail.pos });
            }
        }
    }
    let mut looked_at = 0;
    let mut found = Vec::new();
    for (_, footprint) in board.footprints.iter().enumerate().filter(|(f, _)| parts.is(*f, Class::Active)) {
        if !footprint.pads.iter().any(|pad| rails.is_ground(pad.net)) {
            continue;
        }
        let mut by_rail: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
        for (p, pad) in footprint.pads.iter().enumerate() {
            if is_power_in(pad) && rails.is_power(pad.net) {
                by_rail.entry(pad.net).or_default().push(p);
            }
        }
        for (net, pins) in by_rail {
            looked_at += pins.len();
            let rail = unescape_string(board.net_name(net));
            let Some(caps) = decouplers.get(&net) else {
                let at = footprint.pads[pins[0]].pos;
                let names: Vec<String> = pins.iter().map(|&p| pad_label(footprint, p)).collect();
                let detail = format!("no capacitor joins {rail} to ground anywhere on the board; {} has {} on it", footprint.reference(), count(pins.len(), "power pin"));
                found.push(Raw::new(Severity::Warning, at, vec![listed(&names, 3), rail.clone()], detail).sized(f64::MAX));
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
                let names: Vec<String> = far.iter().map(|(p, _, _)| pad_label(footprint, *p)).collect();
                let pins_said = if far.len() == pins.len() { count(pins.len(), "power pin") } else { format!("{} of {} power pins", far.len(), pins.len()) };
                let detail = format!("{pins_said} on {rail} {} no capacitor within {DECOUPLING_REACH_MM} mm; nearest is {} ({}) at {} mm", if far.len() == 1 { "has" } else { "have" }, cap.reference, cap.value, round(distance, 1));
                found.push(Raw::new(Severity::Warning, footprint.pads[worst].pos, vec![listed(&names, 3), cap.reference.clone()], detail).sized(distance));
            }
        }
    }
    Pass { looked_at, found }
}
