use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::core::BoardItems;
use super::sought::Sought;
use crate::core::checks::{DrcInput, erc_input, run_erc};
use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_WARNING};
use crate::kiid::Kiid;
use crate::libeval::drc_rule::DrcConstraintType;
use crate::libeval::units::EdaUnits;
use crate::pcb::board::Board;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::engine::DrcEngine;
use crate::pcb::drc::marker_list::{DrcMarkers, DrcPage};
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::drc::registry::PROVIDERS;
use crate::pcb::drc::report::{ReportContext, Violation as Marked};
use crate::pcb::expr::item::ItemId;
use crate::sch::eeschema_helpers::LoadedSchematic;
use crate::sch::erc::describe::Units;
use crate::sch::erc::marker_list::ErcMarkers;

use super::error::{AxError, Fault};
use super::find::{DEFAULT_RADIUS_MM, Place};
use super::names::{Names, item_name, sch_is_part_or_pin, sch_name};
use super::region::Region;
use super::saved::SavedFiles;
use super::scene::{self, Input};
use super::{Ax, Hint, Slots, mm, nm, sch_mm};

pub const DEFAULT_PER_RULE: usize = 3;
const CAPPED_SPAN_MM: f64 = 10.0;
const FRAME_REACH_NM: i32 = 10_000_000;

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CheckArgs {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub erc: bool,
    #[serde(default, rename = "box", skip_serializing_if = "Option::is_none")]
    pub area: Option<[f64; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<Place>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_rule: Option<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub identities: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub saved: bool,
}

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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruleset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_checked: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
    #[serde(skip)]
    pub per_rule: usize,
    pub took_ms: u64,
    pub rules: Vec<RuleGroup>,
    #[serde(skip)]
    pub spots: Vec<Spotted>,
    #[serde(skip)]
    pub next: Vec<Hint>,
}

impl Report {
    pub(super) fn of_nothing(check: Checked) -> Report {
        Report { check, scope: String::new(), revision: 0, errors: 0, warnings: 0, ruleset: None, not_checked: None, unread: None, per_rule: 0, took_ms: 0, rules: Vec::new(), spots: Vec::new(), next: Vec::new() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spotted {
    pub sheet: Option<usize>,
    pub at: V2,
    pub frame: Box2I,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuleGroup {
    pub rule: &'static str,
    pub severity: &'static str,
    pub count: usize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub capped: bool,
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
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ids: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uuids: Vec<String>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub revision: u64,
    pub errors: usize,
    pub warnings: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub capped: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Violation {
    pub check: Checked,
    pub n: usize,
    pub sheet: Option<usize>,
    pub at: V2,
    pub frame: Box2I,
}

#[derive(Clone)]
pub(super) struct Found {
    pub(super) uuids: Vec<Kiid>,
    pub(super) loose: Vec<Kiid>,
    pub(super) code: &'static str,
    pub(super) severity: i32,
    pub(super) position: V2,
    pub(super) sheet: Option<usize>,
    pub(super) named: Vec<String>,
    pub(super) frame: Box2I,
    pub(super) detail: String,
    pub(super) provider: u8,
}

pub(super) const MAINTAINED: [&str; 7] = ["annular_width", "hole_size", "via_diameter", "track_width", "track_segment_length", "text_dims", "text_mirroring"];

pub(super) fn is_maintained(provider: u8) -> bool {
    PROVIDERS.get(usize::from(provider)).is_some_and(|entry| MAINTAINED.contains(&entry.name))
}

pub(super) fn maintained_codes() -> Vec<DrcCode> {
    PROVIDERS.iter().filter(|entry| MAINTAINED.contains(&entry.name)).flat_map(|entry| entry.codes.iter().copied()).collect()
}

pub(super) fn canonical_order(found: &mut [Found]) {
    let outline = DrcCode::InvalidOutline.settings_key();
    let key = |found: &Found| (found.code, found.position.x, found.position.y, found.detail.clone(), found.severity, found.sheet, if found.code == outline { Vec::new() } else { found.uuids.clone() });
    found.sort_by_cached_key(key);
}

pub(super) const REGION_SKIPS: [DrcCode; 18] = [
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

pub(super) const GLOBAL_CODES: [DrcCode; 10] = [
    DrcCode::InvalidOutline,
    DrcCode::DanglingTrack,
    DrcCode::DanglingVia,
    DrcCode::TrackNotCenteredOnVia,
    DrcCode::TrackOnPostMachinedLayer,
    DrcCode::StarvedThermal,
    DrcCode::ConnectionWidth,
    DrcCode::SilkClearance,
    DrcCode::SilkMaskClearance,
    DrcCode::SoldermaskBridge,
];

pub struct CheckJob {
    run: Run,
    per_rule: usize,
    scope: String,
    scope_args: Vec<(&'static str, Value)>,
    revision: u64,
    names: Arc<Names>,
    slots: Arc<Slots>,
    drafted: bool,
    ruleset: Option<String>,
    unmatched_parity: Option<&'static str>,
    saved: Option<(SavedFiles, CheckArgs)>,
}

enum Run {
    Board { input: DrcInput, board: Arc<Board>, items: Arc<BoardItems> },
    Gate { scene: Input, input: DrcInput, board: Arc<Board>, items: Arc<BoardItems> },
    Region { input: Input, region: Region },
    Erc(Box<LoadedSchematic>),
}

impl Ax<'_> {
    pub fn scope(&self, args: &CheckArgs) -> Result<Scope, AxError> {
        if args.radius.is_some() && args.near.is_none() {
            return Err(AxError::argument("radius", "radius needs near", "pass near: \"U1\" or near: [x, y] with it"));
        }
        if args.radius.is_some_and(|radius| !(radius >= 0.0)) {
            return Err(AxError::argument("radius", "the radius is a distance in mm, 0 or more", "pass radius: 5 for 5 mm"));
        }
        if args.erc {
            if args.area.is_some() || args.near.is_some() || !args.parts.is_empty() {
                return Err(AxError::argument("erc", "ERC runs on the whole schematic", "leave box, near and parts out, or erc out for a DRC"));
            }
            return Ok(Scope::Board);
        }
        match (args.area, &args.near, args.parts.is_empty()) {
            (None, None, true) => Ok(Scope::Board),
            (Some(area), None, true) => Ok(Scope::Area(mm_area(area))),
            (None, Some(place), true) => {
                let mut area = self.place_box(place)?;
                let radius = nm(args.radius.unwrap_or(DEFAULT_RADIUS_MM));
                area.inflate(radius, radius);
                Ok(Scope::Area(area))
            }
            (None, None, false) => Ok(Scope::Parts(args.parts.clone())),
            _ => Err(AxError::argument("box", "box, near and parts each pick the area", "pass one of them")),
        }
    }

    pub fn check(&self, args: &CheckArgs) -> Result<CheckJob, AxError> {
        let scope = self.scope(args)?;
        if args.saved && !(args.identities && scope == Scope::Board) {
            return Err(AxError::argument("saved", "saved checks the whole of the saved files, with identities", "pass identities: true and no box, near or parts"));
        }
        let per_rule = args.per_rule.unwrap_or(DEFAULT_PER_RULE);
        let scope_args: Vec<(&'static str, Value)> = match serde_json::to_value(CheckArgs { per_rule: None, ..args.clone() }) {
            Ok(Value::Object(map)) => map.into_iter().filter_map(|(key, value)| ["erc", "box", "near", "radius", "parts"].into_iter().find(|name| *name == key).map(|name| (name, value))).collect(),
            _ => Vec::new(),
        };
        let mut unmatched_parity = None;
        let run = if args.erc {
            if self.engine.design().schematic.is_none() {
                return Err(AxError::no_schematic());
            }
            Run::Erc(Box::new(erc_input(self.engine).map_err(refused)?))
        } else {
            let board = self.engine.design().board.as_ref().map(|(_, board)| board.clone()).ok_or_else(AxError::no_board)?;
            let region = match &scope {
                Scope::Board => None,
                Scope::Area(area) => Some(Region::around(&board, &self.names, *area)),
                Scope::Parts(parts) => {
                    let mut targets = Vec::new();
                    for name in parts {
                        targets.extend(self.board_items_named(name)?);
                    }
                    Some(Region::of_items(&board, &self.names, &targets))
                }
            };
            match region {
                None => {
                    let mut input = DrcInput::new(self.engine).map_err(refused)?;
                    if args.identities && self.engine.design().schematic.is_some() && input.test_parity_with_the_open_schematic(self.engine).is_err() {
                        unmatched_parity = Some("schematic parity: the netlist of the schematic could not be made");
                    }
                    let items = self.engine.board_items();
                    if args.identities { Run::Gate { scene: self.scene_input()?, input, board, items } } else { Run::Board { input, board, items } }
                }
                Some(region) => {
                    self.prepare_check();
                    Run::Region { input: self.scene_input()?, region }
                }
            }
        };
        let ruleset = args.identities.then(|| crate::core::checks::rules_fingerprint(self.engine, args.erc));
        let saved = args.saved.then(|| (SavedFiles::of(self.engine, args.erc), args.clone()));
        Ok(CheckJob { saved, unmatched_parity, ruleset, run, per_rule, scope: scope_text(&scope, args.erc), scope_args, revision: self.engine.revision(), names: self.names.clone(), slots: self.engine.ax_cache.0.clone(), drafted: self.engine.drafting() })
    }

    pub(super) fn scene_input(&self) -> Result<Input, AxError> {
        let board = self.engine.design().board.as_ref().map(|(_, board)| board.clone()).ok_or_else(AxError::no_board)?;
        let template = DrcInput::new(self.engine).map_err(refused)?;
        Ok(Input { revision: self.engine.revision(), template, items: Arc::new(Sought::new(board.clone())), board, names: self.names.clone() })
    }

    pub fn prepare_check(&self) {
        if self.engine.design().board.is_none() || self.engine.ax_cache.0.scenes.has(self.engine.revision()) {
            return;
        }
        if let Ok(input) = self.scene_input() {
            scene::request(&self.engine.ax_cache.0, input);
        }
    }

    pub fn drc(&self, scope: &Scope, per_rule: usize) -> Result<Report, AxError> {
        let args = match scope {
            Scope::Board => CheckArgs::default(),
            Scope::Area(area) => CheckArgs { area: Some([mm(area.left().into()), mm(area.top().into()), mm(area.right().into()), mm(area.bottom().into())]), ..CheckArgs::default() },
            Scope::Parts(parts) => CheckArgs { parts: parts.clone(), ..CheckArgs::default() },
        };
        Ok(self.check(&CheckArgs { per_rule: Some(per_rule), ..args })?.run())
    }

    pub fn erc(&self, per_rule: usize) -> Result<Report, AxError> {
        Ok(self.check(&CheckArgs { erc: true, per_rule: Some(per_rule), ..CheckArgs::default() })?.run())
    }

    pub fn last_check(&self) -> Option<Arc<Report>> {
        let revision = self.engine.revision();
        self.engine.ax_cache.0.held(self.engine.drafting(), |verdicts| verdicts.last.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone().filter(|report| report.revision == revision))
    }

    pub fn violation(&self, n: usize) -> Result<Violation, AxError> {
        let Some(report) = self.last_check() else {
            return Err(AxError::new(Fault::NotFound, Some("violation"), format!("no check ran on revision {} of the design", self.engine.revision()), "check numbers the violations; run it first"));
        };
        match report.spots.get(n.wrapping_sub(1)) {
            Some(spot) => Ok(Violation { check: report.check, n, sheet: spot.sheet, at: spot.at, frame: spot.frame }),
            None => Err(AxError::argument("violation", format!("the last check found {} violations", report.spots.len()), "pass a number from its list")),
        }
    }
}

fn mm_area([x1, y1, x2, y2]: [f64; 4]) -> Box2I {
    Box2I::by_corners(V2::new(nm(x1.min(x2)), nm(y1.min(y2))), V2::new(nm(x1.max(x2)), nm(y1.max(y2))))
}

impl CheckJob {
    pub fn run(self) -> Report {
        let (slots, drafted, saved) = (self.slots.clone(), self.drafted, self.saved.is_some());
        let report = self.run_aside();
        if saved {
            return report;
        }
        *slots.verdicts(drafted).last.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(report.clone()));
        report
    }

    pub fn run_aside(self) -> Report {
        let started = Instant::now();
        let CheckJob { run, per_rule, scope, scope_args, revision, names, slots, drafted, ruleset, unmatched_parity, saved } = self;
        if let Some((files, args)) = saved {
            return files.report(&slots.baselines, &args);
        }
        let (check, found, capped) = match run {
            Run::Board { input, board, items } => {
                let items = Sought::with_map(board.clone(), items);
                let (found, capped) = input.run(drc_options(), None, |context, checker, violations, parity| {
                    let markers = DrcMarkers::new(context, checker, violations, parity);
                    (found(&markers, parity, &board, &names, &items), capped_codes(checker, context.board.design, &markers))
                });
                (Checked::Drc, found, capped)
            }
            Run::Gate { scene, input, board, items } => {
                let (found, capped) = gate_found(&slots, scene, input, &board, &names, items);
                (Checked::Drc, found, capped)
            }
            Run::Region { input, region } => {
                let scene = scene::scene(&slots, input);
                let found = scene.global.iter().chain(&scene.local).filter(|f| region.keeps(f.position, &f.uuids)).cloned().collect();
                (Checked::Drc, found, HashSet::new())
            }
            Run::Erc(loaded) => (Checked::Erc, erc_run(&loaded), HashSet::new()),
        };
        let mut report = report(check, scope, revision, found, &capped, per_rule, &names, ruleset.is_some(), started);
        let identities = ruleset.is_some();
        report.ruleset = ruleset;
        report.not_checked = unmatched_parity;
        report.per_rule = per_rule;
        for hint in report.next.iter_mut().filter(|hint| hint.tool == "check" && !hint.args.iter().any(|(name, _)| *name == "box")) {
            let mut args = scope_args.clone();
            args.append(&mut hint.args);
            hint.args = args;
        }
        if !scope_args.is_empty() && check == Checked::Drc {
            report.not_checked = Some("unconnected items, parity and other whole-board rules: kelvin.drc() or a check with no scope runs them");
        }
        if (scope_args.is_empty() || check == Checked::Erc) && !identities {
            let capped = report.rules.iter().filter(|group| group.capped).map(|group| group.rule).collect();
            let totals = Totals { revision, errors: report.errors, warnings: report.warnings, capped };
            let verdicts = slots.verdicts(drafted);
            match check {
                Checked::Drc => verdicts.drc.put(revision, totals),
                Checked::Erc => verdicts.erc.put(revision, totals),
            }
        }
        if identities && scope_args.iter().all(|(name, _)| *name == "erc") {
            slots.baselines.checked(&report);
        }
        report
    }
}

pub(super) fn gate_found(slots: &Arc<Slots>, scene: Input, input: DrcInput, board: &Arc<Board>, names: &Names, items: Arc<BoardItems>) -> (Vec<Found>, HashSet<&'static str>) {
    let scene = scene::scene(slots, scene);
    let items = Sought::with_map(board.clone(), items);
    let options = RunOptions { report_all_track_errors: true, ..drc_options() };
    let (rest, capped) = input.run_only(&REGION_SKIPS, options, |context, checker, violations, parity| {
        let markers = DrcMarkers::new(context, checker, violations, parity);
        (found(&markers, parity, board, names, &items), capped_codes(checker, context.board.design, &markers))
    });
    (scene.global.iter().chain(&scene.local).cloned().chain(rest).collect(), capped)
}

fn refused(error: crate::core::CommandError) -> AxError {
    AxError::new(Fault::Refused, None, error.to_string(), "summary shows what the open design holds")
}

pub(super) fn drc_options() -> RunOptions {
    RunOptions { units: EdaUnits::Mm, report_all_track_errors: false, test_footprints: false }
}

pub(super) fn collect(context: &ReportContext, checker: &DrcEngine, violations: &[Marked], board: &Board, names: &Names, items: &Sought) -> Vec<Found> {
    found(&DrcMarkers::new(context, checker, violations, false), false, board, names, items)
}

pub(super) fn found(markers: &DrcMarkers, parity: bool, board: &Board, names: &Names, items: &Sought) -> Vec<Found> {
    let wanted: Vec<Kiid> = markers.markers.iter().flat_map(|marker| marker.node.items.iter().map(|(uuid, _)| *uuid)).collect();
    items.prime(&wanted);
    markers
        .markers
        .iter()
        .filter(|marker| (parity || marker.page != DrcPage::Parity) && marker.node.severity & (RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING) != 0)
        .map(|marker| {
            let uuids: Vec<Kiid> = marker.node.items.iter().map(|(uuid, _)| *uuid).collect();
            let resolved: Vec<Option<ItemId>> = uuids.iter().map(|uuid| item_at(items, uuid, marker.position, board, names)).collect();
            let located: Vec<ItemId> = resolved.iter().flatten().copied().collect();
            Found {
                code: marker.code.settings_key(),
                severity: marker.node.severity,
                position: marker.position,
                sheet: None,
                named: uuids.iter().zip(&resolved).map(|(uuid, item)| item.map_or_else(|| uuid.to_string(), |item| item_name(board, item))).collect(),
                frame: spot_frame(board, names, marker.position, &located),
                detail: marker.node.text.clone(),
                loose: uuids.iter().zip(&resolved).filter(|(_, item)| !matches!(item, Some(ItemId::Footprint(_) | ItemId::Pad { .. }))).map(|(uuid, _)| *uuid).collect(),
                provider: marker.provider(),
                uuids,
            }
        })
        .collect()
}

fn item_at(items: &Sought, uuid: &Kiid, at: V2, board: &Board, names: &Names) -> Option<ItemId> {
    match items.sharing_or_first(uuid) {
        (shared, first) if shared.is_empty() => first,
        (shared, _) => shared.iter().copied().min_by_key(|&item| names.item_box(board, item).map_or(i64::MAX, |bbox| squared_gap(bbox, at))),
    }
}

fn squared_gap(bbox: Box2I, at: V2) -> i64 {
    let gap = |low: i64, high: i64, at: i64| (low - at).max(at - high).max(0);
    let (dx, dy) = (gap(bbox.left() as i64, bbox.right() as i64, at.x as i64), gap(bbox.top() as i64, bbox.bottom() as i64, at.y as i64));
    dx * dx + dy * dy
}

pub(super) fn reach_needed(checker: &DrcEngine, board: &crate::pcb::expr::ExprBoard, max_clearance: i32) -> i32 {
    let worst = |ty| checker.query_worst_constraint(ty, false).map_or(0, |constraint| constraint.value.min());
    max_clearance.max(worst(DrcConstraintType::SilkClearance)).max(worst(DrcConstraintType::CourtyardClearance)).max(board.design.silk_clearance)
}

pub(super) fn capped_codes(checker: &DrcEngine, design: &BoardDesignSettings, markers: &DrcMarkers) -> HashSet<&'static str> {
    DrcCode::ALL
        .into_iter()
        .filter(|&code| !design.ignore(code) && checker.is_error_limit_exceeded(code) && markers.markers.iter().any(|marker| marker.code == code))
        .map(DrcCode::settings_key)
        .collect()
}

fn spot_frame(board: &Board, names: &Names, at: V2, items: &[ItemId]) -> Box2I {
    let mut frame = Box2I::by_corners(at, at);
    for &item in items {
        if let Some(bbox) = names.item_box(board, item) {
            frame.merge(&bbox);
        }
    }
    frame.intersect(&Box2I::by_corners(V2::new(at.x - FRAME_REACH_NM, at.y - FRAME_REACH_NM), V2::new(at.x + FRAME_REACH_NM, at.y + FRAME_REACH_NM)))
}

fn erc_run(loaded: &LoadedSchematic) -> Vec<Found> {
    let found = run_erc(loaded, None, false, |netlist, settings, markers| {
        let listed = ErcMarkers::new(netlist, settings, markers, Units::Mm);
        let schematic = &netlist.loaded.schematic;
        let sheet_of = |path: &str| schematic.hierarchy.iter().position(|sheet| sheet.path.as_string() == path);
        listed
            .markers
            .iter()
            .filter(|marker| marker.node.severity & (RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING) != 0)
            .map(|marker| {
                let items: Vec<Kiid> = marker.node.items.iter().map(|(uuid, _)| *uuid).collect();
                Found {
                    uuids: items.clone(),
                    loose: items.iter().copied().filter(|&uuid| !sch_is_part_or_pin(schematic, uuid)).collect(),
                    code: marker.code.key(),
                    severity: marker.node.severity,
                    position: marker.position,
                    sheet: sheet_of(&marker.sheet),
                    named: items.iter().map(|&uuid| sch_name(schematic, uuid)).collect(),
                    frame: Box2I::by_corners(marker.position, marker.position),
                    detail: marker.node.text.clone(),
                    provider: crate::pcb::drc::report::NO_PROVIDER,
                }
            })
            .collect::<Vec<_>>()
    });
    found.unwrap_or_default()
}

fn scope_text(scope: &Scope, erc: bool) -> String {
    match scope {
        _ if erc => "schematic".to_owned(),
        Scope::Board => "board".to_owned(),
        Scope::Area(area) => format!("box {},{},{},{} mm", mm(area.left().into()), mm(area.top().into()), mm(area.right().into()), mm(area.bottom().into())),
        Scope::Parts(parts) => format!("parts {}", parts.join(",")),
    }
}

#[allow(clippy::too_many_arguments)]
fn report(check: Checked, scope: String, revision: u64, mut found: Vec<Found>, capped: &HashSet<&'static str>, per_rule: usize, names: &Names, identities: bool, started: Instant) -> Report {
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
            capped: capped.contains(code),
            hint: rule_hint(check, code),
            violations: Vec::new(),
        })
        .collect();
    let mut first_capped = None;
    for f in found {
        if capped.contains(f.code) && first_capped.is_none() {
            first_capped = Some(f.position);
        }
        spots.push(Spotted { sheet: f.sheet, at: f.position, frame: f.frame });
        let group = rules.iter_mut().find(|group| group.rule == f.code && (group.severity == "error") == (f.severity & RPT_SEVERITY_ERROR != 0)).expect("every finding has its rule");
        if group.violations.len() >= per_rule {
            continue;
        }
        let (x, y) = match check {
            Checked::Drc => (mm(f.position.x.into()), mm(f.position.y.into())),
            Checked::Erc => (sch_mm(f.position.x.into()), sch_mm(f.position.y.into())),
        };
        let sheet = f.sheet.map(|k| names.sheet(k).to_owned());
        let detail = f.detail.strip_prefix("Warning: ").or_else(|| f.detail.strip_prefix("Error: ")).unwrap_or(&f.detail).to_owned();
        group.violations.push(Spot { n: spots.len(), x, y, sheet, items: f.named.join(", "), ids: f.loose.iter().map(|uuid| super::handles::handle(*uuid)).collect::<Vec<_>>().join(" "), uuids: if identities { f.uuids.iter().map(ToString::to_string).collect() } else { Vec::new() }, detail });
    }
    let mut next = Vec::new();
    if let Some(first) = rules.first().and_then(|group| group.violations.first()) {
        next.push(Hint::new("render", "look at the first violation").arg("violation", first.n));
    }
    if rules.iter().any(|group| group.count > group.violations.len()) {
        next.push(Hint::new("check", "list more of each rule").arg("per_rule", json!(per_rule.max(5) * 4)));
    }
    if let Some(at) = first_capped {
        let (x, y) = (mm(at.x.into()), mm(at.y.into()));
        let span = CAPPED_SPAN_MM;
        next.push(Hint::new("check", "KiCad stops a rule at 199 (499 for clearance and unconnected items); a box check counts past the limit, here around the first capped violation").arg("box", json!([x - span, y - span, x + span, y + span])));
    }
    Report { check, scope, revision, errors, warnings, ruleset: None, not_checked: None, unread: None, per_rule, took_ms: started.elapsed().as_millis() as u64, rules, spots, next }
}

fn rule_hint(check: Checked, code: &str) -> &'static str {
    match (check, code) {
        (Checked::Drc, "clearance" | "hole_clearance" | "shorting_items" | "tracks_crossing") => "move one item away or reroute the track; a find near the spot lists what is close",
        (Checked::Drc, "courtyards_overlap" | "pth_inside_courtyard" | "npth_inside_courtyard") => "move one of the parts apart with the item.move command; a find near the part lists its neighbours",
        (Checked::Drc, "unconnected_items") => "route the connection between the two items named",
        (Checked::Drc, "copper_edge_clearance" | "silk_edge_clearance") => "move the item away from the board edge",
        (Checked::Drc, "silk_overlap" | "silk_over_copper" | "text_height" | "text_thickness") => "move or resize the silkscreen text, or lower the rule to a warning",
        (Checked::Drc, "track_width" | "annular_width" | "via_diameter" | "drill_out_of_range" | "connection_width") => "change the size with the item.set command, or in the net class",
        (Checked::Drc, "starved_thermal") => "add copper to the thermal spokes or connect the pad solidly",
        (Checked::Drc, "track_dangling" | "via_dangling") => "delete the stub or finish the connection",
        (Checked::Drc, "lib_footprint_mismatch" | "lib_footprint_issues") => "update the footprint from its library, or exclude the marker",
        (Checked::Erc, "pin_not_connected") => "wire the pin or place a no-connect flag on it",
        (Checked::Erc, "power_pin_not_driven" | "pin_not_driven") => "drive the net (a power flag or a source pin)",
        (Checked::Erc, "pin_to_pin" | "label_dangling" | "wire_dangling") => "inspect the items; fix the wiring or the pin types",
        _ => "inspect the items named; render the violation to see it",
    }
}
