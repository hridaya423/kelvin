use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::libeval::drc_rule::{ConstraintOption, DrcConstraintType, Severity};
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

    fn length(&self, board: &Board, net: i32, rule: Option<&str>) -> Option<i64> {
        if !board.tracks.iter().any(|track| track.net() == net) {
            return None;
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
        let tests_length = |index: usize| {
            let found = &engine.rules[index];
            found.severity != Severity::Ignore && found.find_constraint(DrcConstraintType::Length).is_some_and(|c| c.options() >> ConstraintOption::TimeDomain as u8 & 1 == 0)
        };
        let ruled = by_rule.iter().find(|&(&index, _)| match rule {
            Some(name) => engine.rules[index].name == name,
            None => tests_length(index),
        });
        let measured: Vec<ItemId> = ruled.map_or(items, |(_, found)| found.iter().copied().collect());
        let records = length_records(&expr, measured.iter());
        Some(connection(&expr, &drc.state.length_calculation, &records, net, measured).total as i64)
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

pub(super) fn measure(board: &Board, file: &Path, project: Option<&ProjectFile>, net: i32) -> Option<i64> {
    let rules = file.with_extension("kicad_dru");
    Sheet { file, project, rules: rules.is_file().then_some(rules.as_path()) }.length(board, net, None)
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

fn stretches(changes: &[BoardChange], net: i32) -> Vec<Track> {
    let mut found: Vec<Track> = changes
        .iter()
        .filter_map(added)
        .filter_map(|item| match item {
            BoardTrack::Track(track) if track.net == net && track.mid.is_none() && run_of(track) >= MIN_STRETCH => Some(track.clone()),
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
    fn place(&self, current: &[BoardChange], ask: i64) -> Result<Vec<BoardChange>, String> {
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
        if placed.changes.is_empty() {
            return Err("no meander fits".to_string());
        }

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
        Ok(next)
    }
}

fn mm(length: i64) -> String {
    format!("{:.3} mm", length as f64 / 1e6)
}

pub(super) fn tune(board: &Board, inputs: &RouterInputs, laid: &[BoardChange], net: i32, window: &Window) -> Result<Tuned, String> {
    if laid.iter().any(|change| added(change).is_none()) {
        return Err("tuning takes only the copper that the run added".to_string());
    }
    let _deterministic = time_limit::deterministic();
    let file = inputs.rules_path().map_or_else(|| PathBuf::from("untitled.kicad_pcb"), |rules| rules.with_extension("kicad_pcb"));
    let sheet = Sheet { file: &file, project: inputs.project_file(), rules: inputs.rules_path() };
    let rule = Some(window.rule.as_str());
    let measured = |changes: &[BoardChange]| sheet.length(&applied(board, changes), net, rule).ok_or_else(|| "the net has no copper to tune".to_string());

    let mut current = laid.to_vec();
    let mut length = measured(&current)?;
    if let Some(max) = window.max.filter(|&max| length > max) {
        return Ok(Tuned::Long { length, reason: format!("the routed length is {} and rule '{}' allows at most {}", mm(length), window.rule, mm(max)) });
    }
    let Some(min) = window.min.filter(|&min| length < min) else { return Ok(Tuned::Reached { changes: current, length }) };
    let aim = window.max.map_or(min + MIN_GAIN, |max| min + (max - min) / 2);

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

    for _ in 0..PATTERNS {
        let mut best: Option<(i64, Vec<BoardChange>)> = None;
        'search: for stretch in stretches(&current, net) {
            for side in [1.0, -1.0] {
                for amplitude in AMPLITUDES {
                    let attempt = Attempt { board, inputs, stretch: &stretch, side, amplitude };
                    let mut ask = aim;
                    for _ in 0..AIMS {
                        let next = match attempt.place(&current, ask) {
                            Ok(next) => next,
                            Err(why) => {
                                reason = why;
                                break;
                            }
                        };
                        let reached = measured(&next)?;
                        if window.max.is_some_and(|max| reached > max) {
                            reason = format!("the shortest meander that fits makes {}", mm(reached));
                            ask -= reached - aim;
                            continue;
                        }
                        if reached < length + MIN_GAIN {
                            reason = format!("a meander adds under {}", mm(MIN_GAIN));
                            break;
                        }
                        if let Err(why) = clean(&next) {
                            reason = why;
                            break;
                        }
                        if reached >= min {
                            return Ok(Tuned::Reached { changes: next, length: reached });
                        }
                        let nearly = min - reached <= CLOSE;
                        if best.as_ref().is_none_or(|(found, _)| reached > *found) {
                            best = Some((reached, next));
                        }
                        if !nearly {
                            break;
                        }
                        ask += aim - reached;
                    }
                }
                if best.is_some() {
                    break 'search;
                }
            }
        }
        let Some((reached, next)) = best else { break };
        length = reached;
        current = next;
    }
    Ok(Tuned::Short { length, reason: format!("{} short of rule '{}': {reason}", mm(min - length), window.rule) })
}

#[cfg(test)]
mod tests;
