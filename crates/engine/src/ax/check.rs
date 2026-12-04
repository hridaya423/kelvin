use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::core::checks::{DrcInput, ScopedDrc, erc_input, run_erc};
use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_WARNING};
use crate::kiid::Kiid;
use crate::libeval::drc_rule::DrcConstraintType;
use crate::libeval::units::EdaUnits;
use crate::pcb::board::Board;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::drc::cache::max_clearance_value;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::engine::DrcEngine;
use crate::pcb::drc::marker_list::{DrcMarkers, DrcPage};
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::drc::report::{ReportContext, Violation as Marked};
use crate::pcb::expr::item::ItemId;
use crate::sch::eeschema_helpers::LoadedSchematic;
use crate::sch::erc::describe::Units;
use crate::sch::erc::marker_list::ErcMarkers;

use super::error::{AxError, Fault};
use super::find::{DEFAULT_RADIUS_MM, Place};
use super::names::{Names, item_name, sch_name};
use super::region::{EXACT_REACH, Named, Region, RuleReach, board_reach, frame};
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
    pub took_ms: u64,
    pub rules: Vec<RuleGroup>,
    #[serde(skip)]
    pub spots: Vec<Spotted>,
    #[serde(skip)]
    pub next: Vec<Hint>,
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
struct Found {
    uuids: Vec<Kiid>,
    code: &'static str,
    severity: i32,
    position: V2,
    sheet: Option<usize>,
    named: Vec<String>,
    frame: Box2I,
    detail: String,
}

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

const GLOBAL_CODES: [DrcCode; 9] = [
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

pub struct Scene {
    scoped: ScopedDrc,
    board: Board,
    frame: Board,
    named: Named,
    local: bool,
    global: Vec<Found>,
}

impl std::fmt::Debug for Scene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scene").field("local", &self.local).field("global", &self.global.len()).finish()
    }
}

impl Scene {
    fn build(template: DrcInput, board: &Board, names: &Names, items: &HashMap<Kiid, ItemId>) -> Scene {
        let rules = RuleReach::of(template.rules_text());
        let (scoped, prepared) = template.scoped();
        let frame = frame(&prepared);
        let ignored: Vec<DrcCode> = match rules.local {
            true => DrcCode::ALL.into_iter().filter(|code| !GLOBAL_CODES.contains(code)).collect(),
            false => REGION_SKIPS.to_vec(),
        };
        let (global, propagated) = scoped.run(prepared, true, &ignored, |context, checker, violations| collect(context, checker, violations, board, names, items));
        Scene { named: rules.named(&propagated), scoped, board: propagated, frame, local: rules.local, global }
    }
}

pub struct CheckJob {
    run: Run,
    per_rule: usize,
    scope: String,
    scope_args: Vec<(&'static str, Value)>,
    revision: u64,
    names: Arc<Names>,
    slots: Arc<Slots>,
}

enum Run {
    Board { input: DrcInput, board: Arc<Board>, items: Arc<HashMap<Kiid, ItemId>> },
    Region { template: Option<DrcInput>, region: Region, board: Arc<Board>, items: Arc<HashMap<Kiid, ItemId>> },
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
        let per_rule = args.per_rule.unwrap_or(DEFAULT_PER_RULE);
        let scope_args: Vec<(&'static str, Value)> = match serde_json::to_value(CheckArgs { per_rule: None, ..args.clone() }) {
            Ok(Value::Object(map)) => map.into_iter().filter_map(|(key, value)| ["erc", "box", "near", "radius", "parts"].into_iter().find(|name| *name == key).map(|name| (name, value))).collect(),
            _ => Vec::new(),
        };
        let run = if args.erc {
            if self.engine.design().schematic.is_none() {
                return Err(AxError::no_schematic());
            }
            Run::Erc(Box::new(erc_input(self.engine).map_err(refused)?))
        } else {
            let board = self.engine.design().board.as_ref().map(|(_, board)| board.clone()).ok_or_else(AxError::no_board)?;
            let items = self.engine.board_items();
            let template = || match self.engine.ax_cache.0.scenes.peek(self.engine.revision()) {
                Some(_) => Ok(None),
                None => DrcInput::new(self.engine).map(Some).map_err(refused),
            };
            match &scope {
                Scope::Board => Run::Board { input: DrcInput::new(self.engine).map_err(refused)?, board, items },
                Scope::Area(area) => Run::Region { template: template()?, region: Region::around(&board, &self.names, *area), board, items },
                Scope::Parts(parts) => {
                    let mut targets = Vec::new();
                    for name in parts {
                        targets.extend(self.board_items_named(name)?);
                    }
                    Run::Region { template: template()?, region: Region::of_items(&board, &self.names, &targets), board, items }
                }
            }
        };
        Ok(CheckJob { run, per_rule, scope: scope_text(&scope, args.erc), scope_args, revision: self.engine.revision(), names: self.names.clone(), slots: self.engine.ax_cache.0.clone() })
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
        self.engine.ax_cache.0.last.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone().filter(|report| report.revision == self.engine.revision())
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
        let slots = self.slots.clone();
        let report = self.run_aside();
        *slots.last.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(report.clone()));
        report
    }

    pub fn run_aside(self) -> Report {
        let started = Instant::now();
        let CheckJob { run, per_rule, scope, scope_args, revision, names, slots } = self;
        let (check, found, capped) = match run {
            Run::Board { input, board, items } => {
                let (found, capped) = input.run(drc_options(), None, |context, checker, violations, _| {
                    let markers = DrcMarkers::new(context, checker, violations, false);
                    (found(&markers, &board, &names, &items), capped_codes(checker, context.board.design, &markers))
                });
                (Checked::Drc, found, capped)
            }
            Run::Region { template, region, board, items } => {
                let scene = match (slots.scenes.peek(revision), template) {
                    (Some(scene), _) => scene,
                    (None, Some(template)) => slots.scenes.get(revision, || Scene::build(template, &board, &names, &items)),
                    (None, None) => unreachable!("a region check without a scene carries its template"),
                };
                let mut found: Vec<Found> = scene.global.iter().filter(|f| region.keeps(f.position, &f.uuids)).cloned().collect();
                if scene.local {
                    let ignored: Vec<DrcCode> = REGION_SKIPS.iter().chain(&GLOBAL_CODES).copied().collect();
                    let reach = *slots.clearances.get(revision, || board_reach(&scene.board));
                    let mut needed = slots.margin.peek(revision).map_or(reach, |known| (*known).max(reach));
                    loop {
                        let sub = region.sub_board(&scene.board, &scene.frame, &scene.named, &names, needed.saturating_add(EXACT_REACH));
                        let ((local, wanted), _) = scene.scoped.run(sub, false, &ignored, |context, checker, violations| {
                            let local: Vec<Found> = collect(context, checker, violations, &board, &names, &items).into_iter().filter(|f| region.keeps(f.position, &f.uuids)).collect();
                            (local, reach_needed(checker, context.board))
                        });
                        slots.margin.put(revision, wanted.max(needed));
                        if wanted > needed {
                            needed = wanted;
                            continue;
                        }
                        found.extend(local);
                        break;
                    }
                }
                (Checked::Drc, found, HashSet::new())
            }
            Run::Erc(loaded) => (Checked::Erc, erc_run(&loaded), HashSet::new()),
        };
        let mut report = report(check, scope, revision, found, &capped, per_rule, &names, started);
        for hint in report.next.iter_mut().filter(|hint| hint.tool == "check" && !hint.args.iter().any(|(name, _)| *name == "box")) {
            let mut args = scope_args.clone();
            args.append(&mut hint.args);
            hint.args = args;
        }
        if !scope_args.is_empty() && check == Checked::Drc {
            report.next.push(Hint::new("check", "a scoped check leaves out unconnected items, isolated copper, creepage, slivers, lengths, skew, via counts, diff pairs and parity with the schematic and the libraries; the whole-board check runs them"));
        }
        if scope_args.is_empty() || check == Checked::Erc {
            let capped = report.rules.iter().filter(|group| group.capped).map(|group| group.rule).collect();
            let totals = Totals { revision, errors: report.errors, warnings: report.warnings, capped };
            match check {
                Checked::Drc => slots.drc.put(revision, totals),
                Checked::Erc => slots.erc.put(revision, totals),
            }
        }
        report
    }
}

fn refused(error: crate::core::CommandError) -> AxError {
    AxError::new(Fault::Refused, None, error.to_string(), "summary shows what the open design holds")
}

fn drc_options() -> RunOptions {
    RunOptions { units: EdaUnits::Mm, report_all_track_errors: false, test_footprints: false }
}

fn collect(context: &ReportContext, checker: &DrcEngine, violations: &[Marked], board: &Board, names: &Names, items: &HashMap<Kiid, ItemId>) -> Vec<Found> {
    found(&DrcMarkers::new(context, checker, violations, false), board, names, items)
}

fn found(markers: &DrcMarkers, board: &Board, names: &Names, items: &HashMap<Kiid, ItemId>) -> Vec<Found> {
    markers
        .markers
        .iter()
        .filter(|marker| marker.page != DrcPage::Parity && marker.node.severity & (RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING) != 0)
        .map(|marker| {
            let uuids: Vec<Kiid> = marker.node.items.iter().map(|(uuid, _)| *uuid).collect();
            let located: Vec<ItemId> = uuids.iter().filter_map(|uuid| items.get(uuid).copied()).collect();
            Found {
                code: marker.code.settings_key(),
                severity: marker.node.severity,
                position: marker.position,
                sheet: None,
                named: uuids.iter().map(|uuid| items.get(uuid).map_or_else(|| uuid.to_string(), |&item| item_name(board, item))).collect(),
                frame: spot_frame(board, names, marker.position, &located),
                detail: marker.node.text.clone(),
                uuids,
            }
        })
        .collect()
}

fn reach_needed(checker: &DrcEngine, board: &crate::pcb::expr::ExprBoard) -> i32 {
    let worst = |ty| checker.query_worst_constraint(ty, false).map_or(0, |constraint| constraint.value.min());
    max_clearance_value(checker, board).max(worst(DrcConstraintType::SilkClearance)).max(worst(DrcConstraintType::CourtyardClearance)).max(board.design.silk_clearance)
}

fn capped_codes(checker: &DrcEngine, design: &BoardDesignSettings, markers: &DrcMarkers) -> HashSet<&'static str> {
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
                    code: marker.code.key(),
                    severity: marker.node.severity,
                    position: marker.position,
                    sheet: sheet_of(&marker.sheet),
                    named: items.iter().map(|&uuid| sch_name(schematic, uuid)).collect(),
                    frame: Box2I::by_corners(marker.position, marker.position),
                    detail: marker.node.text.clone(),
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
fn report(check: Checked, scope: String, revision: u64, mut found: Vec<Found>, capped: &HashSet<&'static str>, per_rule: usize, names: &Names, started: Instant) -> Report {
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
        group.violations.push(Spot { n: spots.len(), x, y, sheet, items: f.named.join(", "), detail });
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
    Report { check, scope, revision, errors, warnings, took_ms: started.elapsed().as_millis() as u64, rules, spots, next }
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
