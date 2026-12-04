use std::collections::HashSet;
use std::time::Instant;

use serde::Serialize;

use crate::core::Engine;
use crate::core::checks::{DrcInput, erc_input, run_erc};
use crate::core::pcb_item::{BoardRef, ids};
use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_WARNING};
use crate::kiid::Kiid;
use crate::libeval::units::EdaUnits;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::drc::cache::max_clearance_value;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::marker_list::{DrcMarkers, DrcPage};
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::item_bbox::drawing_bbox;
use crate::pcb::layer::EDGE_CUTS;
use crate::pcb::shared::Shared;
use crate::sch::erc::describe::Units;
use crate::sch::erc::marker_list::ErcMarkers;

use super::error::{AxError, Fault};
use super::names::{Names, uuid_name};
use super::{Hint, mm, sch_mm};

#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    Board,
    Area(Box2I),
    Parts(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Checked {
    Drc,
    Erc,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub check: Checked,
    pub scope: String,
    pub revision: u64,
    pub errors: usize,
    pub warnings: usize,
    pub took_ms: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleGroup>,
    #[serde(skip)]
    pub spots: Vec<(Option<usize>, V2)>,
    #[serde(skip)]
    pub next: Vec<Hint>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuleGroup {
    pub rule: &'static str,
    pub severity: &'static str,
    pub count: usize,
    pub hint: &'static str,
    pub violations: Vec<Spot>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Spot {
    pub n: usize,
    pub x: f64,
    pub y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    pub items: String,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub revision: u64,
    pub errors: usize,
    pub warnings: usize,
}

struct Found {
    code: &'static str,
    severity: i32,
    position: V2,
    sheet: Option<usize>,
    items: Vec<Kiid>,
    detail: String,
}

const START_MARGIN: i32 = 1_000_000;

const REGION_SKIPS: [DrcCode; 18] = [
    DrcCode::UnconnectedItems,
    DrcCode::IsolatedCopper,
    DrcCode::Creepage,
    DrcCode::MissingFootprint,
    DrcCode::DuplicateFootprint,
    DrcCode::ExtraFootprint,
    DrcCode::NetConflict,
    DrcCode::SchematicParity,
    DrcCode::FootprintFilters,
    DrcCode::SchematicFieldsParity,
    DrcCode::LibFootprintIssues,
    DrcCode::LibFootprintMismatch,
    DrcCode::LengthOutOfRange,
    DrcCode::SkewOutOfRange,
    DrcCode::ViaCountOutOfRange,
    DrcCode::DiffPairGapOutOfRange,
    DrcCode::DiffPairUncoupledLengthTooLong,
    DrcCode::CopperSliver,
];

pub fn drc(engine: &Engine, names: &Names, scope: &Scope, per_rule: usize) -> Result<Report, AxError> {
    let started = Instant::now();
    let board = engine.design().board.as_ref().map(|(_, board)| board.clone()).ok_or_else(AxError::no_board)?;
    let found = match scope {
        Scope::Board => {
            let input = DrcInput::new(engine).map_err(refused)?;
            input.run(drc_options(), None, |context, checker, violations, parity| drc_found(&DrcMarkers::new(context, checker, violations, parity)))
        }
        _ => region(engine, &board, names, scope)?,
    };
    let report = report(engine, names, Checked::Drc, scope_text(scope), found, per_rule, started);
    if *scope == Scope::Board {
        engine.ax_cache().drc.put(engine.revision(), Totals { revision: engine.revision(), errors: report.errors, warnings: report.warnings });
    }
    Ok(report)
}

pub fn erc(engine: &Engine, names: &Names, per_rule: usize) -> Result<Report, AxError> {
    let started = Instant::now();
    if engine.design().schematic.is_none() {
        return Err(AxError::no_schematic());
    }
    let loaded = erc_input(engine).map_err(refused)?;
    let found = run_erc(&loaded, None, false, |netlist, settings, markers| {
        let listed = ErcMarkers::new(netlist, settings, markers, Units::Mm);
        let sheet_of = |path: &str| netlist.loaded.schematic.hierarchy.iter().position(|sheet| sheet.path.as_string() == path);
        listed
            .markers
            .iter()
            .filter(|marker| marker.node.severity & (RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING) != 0)
            .map(|marker| Found {
                code: marker.code.key(),
                severity: marker.node.severity,
                position: marker.position,
                sheet: sheet_of(&marker.sheet),
                items: marker.node.items.iter().map(|(uuid, _)| *uuid).collect(),
                detail: marker.node.text.clone(),
            })
            .collect::<Vec<_>>()
    })
    .map_err(refused)?;
    let report = report(engine, names, Checked::Erc, "schematic".to_owned(), found, per_rule, started);
    engine.ax_cache().erc.put(engine.revision(), Totals { revision: engine.revision(), errors: report.errors, warnings: report.warnings });
    Ok(report)
}

fn refused(error: crate::core::CommandError) -> AxError {
    AxError::new(Fault::Refused, None, error.to_string(), "summary shows what the open design holds")
}

fn drc_options() -> RunOptions {
    RunOptions { units: EdaUnits::Mm, report_all_track_errors: false, test_footprints: false }
}

fn drc_found(markers: &DrcMarkers) -> Vec<Found> {
    markers
        .markers
        .iter()
        .filter(|marker| marker.page != DrcPage::Parity && marker.node.severity & (RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING) != 0)
        .map(|marker| Found {
            code: marker.code.settings_key(),
            severity: marker.node.severity,
            position: marker.position,
            sheet: None,
            items: marker.node.items.iter().map(|(uuid, _)| *uuid).collect(),
            detail: marker.node.text.clone(),
        })
        .collect()
}

fn scope_text(scope: &Scope) -> String {
    match scope {
        Scope::Board => "board".to_owned(),
        Scope::Area(area) => format!("box {},{},{},{} mm", mm(area.left().into()), mm(area.top().into()), mm(area.right().into()), mm(area.bottom().into())),
        Scope::Parts(parts) => format!("parts {}", parts.join(",")),
    }
}

fn report(engine: &Engine, names: &Names, check: Checked, scope: String, mut found: Vec<Found>, per_rule: usize, started: Instant) -> Report {
    let count = |severity: i32| found.iter().filter(|f| f.severity & severity != 0).count();
    let (errors, warnings) = (count(RPT_SEVERITY_ERROR), count(RPT_SEVERITY_WARNING));
    let mut codes: Vec<(&'static str, i32, usize)> = Vec::new();
    for f in &found {
        let severity = if f.severity & RPT_SEVERITY_ERROR != 0 { RPT_SEVERITY_ERROR } else { RPT_SEVERITY_WARNING };
        match codes.iter_mut().find(|(code, s, _)| *code == f.code && *s == severity) {
            Some(entry) => entry.2 += 1,
            None => codes.push((f.code, severity, 1)),
        }
    }
    codes.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(b.0)));
    found.sort_by_key(|f| codes.iter().position(|(code, s, _)| *code == f.code && f.severity & *s != 0).unwrap_or(usize::MAX));
    let mut spots = Vec::with_capacity(found.len());
    let mut rules: Vec<RuleGroup> = codes
        .iter()
        .map(|&(code, severity, count)| RuleGroup {
            rule: code,
            severity: if severity == RPT_SEVERITY_ERROR { "error" } else { "warning" },
            count,
            hint: rule_hint(check, code),
            violations: Vec::new(),
        })
        .collect();
    for f in &found {
        spots.push((f.sheet, f.position));
        let group = rules.iter_mut().find(|group| group.rule == f.code && (group.severity == "error") == (f.severity & RPT_SEVERITY_ERROR != 0)).expect("every finding has its rule");
        if group.violations.len() >= per_rule {
            continue;
        }
        let named: Vec<String> = f.items.iter().map(|&uuid| uuid_name(engine, uuid)).collect();
        let (x, y) = match check {
            Checked::Drc => (mm(f.position.x.into()), mm(f.position.y.into())),
            Checked::Erc => (sch_mm(f.position.x.into()), sch_mm(f.position.y.into())),
        };
        let sheet = f.sheet.map(|k| names.sheet(k).to_owned());
        group.violations.push(Spot { n: spots.len(), x, y, sheet, items: named.join(", "), detail: f.detail.clone() });
    }
    let mut next = Vec::new();
    if let Some(first) = rules.first().and_then(|group| group.violations.first()) {
        next.push(Hint::new("render", "look at the first violation").arg("violation", first.n));
    }
    if rules.iter().any(|group| group.count > group.violations.len()) {
        next.push(Hint::new("check", "list more of each rule").arg("per_rule", per_rule.max(5) * 4));
    }
    Report { check, scope, revision: engine.revision(), errors, warnings, took_ms: started.elapsed().as_millis() as u64, rules, spots, next }
}

fn rule_hint(check: Checked, code: &str) -> &'static str {
    match (check, code) {
        (Checked::Drc, "clearance" | "hole_clearance" | "shorting_items" | "tracks_crossing") => "move one item away or reroute the track; find {near} lists what is close",
        (Checked::Drc, "courtyards_overlap" | "pth_inside_courtyard" | "npth_inside_courtyard") => "move one of the parts apart (edit item.move); find {near: REF} shows the neighbours",
        (Checked::Drc, "unconnected_items") => "route the connection between the two items named",
        (Checked::Drc, "copper_edge_clearance" | "silk_edge_clearance") => "move the item away from the board edge",
        (Checked::Drc, "silk_overlap" | "silk_over_copper" | "text_height" | "text_thickness") => "move or resize the silkscreen text, or lower the rule to a warning",
        (Checked::Drc, "track_width" | "annular_width" | "via_diameter" | "drill_out_of_range" | "connection_width") => "change the size with edit item.set, or the net class",
        (Checked::Drc, "starved_thermal") => "add copper to the thermal spokes or connect the pad solidly",
        (Checked::Drc, "dangling_track" | "dangling_via") => "delete the stub or finish the connection",
        (Checked::Drc, "lib_footprint_mismatch" | "lib_footprint_issues") => "update the footprint from its library, or exclude the marker",
        (Checked::Erc, "pin_not_connected") => "wire the pin or place a no-connect flag on it",
        (Checked::Erc, "power_pin_not_driven" | "pin_not_driven") => "drive the net (a power flag or a source pin)",
        (Checked::Erc, "pin_to_pin" | "label_dangling" | "wire_dangling") => "inspect the items; fix the wiring or the pin types",
        _ => "inspect the items named; render the violation to see it",
    }
}

fn region(engine: &Engine, board: &Board, names: &Names, scope: &Scope) -> Result<Vec<Found>, AxError> {
    let mut margin = START_MARGIN;
    loop {
        let (sub, seeds, area) = sub_board(board, names, scope, margin)?;
        let input = DrcInput::with_board(engine, sub).map_err(refused)?;
        let (found, needed) = input.run(drc_options(), None, |context, checker, violations, parity| {
            (drc_found(&DrcMarkers::new(context, checker, violations, parity)), max_clearance_value(checker, context.board))
        });
        if needed > margin {
            margin = needed;
            continue;
        }
        let skipped: HashSet<&str> = REGION_SKIPS.iter().map(|code| code.settings_key()).collect();
        let kept = |f: &Found| !skipped.contains(f.code) && (area.is_some_and(|area| area.contains(f.position)) || f.items.iter().any(|uuid| seeds.contains(uuid)));
        return Ok(found.into_iter().filter(kept).collect());
    }
}

fn sub_board(board: &Board, names: &Names, scope: &Scope, margin: i32) -> Result<(Board, HashSet<Kiid>, Option<Box2I>), AxError> {
    let boxes = names.part_boxes(board);
    let track_boxes: Vec<Box2I> = board.tracks.iter().map(|track| crate::pcb::item_bbox::track_bbox(board, track)).collect();
    let drawing_boxes: Vec<Option<Box2I>> = board.drawings.iter().map(|drawing| drawing_bbox(board, None, drawing)).collect();
    let mut seeds = HashSet::new();
    let mut reach: Vec<Box2I> = Vec::new();
    let area = match scope {
        Scope::Area(area) => {
            for (index, footprint) in board.footprints.iter().enumerate() {
                if boxes[index].intersects(area) {
                    seeds.extend(ids(BoardRef::Footprint(footprint)));
                    reach.push(boxes[index]);
                }
            }
            for (index, track) in board.tracks.iter().enumerate() {
                if track_boxes[index].intersects(area) {
                    seeds.insert(track.uuid());
                    reach.push(track_boxes[index]);
                }
            }
            for (index, drawing) in board.drawings.iter().enumerate() {
                if drawing_boxes[index].is_some_and(|bbox| bbox.intersects(area)) && drawing.layer() != EDGE_CUTS {
                    seeds.insert(drawing.uuid());
                }
            }
            reach.push(*area);
            Some(*area)
        }
        Scope::Parts(parts) => {
            for reference in parts {
                let index = names.part(reference)? as usize;
                seeds.extend(ids(BoardRef::Footprint(&board.footprints[index])));
                reach.push(boxes[index]);
            }
            None
        }
        Scope::Board => unreachable!("a board check runs on the whole board"),
    };
    let reach: Vec<Box2I> = reach.into_iter().map(|bbox| bbox.inflated_by(margin)).collect();
    let mut hull = reach[0];
    for bbox in &reach[1..] {
        hull.merge(bbox);
    }
    let touches = |bbox: &Box2I| bbox.intersects(&hull) && reach.iter().any(|r| r.intersects(bbox));
    let mut sub = board.clone();
    sub.footprints = board.footprints.iter().enumerate().filter(|(index, _)| touches(&boxes[*index])).map(|(_, footprint)| footprint.clone()).collect();
    sub.tracks = Shared::new(board.tracks.iter().enumerate().filter(|(index, _)| touches(&track_boxes[*index])).map(|(_, track)| track.clone()).collect());
    sub.drawings = Shared::new(
        board
            .drawings
            .iter()
            .enumerate()
            .filter(|(index, drawing)| drawing.layer() == EDGE_CUTS || drawing_boxes[*index].is_some_and(|bbox| touches(&bbox)))
            .map(|(_, drawing)| drawing.clone())
            .collect(),
    );
    sub.zones = Shared::new(board.zones.iter().filter(|zone| zone_bbox(zone).intersects(&hull)).cloned().collect());
    sub.groups.clear();
    sub.generators.clear();
    sub.markers.clear();
    sub.zone_triangulations = Default::default();
    Ok((sub, seeds, area))
}
