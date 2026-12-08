use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::libeval::drc_rule::Severity;
use crate::libeval::units::EdaUnits;
use crate::pcb::board::Board;
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::engine::DrcEngine;
use crate::pcb::drc::job::DrcBoard;
use crate::pcb::drc::matched_length::{connection, length_records, matched_rules};
use crate::pcb::drc::provider::{for_each_geometry_item, RunOptions};
use crate::pcb::drc::run::run_tests;
use crate::pcb::expr::item::ItemId;
use crate::pcb::generator::TuningMode;
use crate::pcb::item::{PCB_ARC_T, PCB_PAD_T, PCB_TRACE_T, PCB_VIA_T};
use crate::pcb::layer::Lset;
use crate::pcb::text_vars;
use crate::pcb::track::{BoardTrack, Track};
use crate::project::project_file::ProjectFile;
use crate::router::pcb_tuning_pattern::{self, PatternChange, PlaceOptions};
use crate::router::pns_kicad_iface::BoardChange;
use crate::router::time_limit;

use super::pcb_route::RouterInputs;
use super::pcb_route_spec::Window;

const PLACEMENT: [DrcCode; 12] = [
    DrcCode::AllowedItems,
    DrcCode::Clearance,
    DrcCode::DrilledHolesColocated,
    DrcCode::DrilledHolesTooClose,
    DrcCode::EdgeClearance,
    DrcCode::HoleClearance,
    DrcCode::ShortingItems,
    DrcCode::SoldermaskBridge,
    DrcCode::TracksCrossing,
    DrcCode::TrackWidth,
    DrcCode::TrackAngle,
    DrcCode::TrackSegmentLength,
];
const PATTERNS: usize = 12;
const STRETCHES: usize = 6;
const AIMS: usize = 4;
const AMPLITUDES: [Option<i32>; 3] = [None, Some(2_000_000), Some(4_000_000)];
const MIN_STRETCH: i64 = 1_000_000;
const END_INSET: f64 = 50_000.0;
const SIDE_OFFSET: f64 = 20_000.0;
const MIN_GAIN: i64 = 100_000;
const CLOSE: i64 = 500_000;
const REACH: i32 = 10_000_000;

pub(super) enum Tuned {
    Reached { changes: Vec<BoardChange>, length: i64 },
    Short { length: i64, reason: String },
    Long { length: i64, reason: String },
}

struct Measured {
    length: i64,
    items: HashSet<Kiid>,
}

struct Sheet<'a> {
    file: &'a Path,
    project: Option<&'a ProjectFile>,
    rules: Option<&'a Path>,
}

impl Sheet<'_> {
    fn load(&self, board: &Board) -> DrcBoard {
        let mut board = board.clone();
        text_vars::set_project(&mut board, self.file);
        board.synchronize_properties();
        DrcBoard::new(self.file, board, self.project.cloned())
    }

    fn lengths(&self, board: &Board, net: i32, windows: &[Window]) -> Result<Vec<Measured>, String> {
        if !board.tracks.iter().any(|track| track.net() == net) {
            return Err("the net has no copper to measure".to_string());
        }
        let drc = self.load(&of_net(board, net));
        let expr = drc.expr_board();
        let engine = DrcEngine::new(&expr, self.rules).0;
        expr.rebuild_from_to_cache();
        let mut items = Vec::new();
        let copper = Lset::all_cu_mask(drc.board.copper_layer_count);
        for_each_geometry_item(&expr, &[PCB_TRACE_T, PCB_ARC_T, PCB_VIA_T, PCB_PAD_T], copper, &mut |item| {
            if item.net(&drc.board) == Some(net) {
                items.push(item);
            }
            true
        });
        let mut by_rule: BTreeMap<usize, BTreeSet<ItemId>> = BTreeMap::new();
        for &item in &items {
            for matched in matched_rules(&engine, &expr, item) {
                by_rule.entry(matched).or_default().insert(item);
            }
        }
        windows
            .iter()
            .map(|window| {
                let ruled = by_rule.iter().find(|&(&index, _)| engine.rules[index].name == window.rule);
                let Some((_, found)) = ruled else { return Err(format!("rule '{}' matches no copper of the net", window.rule)) };
                let measured: Vec<ItemId> = found.iter().copied().collect();
                let records = length_records(&expr, measured.iter());
                let items = measured.iter().filter_map(|&item| match item {
                    ItemId::Track(index) => Some(drc.board.tracks[index as usize].uuid()),
                    _ => None,
                });
                let items = items.collect();
                let length = connection(&expr, &drc.state.length_calculation, &records, net, measured).total as i64;
                Ok(Measured { length, items })
            })
            .collect()
    }

    fn violations(&self, board: &Board, new: &HashSet<Kiid>) -> BTreeMap<DrcCode, usize> {
        let mut drc = self.load(&around(board, new));
        for code in DrcCode::ALL {
            if !PLACEMENT.contains(&code) {
                drc.design.set_severity(code, Severity::Ignore);
            }
        }
        let stale = drc.board.zones.iter().map(|zone| !zone.is_rule_area).collect();
        let mut expr = drc.expr_board();
        expr.hide_zones(stale);
        let mut checker = DrcEngine::new(&expr, self.rules).0;
        checker.report_every_error();
        checker.skip_ignored_providers();
        let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: true, test_footprints: false };
        let mut found = BTreeMap::new();
        for violation in run_tests(&checker, &expr, &drc.state, options, None) {
            if PLACEMENT.contains(&violation.code) && violation.items.iter().any(|id| new.contains(id)) {
                *found.entry(violation.code).or_insert(0) += 1;
            }
        }
        found
    }
}

fn of_net(board: &Board, net: i32) -> Board {
    let mut own = board.clone();
    own.tracks.retain(|track| track.net() == net);
    own
}

fn corners(track: &BoardTrack) -> [V2; 3] {
    match track {
        BoardTrack::Track(track) => [track.start, track.mid.unwrap_or(track.start), track.end],
        BoardTrack::Via(via) => [via.pos; 3],
    }
}

fn span(points: &[V2]) -> Option<(V2, V2)> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(low, high), point| (V2::new(low.x.min(point.x), low.y.min(point.y)), V2::new(high.x.max(point.x), high.y.max(point.y)))))
}

fn around(board: &Board, new: &HashSet<Kiid>) -> Board {
    let mut near = board.clone();
    let points: Vec<V2> = board.tracks.iter().filter(|track| new.contains(&track.uuid())).flat_map(corners).collect();
    let Some((low, high)) = span(&points) else { return near };
    near.tracks.retain(|track| {
        span(&corners(track)).is_some_and(|(first, last)| {
            last.x >= low.x.saturating_sub(REACH) && first.x <= high.x.saturating_add(REACH) && last.y >= low.y.saturating_sub(REACH) && first.y <= high.y.saturating_add(REACH)
        })
    });
    near
}

pub(super) fn measure(board: &Board, file: &Path, project: Option<&ProjectFile>, net: i32, window: &Window) -> Option<i64> {
    let rules = file.with_extension("kicad_dru");
    let sheet = Sheet { file, project, rules: rules.is_file().then_some(rules.as_path()) };
    sheet.lengths(board, net, std::slice::from_ref(window)).ok()?.first().map(|found| found.length)
}

fn added(change: &BoardChange) -> Option<&BoardTrack> {
    match change {
        BoardChange::Add { item, .. } => Some(item),
        _ => None,
    }
}

fn applied(board: &Board, changes: &[BoardChange]) -> Board {
    let mut result = board.clone();
    result.tracks.extend(changes.iter().filter_map(added).cloned());
    result
}

fn open_edges(board: &Board, net: i32) -> usize {
    ConnectivityData::build(&mut of_net(board, net)).unconnected_edges().iter().filter(|edge| edge.net == net).count()
}

fn ids(changes: &[BoardChange]) -> HashSet<Kiid> {
    changes.iter().filter_map(added).map(BoardTrack::uuid).collect()
}

fn run_of(track: &Track) -> i64 {
    f64::from(track.end.x - track.start.x).hypot(f64::from(track.end.y - track.start.y)) as i64
}

fn stretches(changes: &[BoardChange], net: i32, measured: &HashSet<Kiid>) -> Vec<Track> {
    let mut found: Vec<Track> = changes
        .iter()
        .filter_map(added)
        .filter_map(|item| match item {
            BoardTrack::Track(track) if track.net == net && track.mid.is_none() && run_of(track) >= MIN_STRETCH && measured.contains(&track.uuid) => Some(track.clone()),
            _ => None,
        })
        .collect();
    found.sort_by_key(|track| (Reverse(run_of(track)), track.layer.0, track.start.x, track.start.y, track.end.x, track.end.y));
    found.truncate(STRETCHES);
    found
}

fn same_copper(a: &BoardTrack, b: &BoardTrack) -> bool {
    match (a, b) {
        (BoardTrack::Track(a), BoardTrack::Track(b)) => {
            let ends = (a.start == b.start && a.end == b.end) || (a.start == b.end && a.end == b.start);
            ends && a.mid == b.mid && a.width == b.width && a.layer == b.layer && a.net == b.net
        }
        (BoardTrack::Via(a), BoardTrack::Via(b)) => a.pos == b.pos && a.net == b.net && a.padstack == b.padstack,
        _ => false,
    }
}

struct Attempt<'a> {
    board: &'a Board,
    inputs: &'a RouterInputs,
    stretch: &'a Track,
    side: f64,
    amplitude: Option<i32>,
}

impl Attempt<'_> {
    fn place(&self, current: &[BoardChange], ask: i64) -> Result<(Vec<BoardChange>, i64), String> {
        let mut scratch = self.board.clone();
        let existing: Vec<BoardTrack> = scratch.tracks.iter().cloned().collect();
        scratch.tracks.clear();
        scratch.tracks.extend(current.iter().filter_map(added).cloned().chain(existing));

        let (start, end) = (self.stretch.start, self.stretch.end);
        let (dx, dy) = (f64::from(end.x - start.x), f64::from(end.y - start.y));
        let length = dx.hypot(dy);
        let (ux, uy) = (dx / length, dy / length);
        let along = |distance: f64, sideways: f64| {
            V2::new((f64::from(start.x) + ux * distance - uy * sideways).round() as i32, (f64::from(start.y) + uy * distance + ux * sideways).round() as i32)
        };
        let options = PlaceOptions { override_custom_rules: Some(true), target_length: Some(ask), max_amplitude: self.amplitude, ..PlaceOptions::default() };
        let placed = pcb_tuning_pattern::place(
            &scratch,
            self.inputs.project_file(),
            self.inputs.rules_path(),
            self.inputs.auto_track_width(),
            self.stretch,
            TuningMode::Single,
            along(END_INSET, 0.0),
            along(length - END_INSET, self.side * SIDE_OFFSET),
            &options,
        )?;
        let reported = placed.generator.pattern.tuning_length;

        let mut next = current.to_vec();
        let mut taken = Vec::new();
        for change in placed.changes {
            match change {
                PatternChange::Remove(id) => match next.iter().position(|change| added(change).is_some_and(|item| item.uuid() == id)) {
                    Some(at) => {
                        next.remove(at);
                    }
                    None => taken.push(id),
                },
                PatternChange::Add { item, .. } => next.push(BoardChange::Add { item, group: None }),
            }
        }
        for id in taken {
            let original = self.board.tracks.iter().find(|track| track.uuid() == id);
            let restored = original.and_then(|original| next.iter().position(|change| added(change).is_some_and(|item| same_copper(item, original))));
            match restored {
                Some(at) => {
                    next.remove(at);
                }
                None => return Err("the meander would change a track that was there".to_string()),
            }
        }
        Ok((next, reported))
    }
}

fn mm(length: i64) -> String {
    format!("{:.3} mm", length as f64 / 1e6)
}

fn too_long<'a>(windows: &'a [Window], found: &[Measured]) -> Option<(&'a Window, i64, i64)> {
    windows.iter().zip(found).find_map(|(window, found)| window.max.filter(|&max| found.length > max).map(|max| (window, found.length, max)))
}

fn too_short(windows: &[Window], found: &[Measured]) -> Option<(usize, i64)> {
    windows.iter().zip(found).enumerate().find_map(|(at, (window, found))| window.min.filter(|&min| found.length < min).map(|min| (at, min)))
}

pub(super) fn tune(board: &Board, inputs: &RouterInputs, laid: &[BoardChange], net: i32, windows: &[Window]) -> Result<Tuned, String> {
    if laid.iter().any(|change| added(change).is_none()) {
        return Err("tuning takes only the copper that the run added".to_string());
    }
    if windows.is_empty() {
        return Err("tuning needs a length window".to_string());
    }
    let _deterministic = time_limit::deterministic();
    let file = inputs.rules_path().map_or_else(|| PathBuf::from("untitled.kicad_pcb"), |rules| rules.with_extension("kicad_pcb"));
    let sheet = Sheet { file: &file, project: inputs.project_file(), rules: inputs.rules_path() };
    let measured = |changes: &[BoardChange]| sheet.lengths(&applied(board, changes), net, windows);

    let mut current = laid.to_vec();
    let mut found = measured(&current)?;
    if let Some((window, length, max)) = too_long(windows, &found) {
        return Ok(Tuned::Long { length, reason: format!("the routed length is {} and rule '{}' allows at most {}", mm(length), window.rule, mm(max)) });
    }
    if too_short(windows, &found).is_none() {
        return Ok(Tuned::Reached { changes: current, length: found[0].length });
    }

    let start = applied(board, &current);
    let open = open_edges(&start, net);
    let before = sheet.violations(&start, &ids(&current));
    let mut reason = format!("no straight stretch of at least {} was laid", mm(MIN_STRETCH));
    let clean = |changes: &[BoardChange]| -> Result<(), String> {
        let result = applied(board, changes);
        if open_edges(&result, net) > open {
            return Err("the meander would break the connection".to_string());
        }
        match sheet.violations(&result, &ids(changes)).into_iter().find(|(code, count)| *count > before.get(code).copied().unwrap_or(0)) {
            Some((code, _)) => Err(format!("the meander would break a design rule: {}", code.title())),
            None => Ok(()),
        }
    };

    for _ in 0..PATTERNS * windows.len() {
        let Some((target, min)) = too_short(windows, &found) else { break };
        let window = &windows[target];
        let aim = window.max.map_or(min + MIN_GAIN, |max| min + (max - min) / 2);
        let length = found[target].length;
        let mut best: Option<(Vec<BoardChange>, Vec<Measured>)> = None;
        'search: for stretch in stretches(&current, net, &found[target].items) {
            for side in [1.0, -1.0] {
                for amplitude in AMPLITUDES {
                    let attempt = Attempt { board, inputs, stretch: &stretch, side, amplitude };
                    let mut ask = aim;
                    for _ in 0..AIMS {
                        let (next, reported) = match attempt.place(&current, ask) {
                            Ok(placed) => placed,
                            Err(why) => {
                                reason = why;
                                break;
                            }
                        };
                        let after = match measured(&next) {
                            Ok(after) => after,
                            Err(why) => {
                                reason = why;
                                break;
                            }
                        };
                        let reached = after[target].length;
                        let corrected = aim + reported - reached;
                        let over = window.max.is_some_and(|max| reached > max);
                        if over || reached < length + MIN_GAIN {
                            reason = if over { format!("the shortest meander that fits makes {}", mm(reached)) } else { format!("a meander adds under {}", mm(MIN_GAIN)) };
                            if (corrected - ask).abs() < MIN_GAIN {
                                break;
                            }
                            ask = corrected;
                            continue;
                        }
                        if let Some((other, ..)) = too_long(windows, &after) {
                            reason = format!("the meander would make rule '{}' too long", other.rule);
                            break;
                        }
                        if let Some((other, ..)) = windows.iter().zip(found.iter().zip(&after)).find(|(_, (was, is))| is.length + MIN_GAIN < was.length) {
                            reason = format!("the meander would take length from rule '{}'", other.rule);
                            break;
                        }
                        if let Err(why) = clean(&next) {
                            reason = why;
                            break;
                        }
                        if reached >= min {
                            best = Some((next, after));
                            break 'search;
                        }
                        let nearly = min - reached <= CLOSE;
                        if best.as_ref().is_none_or(|(_, kept)| reached > kept[target].length) {
                            best = Some((next, after));
                        }
                        if !nearly {
                            break;
                        }
                        ask = corrected;
                    }
                }
                if best.is_some() {
                    break 'search;
                }
            }
        }
        let Some((next, after)) = best else { break };
        current = next;
        found = after;
    }
    Ok(match too_short(windows, &found) {
        None => Tuned::Reached { changes: current, length: found[0].length },
        Some((target, min)) => {
            let length = found[target].length;
            Tuned::Short { length, reason: format!("{} short of rule '{}': {reason}", mm(min - length), windows[target].rule) }
        }
    })
}

#[cfg(test)]
mod tests;
