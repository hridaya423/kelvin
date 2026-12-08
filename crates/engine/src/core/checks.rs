use crate::core::ReadScope;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::queries::QueryDef;
use super::{CommandError, Engine};
use crate::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
use crate::libeval::drc_rule::Severity;
use crate::libeval::units::EdaUnits;
use crate::pcb::component_class::ComponentClassSettings;
use crate::pcb::board::Board;
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::footprint::FP_BOARD_ONLY;
use crate::pcb::pad::PadProp;
use crate::pcb::padstack::ZONE_CONNECTION_INHERITED;
use crate::pcb::drc::cache::{MaxClearances, RunCaches};
use crate::pcb::expr::ExprBoard;
use crate::pcb::drc::code::DrcCode;
use crate::kiid::Kiid;
use crate::pcb::drc::describe::item_description;
use crate::pcb::drc::engine::{DrcEngine, RulesError};
use crate::pcb::drc::inspection::Inspector;
use crate::pcb::drc::interactive_courtyard_clearance::interactive_courtyard_conflicts;
use crate::pcb::layer::F_CU;
use crate::pcb::drc::job::{BoardSettings, DrcBoard, board_drawing_sheet, schematic_netlist};
use crate::pcb::drc::marker_list::{DrcMarkers, drc_lists};
use crate::pcb::drc::phase::phase;
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::drc::report::{Providers, ReportContext, Violation, effective_exclusions, resolve_exclusions};
use crate::pcb::drc::silk_clearance::{SilkCarry, SilkHits};
use crate::pcb::drc::run::run_tests;
use crate::pcb::drc::show_matches::get_items_matching_rule;
use crate::pcb::export::{BoardFile, DateTime, Reporter};
use crate::pcb::text_vars;
use crate::project::drawing_sheet::DrawingSheet;
use crate::progress_reporter::ProgressReporter;
use crate::project::project_file::ProjectFile;
use crate::rc_tree::{MarkerNode, Page};
use crate::sch::eeschema_helpers::{LoadedSchematic, same_file};
use crate::sch::erc::describe::Units;
use crate::sch::erc::item::{ErcCode, Marker, RPT_SEVERITY_IGNORE};
use crate::sch::erc::marker_list::erc_lists;
use crate::sch::erc::settings::ErcSettings;
use crate::sch::erc::{self, report};
use crate::sch::hierarchy::compare_page_num;
use crate::sch::netlist::{Netlist, with_loaded};
use crate::sch::project_top_level_sheets;

#[derive(Debug, Clone, PartialEq)]
pub struct CheckSettings {
    pub drc_exclusions: BTreeMap<String, String>,
    pub drc_severities: BTreeMap<DrcCode, Severity>,
    pub erc_exclusions: BTreeMap<String, String>,
    pub erc_severities: BTreeMap<ErcCode, i32>,
}

impl CheckSettings {
    pub fn load(project: &ProjectFile) -> CheckSettings {
        let drc = BoardDesignSettings::load(Some(project), &Board::default());
        let erc = ErcSettings::from_project(Some(project));
        CheckSettings {
            drc_exclusions: with_comments(&drc.drc_exclusions, &drc.drc_exclusion_comments),
            drc_severities: DrcCode::WITH_SEVERITIES.into_iter().map(|code| (code, drc.severity(code))).collect(),
            erc_exclusions: with_comments(&erc.exclusions, &erc.exclusion_comments),
            erc_severities: ErcCode::WITH_SEVERITIES.iter().map(|&code| (code, erc.severity(code))).collect(),
        }
    }

    pub fn write(&self, project: &mut ProjectFile) {
        let saved = CheckSettings::load(project);
        if saved.drc_exclusions != self.drc_exclusions {
            project.set("board.design_settings.drc_exclusions", exclusions_json(&self.drc_exclusions));
        }
        if saved.drc_severities != self.drc_severities {
            let severities = self.drc_severities.iter().map(|(code, severity)| (code.settings_key(), *severity as i32));
            project.set("board.design_settings.rule_severities", severities_json(severities));
        }
        if saved.erc_exclusions != self.erc_exclusions {
            project.set("erc.erc_exclusions", exclusions_json(&self.erc_exclusions));
        }
        if saved.erc_severities != self.erc_severities {
            project.set("erc.rule_severities", severities_json(self.erc_severities.iter().map(|(code, severity)| (code.key(), *severity))));
        }
    }
}

fn with_comments(exclusions: &BTreeSet<String>, comments: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    exclusions.iter().map(|entry| (entry.clone(), comments.get(entry).cloned().unwrap_or_default())).collect()
}

fn exclusions_json(exclusions: &BTreeMap<String, String>) -> Value {
    Value::Array(exclusions.iter().map(|(entry, comment)| json!([entry, comment])).collect())
}

fn severities_json<'a>(severities: impl Iterator<Item = (&'a str, i32)>) -> Value {
    let name = |severity: i32| match severity {
        RPT_SEVERITY_IGNORE => "ignore",
        RPT_SEVERITY_WARNING => "warning",
        _ => "error",
    };
    Value::Object(severities.map(|(key, severity)| (key.to_string(), json!(name(severity)))).collect())
}

fn project_file(engine: &Engine) -> Option<ProjectFile> {
    engine.project.as_ref().map(|project| project.file.clone())
}

pub(crate) fn rules_fingerprint(engine: &Engine, erc: bool) -> String {
    use std::hash::{Hash, Hasher};
    let sections: &[&str] = if erc { &["erc", "schematic.connection_grid_size"] } else { &["net_settings", "component_class_settings"] };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let project = project_file(engine);
    for section in sections {
        project.as_ref().and_then(|file| file.get(section)).map(ToString::to_string).hash(&mut hasher);
    }
    if !erc {
        engine.design().drc_rules.hash(&mut hasher);
        if let Some((_, board)) = &engine.design().board {
            format!("{:?}", BoardDesignSettings::load(project.as_ref(), board)).hash(&mut hasher);
            let design = &board.design;
            (design.allow_soldermask_bridges_in_fps, design.tent_vias_front, design.tent_vias_back, format!("{:?}", board.enabled_layers)).hash(&mut hasher);
            check_overrides(board).hash(&mut hasher);
        }
    }
    format!("{:016x}", hasher.finish())
}

fn check_overrides(board: &Board) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for footprint in &board.footprints {
        let own = (footprint.clearance, footprint.solder_mask_margin, (footprint.zone_connection != ZONE_CONNECTION_INHERITED).then_some(footprint.zone_connection));
        let allowed = (footprint.allow_solder_mask_bridges, footprint.allow_missing_courtyard, footprint.attributes & FP_BOARD_ONLY != 0);
        let tied = (&footprint.net_tie_pad_groups, footprint.duplicate_pad_numbers_are_jumpers, &footprint.jumper_pad_groups);
        if own != (None, None, None) || allowed != (false, false, false) || !tied.0.is_empty() || tied.1 || !tied.2.is_empty() {
            found.insert(format!("{} {own:?} {allowed:?} {tied:?}", footprint.uuid));
        }
        for pad in &footprint.pads {
            let layers: Vec<_> = pad.padstack.copper_props.iter().map(|(layer, props)| (layer, props.clearance, props.zone_connection.filter(|&to| to != ZONE_CONNECTION_INHERITED))).filter(|(_, clearance, to)| clearance.is_some() || to.is_some()).collect();
            let masks = (pad.padstack.solder_mask_margin, pad.padstack.back_solder_mask_margin);
            if !layers.is_empty() || masks != (None, None) || pad.property != PadProp::None {
                found.insert(format!("{} {layers:?} {masks:?} {:?}", pad.uuid, pad.property));
            }
        }
    }
    let rule_areas = board.zones.iter().chain(board.footprints.iter().flat_map(|footprint| &footprint.zones)).filter(|zone| zone.is_rule_area);
    for zone in rule_areas {
        let allowed = (zone.do_not_allow_tracks, zone.do_not_allow_vias, zone.do_not_allow_pads, zone.do_not_allow_zone_fills, zone.do_not_allow_footprints);
        found.insert(format!("{} {} {:?} {allowed:?} {:?}", zone.uuid, zone.name, zone.layers, zone.outline));
    }
    found
}

fn edit_checks(commit: &mut Commit, change: impl FnOnce(&mut CheckSettings)) -> Result<(), CommandError> {
    commit.edit_project(|file| {
        let mut checks = CheckSettings::load(file);
        change(&mut checks);
        checks.write(file);
        Ok(())
    })
}

const SEVERITIES: ArgDef = ArgDef::new("severities", ArgKind::Texts, "The severity filter of the dialog: any of error, warning and exclusion.")
    .default(r#"["error", "warning"]"#);
const UNITS: ArgDef = ArgDef::new("units", ArgKind::Text, "The units of the item descriptions.").values(&["mm", "mils", "in"]).default(r#""mm""#);
const ALL_TRACK_ERRORS: ArgDef = ArgDef::new("all_track_errors", ArgKind::Bool, "Report all errors of each track, not only the first.").default("false");
const SHOW_ALL_ERRORS: ArgDef = ArgDef::new("show_all_errors", ArgKind::Bool, "Mark every pin of a net that no pin drives, not only the first (the option Show all errors of the ERC window).").default("false");
const PARITY: ArgDef =
    ArgDef::new("parity", ArgKind::Bool, "Test the parity of the board with the schematic file beside it, as saved.").default("false");
const FORMAT: ArgDef = ArgDef::new("format", ArgKind::Text, "The report file format.").values(&["report", "json"]).default(r#""report""#);
const MARKER: ArgDef = ArgDef::new("marker", ArgKind::Text, "The key of the marker, as the markers query gives it.").required();
const COMMENT: ArgDef = ArgDef::new("comment", ArgKind::Text, "The comment of the exclusion.").default(r#""""#);
const SEVERITY: ArgDef = ArgDef::new("severity", ArgKind::Text, "The new severity of the test.").required().values(&["error", "warning", "ignore"]);
const DRC_CODE: ArgDef = ArgDef::new("code", ArgKind::Text, "The test, by its key in the report, such as clearance.").required();
const ERC_CODE: ArgDef = ArgDef::new("code", ArgKind::Text, "The test, by its key in the report, such as pin_not_connected.").required();

pub(super) const DRC_MARKERS: QueryDef = QueryDef {
    name: "drc.markers",
    effects: &[],
    scope: ReadScope::Board,
    title: "Run DRC",
    description: "Runs the design rules check of the board as the DRC window runs it, with the zones as they are \
                  filled, and returns the window's lists. Each page (violations, unconnected items, schematic parity) \
                  holds the markers that the severity filter shows, errors before warnings, at most 1,000, in the \
                  order of next and previous marker; a marker has its key for the exclusion commands, its text, its \
                  items, and the comment of its exclusion. Also the error, warning and exclusion counts of the \
                  badges, and the ignored tests.",
    args: &[SEVERITIES, UNITS, ALL_TRACK_ERRORS, PARITY],
    run: drc_markers,
};

pub(super) const DRC_REPORT: QueryDef = QueryDef {
    name: "drc.report",
    effects: &[],
    scope: ReadScope::Board,
    title: "DRC report",
    description: "Runs the design rules check and returns the report file that Save of the DRC window writes, in the \
                  text or JSON format of kicad-cli pcb drc, with the markers that the severity filter shows.",
    args: &[FORMAT, SEVERITIES, UNITS, ALL_TRACK_ERRORS, PARITY],
    run: drc_report,
};

pub(super) const ERC_MARKERS: QueryDef = QueryDef {
    name: "erc.markers",
    effects: &[],
    scope: ReadScope::Schematic,
    title: "Run ERC",
    description: "Runs the electrical rules check of the schematic as the ERC window runs it, with the annotation \
                  check, and returns the window's lists: the violations that the severity filter shows, errors before \
                  warnings, in the order of next and previous marker, each with its key for the exclusion commands, \
                  its text, its items, and the comment of its exclusion; the error, warning and exclusion counts; \
                  and the ignored tests.",
    args: &[SEVERITIES, UNITS, SHOW_ALL_ERRORS],
    run: erc_markers,
};

pub(super) const ERC_REPORT: QueryDef = QueryDef {
    name: "erc.report",
    effects: &[],
    scope: ReadScope::Schematic,
    title: "ERC report",
    description: "Runs the electrical rules check and returns the report file that Save of the ERC window writes, in \
                  the text or JSON format of kicad-cli sch erc, with the markers that the severity filter shows.",
    args: &[FORMAT, SEVERITIES, UNITS, SHOW_ALL_ERRORS],
    run: erc_report,
};

pub(super) const DRC_EXCLUDE: CommandDef = CommandDef {
    name: "drc.exclude",
    effects: &[],
    title: "Exclude DRC violation",
    description: "Excludes a DRC marker, with a comment, as Exclude this violation of the DRC window does. The \
                  exclusion lives in the project file.",
    args: &[MARKER, COMMENT],
    kicad_actions: &[],
    run: drc_exclude,
};

pub(super) const DRC_INCLUDE: CommandDef = CommandDef {
    name: "drc.include",
    effects: &[],
    title: "Remove DRC exclusion",
    description: "Removes the exclusion of a DRC marker and its comment, as Remove exclusion of the DRC window does.",
    args: &[MARKER],
    kicad_actions: &[],
    run: drc_include,
};

pub(super) const DRC_SET_SEVERITY: CommandDef = CommandDef {
    name: "drc.set_severity",
    effects: &[],
    title: "Change DRC severity",
    description: "Sets the severity of a design rules test: error, warning, or ignore, which moves it to the ignored \
                  tests. The severities live in the project file.",
    args: &[DRC_CODE, SEVERITY],
    kicad_actions: &[],
    run: drc_set_severity,
};

pub(super) const ERC_EXCLUDE: CommandDef = CommandDef {
    name: "erc.exclude",
    effects: &[],
    title: "Exclude ERC violation",
    description: "Excludes an ERC marker, with a comment, as Exclude this violation of the ERC window does. The \
                  exclusion lives in the project file.",
    args: &[MARKER, COMMENT],
    kicad_actions: &[],
    run: erc_exclude,
};

pub(super) const ERC_INCLUDE: CommandDef = CommandDef {
    name: "erc.include",
    effects: &[],
    title: "Remove ERC exclusion",
    description: "Removes the exclusion of an ERC marker and its comment, as Remove exclusion of the ERC window does.",
    args: &[MARKER],
    kicad_actions: &[],
    run: erc_include,
};

pub(super) const ERC_SET_SEVERITY: CommandDef = CommandDef {
    name: "erc.set_severity",
    effects: &[],
    title: "Change ERC severity",
    description: "Sets the severity of an electrical rules test: error, warning, or ignore, which moves it to the \
                  ignored tests. The severities live in the project file.",
    args: &[ERC_CODE, SEVERITY],
    kicad_actions: &[],
    run: erc_set_severity,
};

fn severity_bits(args: &Args) -> Result<i32, CommandError> {
    let mut bits = 0;
    for name in args.texts("severities") {
        bits |= match name.as_str() {
            "error" => RPT_SEVERITY_ERROR,
            "warning" => RPT_SEVERITY_WARNING,
            "exclusion" => RPT_SEVERITY_EXCLUSION,
            other => return Err(CommandError::argument("severities", format!("{other:?} is not error, warning or exclusion"))),
        };
    }
    Ok(bits)
}

fn severity_name(severity: i32) -> &'static str {
    match severity {
        RPT_SEVERITY_EXCLUSION => "exclusion",
        RPT_SEVERITY_WARNING => "warning",
        _ => "error",
    }
}

fn marker_json(node: &MarkerNode) -> Value {
    let items: Vec<Value> = node.items.iter().map(|(id, text)| json!({ "id": id.to_string(), "text": text })).collect();
    let mut entry = json!({ "key": node.key, "severity": severity_name(node.severity), "text": node.text, "items": items });
    if let Some(comment) = &node.comment {
        entry["comment"] = json!(comment);
    }
    entry
}

fn page_json(page: &Page) -> Value {
    json!({ "title": page.title, "markers": page.markers.iter().map(marker_json).collect::<Vec<_>>() })
}

fn ignored_json<C: Copy>(title: &str, tests: &[(C, String)], key: impl Fn(C) -> &'static str) -> Value {
    json!({ "title": title, "tests": tests.iter().map(|(code, text)| json!({ "code": key(*code), "text": text })).collect::<Vec<_>>() })
}

#[derive(Clone)]
pub struct DrcInput {
    path: PathBuf,
    pub(super) board: Board,
    project: Option<ProjectFile>,
    rules: Option<String>,
    rules_file: String,
    netlist: Option<crate::pcb::netlist_reader::Netlist>,
}

impl DrcInput {
    pub(crate) fn test_parity_with_the_open_schematic(&mut self, engine: &Engine) -> Result<(), CommandError> {
        self.netlist = Some(super::sync::netlist_of_schematic(engine.design(), engine.project.as_ref())?);
        Ok(())
    }

    pub fn new(engine: &Engine) -> Result<DrcInput, CommandError> {
        let board = engine.design().board.as_ref().map(|(_, board)| (**board).clone());
        DrcInput::with_board(engine, board.ok_or_else(|| CommandError::Refused("the design has no board to check".to_string()))?)
    }

    pub fn with_board(engine: &Engine, board: Board) -> Result<DrcInput, CommandError> {
        let design = engine.design();
        let Some((path, _)) = &design.board else {
            return Err(CommandError::Refused("the design has no board to check".to_string()));
        };
        Ok(DrcInput {
            path: path.clone(),
            board,
            project: project_file(engine),
            rules: design.drc_rules.clone(),
            rules_file: design.drc_rules_file().map(|file| file.to_string_lossy().into_owned()).unwrap_or_default(),
            netlist: None,
        })
    }

    pub fn refill_zones(&mut self, progress: &ProgressReporter) -> Option<Board> {
        progress.advance_phase("Refilling all zones...");
        let unfilled = self.board.clone();
        crate::pcb::zone_fill::fill_board_zones_with_progress(&mut self.board, &self.path, progress);
        if progress.is_cancelled() {
            self.board = unfilled;
            return None;
        }
        Some(self.board.clone())
    }

    pub fn run<T>(self, options: RunOptions, progress: Option<&ProgressReporter>, use_run: impl FnOnce(&ReportContext, &DrcEngine, &[Violation], bool) -> T) -> T {
        self.run_codes(None, options, progress, use_run)
    }

    pub fn run_only<T>(self, codes: &[DrcCode], options: RunOptions, use_run: impl FnOnce(&ReportContext, &DrcEngine, &[Violation], bool) -> T) -> T {
        self.run_codes(Some(codes), options, None, use_run)
    }

    fn run_codes<T>(self, only: Option<&[DrcCode]>, mut options: RunOptions, progress: Option<&ProgressReporter>, use_run: impl FnOnce(&ReportContext, &DrcEngine, &[Violation], bool) -> T) -> T {
        let DrcInput { path, mut board, project, rules, rules_file, netlist } = self;
        text_vars::set_project(&mut board, &path);
        board.synchronize_properties();
        let drawing_sheet = board_drawing_sheet(&path, &board, project.as_ref(), &mut Reporter::default());
        let mut drc = DrcBoard::new(&path, board, project);
        drc.state.drawing_sheet = Some(drawing_sheet);
        if netlist.is_some() {
            drc.state.netlist = netlist;
            options.test_footprints = true;
        } else if options.test_footprints {
            match schematic_netlist(&path.with_extension("kicad_sch")) {
                Ok(netlist) => drc.state.netlist = Some(netlist),
                Err(_) => options.test_footprints = false,
            }
        }
        drc.finish_connectivity();
        for code in DrcCode::ALL.into_iter().filter(|code| only.is_some_and(|only| !only.contains(code))) {
            drc.design.set_severity(code, Severity::Ignore);
        }
        let expr = drc.expr_board();
        let (mut checker, _) = DrcEngine::with_rules_text(&expr, rules.as_deref(), &rules_file);
        if only.is_some() {
            checker.skip_ignored_providers();
        }
        let exclusions = effective_exclusions(&expr);
        let mut violations = run_tests(&checker, &expr, &drc.state, options, progress);
        resolve_exclusions(&mut violations, &exclusions);
        let context = ReportContext::new(&expr, options.units, drc.state.board_uuid, BoardFile::new(&path).full_name(), DateTime::now().iso8601());
        use_run(&context, &checker, &violations, options.test_footprints)
    }
}

#[derive(Default)]
pub struct Narrowing {
    pub ignored: Vec<DrcCode>,
    pub tracks: Option<Arc<HashSet<Kiid>>>,
    pub nets: Option<Arc<HashSet<i32>>>,
    pub items: Option<Arc<HashSet<Kiid>>>,
    pub hidden_zones: Vec<bool>,
}

#[derive(Default)]
pub struct Examining {
    pub board_max_clearances: Option<MaxClearances>,
}

pub struct ScopedDrc {
    path: PathBuf,
    project: Option<ProjectFile>,
    settings: BoardSettings,
    drawing_sheet: DrawingSheet,
    rules: Option<String>,
    rules_file: String,
    run_caches: Arc<RunCaches>,
    board_uuid: Kiid,
}

impl DrcInput {
    pub fn rules_text(&self) -> Option<&str> {
        self.rules.as_deref()
    }

    pub fn scoped(self) -> (ScopedDrc, Board) {
        let DrcInput { path, mut board, project, rules, rules_file, netlist: _ } = self;
        let projecting = phase("scoped: project vars");
        text_vars::set_project(&mut board, &path);
        drop(projecting);
        let synchronizing = phase("scoped: synchronize properties");
        board.synchronize_properties();
        drop(synchronizing);
        let sheeting = phase("scoped: drawing sheet");
        let drawing_sheet = board_drawing_sheet(&path, &board, project.as_ref(), &mut Reporter::default());
        drop(sheeting);
        let _settings = phase("scoped: settings");
        let settings = BoardSettings::for_board(&path, &board, project.as_ref());
        (ScopedDrc { path, project, settings, drawing_sheet, rules, rules_file, run_caches: Arc::default(), board_uuid: Kiid::random() }, board)
    }
}

impl ScopedDrc {
    pub fn share_run_caches(&mut self, caches: Arc<RunCaches>) {
        self.run_caches = caches;
    }

    pub fn run_caches(&self) -> Arc<RunCaches> {
        self.run_caches.clone()
    }

    pub fn board_uuid(&self) -> Kiid {
        self.board_uuid
    }

    pub fn keep_board_uuid(&mut self, board_uuid: Kiid) {
        self.board_uuid = board_uuid;
    }

    pub fn rules_text(&self) -> Option<&str> {
        self.rules.as_deref()
    }

    pub fn component_class_conditions(&self) -> Vec<String> {
        ComponentClassSettings::load(self.project.as_ref()).custom_conditions()
    }

    pub fn same_source(&self, other: &ScopedDrc) -> bool {
        self.path == other.path && self.project == other.project && self.rules == other.rules && self.rules_file == other.rules_file
    }

    #[allow(clippy::too_many_arguments)]
    pub fn run<T>(&self, board: Board, whole: bool, ignored: &[DrcCode], carried: Option<ConnectivityData>, silk: Option<SilkCarry>, board_max_clearances: Option<MaxClearances>, narrow: impl FnOnce(&Board, &BoardDesignSettings) -> Narrowing, examine: impl FnOnce(&ExprBoard, &DrcEngine) -> Examining, use_run: impl FnOnce(&ReportContext, &DrcEngine, &[Violation]) -> T) -> (T, Board, ConnectivityData, Option<Arc<SilkHits>>) {
        let loading = phase("run: load and connectivity");
        let mut drc = DrcBoard::with_loaded_settings(&self.path, board, self.project.clone(), self.settings.clone(), !whole, carried);
        drop(loading);
        drc.state.drawing_sheet = Some(self.drawing_sheet.clone());
        drc.state.board_uuid = self.board_uuid;
        if whole {
            let _islands = phase("run: isolated islands");
            drc.find_isolated_islands();
        }
        let narrowing = {
            let _narrow = phase("run: narrow");
            narrow(&drc.board, &drc.design)
        };
        for &code in ignored.iter().chain(&narrowing.ignored) {
            drc.design.set_severity(code, Severity::Ignore);
        }
        let result = {
            let building = phase("run: expr board and rules");
            let mut expr = drc.expr_board();
            expr.hide_zones(narrowing.hidden_zones);
            let ruling = phase("run: rules");
            let (mut checker, _) = DrcEngine::with_rules_text(&expr, self.rules.as_deref(), &self.rules_file);
            drop(ruling);
            if let Some(tracks) = narrowing.tracks {
                checker.examine_only(tracks);
            }
            if let Some(nets) = narrowing.nets {
                checker.examine_only_nets(nets);
            }
            if let Some(items) = narrowing.items {
                checker.examine_items(items);
            }
            checker.report_every_error();
            checker.skip_ignored_providers();
            checker.share_run_caches(self.run_caches.clone());
            checker.keep_silk_hits(silk);
            let examining = examine(&expr, &checker);
            checker.use_board_max_clearances(board_max_clearances.or(examining.board_max_clearances));
            let exclusions = effective_exclusions(&expr);
            let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: true, test_footprints: false };
            drop(building);
            let mut violations = {
                let _tests = phase("run: tests");
                run_tests(&checker, &expr, &drc.state, options, None)
            };
            resolve_exclusions(&mut violations, &exclusions);
            let reporting = phase("run: report context");
            let context = ReportContext::new(&expr, options.units, drc.state.board_uuid, BoardFile::new(&self.path).full_name(), DateTime::now().iso8601());
            context.prime(&violations);
            drop(reporting);
            let _collecting = phase("run: collect");
            (use_run(&context, &checker, &violations), checker.take_silk_hits())
        };
        (result.0, drc.board, drc.connectivity, result.1)
    }
}

impl DrcInput {
    pub fn item_texts(self, units: EdaUnits, items: &[Kiid]) -> Vec<String> {
        let DrcInput { path, mut board, project, .. } = self;
        text_vars::set_project(&mut board, &path);
        board.synchronize_properties();
        let drc = DrcBoard::new(&path, board, project);
        let expr = drc.expr_board();
        let context = ReportContext::new(&expr, units, drc.state.board_uuid, String::new(), String::new());
        items.iter().map(|&uuid| context.item_text(uuid)).collect()
    }

    pub fn footprint_move_conflicts(mut self, moved: &[Kiid], offset: crate::geom::V2) -> Vec<Kiid> {
        for footprint in self.board.footprints.iter_mut().filter(|footprint| moved.contains(&footprint.uuid)) {
            super::pcb_item::move_footprint(footprint, offset);
        }
        let DrcInput { path, mut board, project, rules, rules_file, netlist: _ } = self;
        text_vars::set_project(&mut board, &path);
        board.synchronize_properties();
        let moving: Vec<usize> = board.footprints.iter().enumerate().filter(|(_, footprint)| moved.contains(&footprint.uuid)).map(|(index, _)| index).collect();
        let mut drc = DrcBoard::new(&path, board, project);
        drc.finish_connectivity();
        let expr = drc.expr_board();
        let (engine, _) = DrcEngine::with_rules_text(&expr, rules.as_deref(), &rules_file);
        interactive_courtyard_conflicts(&engine, &expr, &moving).into_iter().map(|item| item.uuid(expr.board)).collect()
    }

    pub fn matching_items(self, text: Option<&str>, index: usize, units: EdaUnits) -> Result<(String, Vec<(Kiid, String)>), CommandError> {
        let DrcInput { path, mut board, project, rules, rules_file, netlist: _ } = self;
        text_vars::set_project(&mut board, &path);
        board.synchronize_properties();
        let mut drc = DrcBoard::new(&path, board, project);
        drc.finish_connectivity();
        let expr = drc.expr_board();
        let (engine, error) = match text {
            Some(draft) => DrcEngine::with_unexpanded_rules_text(&expr, Some(draft), &rules_file),
            None => DrcEngine::with_rules_text(&expr, rules.as_deref(), &rules_file),
        };
        if let Some(error) = error {
            let reason = match error {
                RulesError::Parse(error) => error.to_string(),
                RulesError::Compile { rule, expression } => format!("rule '{rule}': cannot compile '{expression}'"),
            };
            return Err(CommandError::argument("text", reason));
        }
        expr.rebuild_from_to_cache();
        let rule = engine
            .rules
            .iter()
            .filter(|rule| !rule.is_implicit())
            .nth(index)
            .ok_or_else(|| CommandError::argument("index", format!("the rules have no rule {index}")))?;
        let items = get_items_matching_rule(&expr, rule)
            .into_iter()
            .map(|item| (item.uuid(expr.board), item_description(expr.board, item, units)))
            .collect();
        Ok((rule.name.clone(), items))
    }

    pub fn inspect<T>(self, units: EdaUnits, active: &str, use_inspector: impl FnOnce(&Inspector) -> T) -> T {
        let DrcInput { path, mut board, project, rules, rules_file, netlist: _ } = self;
        text_vars::set_project(&mut board, &path);
        board.synchronize_properties();
        let mut drc = DrcBoard::new(&path, board, project);
        drc.finish_connectivity();
        let expr = drc.expr_board();
        let (engine, error) = DrcEngine::with_rules_text(&expr, rules.as_deref(), &rules_file);
        let courtyard_error = expr.courtyards.iter().any(|courtyard| courtyard.is_malformed());
        let active = super::pcb_property::layer_by_name(expr.board, active).unwrap_or(F_CU);
        let inspector = Inspector { engine: &engine, board: &expr, units, active, compile_error: error.is_some(), courtyard_error, libraries: &drc.state.footprint_libraries };
        use_inspector(&inspector)
    }

    pub fn marker_report(self, markers: &DrcMarkers, units: EdaUnits, severities: i32, json: bool) -> String {
        let DrcInput { path, mut board, project, .. } = self;
        text_vars::set_project(&mut board, &path);
        board.synchronize_properties();
        let mut drc = DrcBoard::new(&path, board, project);
        drc.finish_connectivity();
        let expr = drc.expr_board();
        let context = ReportContext::new(&expr, units, drc.state.board_uuid, BoardFile::new(&path).full_name(), DateTime::now().iso8601());
        let violations = markers.violations();
        report_text(&context, &violations, severities, json)
    }

    pub fn report(self, options: RunOptions, severities: i32, json: bool, progress: Option<&ProgressReporter>) -> String {
        self.run(options, progress, |context, _, violations, _| report_text(context, violations, severities, json))
    }
}

fn report_text(context: &ReportContext, violations: &[Violation], severities: i32, json: bool) -> String {
    let providers = Providers::new(violations, context.board.design, severities);
    if json { context.json_report(violations, &providers, severities) } else { context.text_report(violations, &providers, severities) }
}

pub fn erc_report_file(loaded: &LoadedSchematic, severities: i32, units: Units, json: bool, show_all_errors: bool, progress: Option<&ProgressReporter>) -> Result<String, CommandError> {
    run_erc(loaded, progress, show_all_errors, |netlist, settings, markers| {
        if json {
            report::json_report(netlist, settings, markers, severities, units)
        } else {
            report::text_report(netlist, settings, markers, severities, units)
        }
    })
}

fn drc_options(args: &Args) -> RunOptions {
    let units = match args.text("units") {
        "mils" => EdaUnits::Mils,
        "in" => EdaUnits::Inch,
        _ => EdaUnits::Mm,
    };
    RunOptions { units, report_all_track_errors: args.bool("all_track_errors"), test_footprints: args.bool("parity") }
}

fn with_drc<T>(engine: &Engine, args: &Args, use_run: impl FnOnce(&ReportContext, &DrcEngine, &[Violation], bool) -> T) -> Result<T, CommandError> {
    Ok(DrcInput::new(engine)?.run(drc_options(args), None, use_run))
}

fn drc_markers(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let severities = severity_bits(args)?;
    with_drc(engine, args, |context, checker, violations, parity| {
        let lists = drc_lists(context, checker, violations, severities, parity);
        json!({
            "pages": [page_json(&lists.violations), page_json(&lists.unconnected), page_json(&lists.parity)],
            "errors": lists.errors,
            "errors_overflowed": lists.errors_overflowed,
            "warnings": lists.warnings,
            "warnings_overflowed": lists.warnings_overflowed,
            "exclusions": lists.exclusions,
            "ignored": ignored_json(&lists.ignored_title, &lists.ignored, DrcCode::settings_key),
        })
    })
}

fn drc_report(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let text = DrcInput::new(engine)?.report(drc_options(args), severity_bits(args)?, args.text("format") == "json", None);
    Ok(json!({ "format": args.text("format"), "text": text }))
}

fn top_names(engine: &Engine) -> Vec<String> {
    let design = engine.design();
    let schematic = design.schematic();
    let root = &schematic.screens[schematic.top_levels[0].screen].file;
    let sheets = engine
        .project
        .as_ref()
        .filter(|project| project.file.get("meta.version").is_some_and(Value::is_number))
        .and_then(|project| std::fs::read_to_string(&project.path).ok().map(|text| project_top_level_sheets(&text, &design.dir, &project.name)))
        .unwrap_or_default();
    let named = sheets.iter().find(|info| same_file(&design.dir.join(&info.file_name), root));
    if sheets.len() > 1 && named.is_some() {
        return sheets.iter().filter(|info| design.dir.join(&info.file_name).exists()).map(|info| info.name.clone()).collect();
    }
    vec![named.map(|info| info.name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| "Root".to_string())]
}

pub fn erc_input(engine: &Engine) -> Result<LoadedSchematic, CommandError> {
    let Some(schematic) = engine.design().schematic.clone() else {
        return Err(CommandError::Refused("the design has no schematic to check".to_string()));
    };
    let mut hierarchy: Vec<usize> = (0..schematic.hierarchy.len()).collect();
    hierarchy.sort_by(|&a, &b| compare_page_num(&schematic.hierarchy[a].page_number, &schematic.hierarchy[b].page_number));
    Ok(LoadedSchematic { top_names: top_names(engine), schematic, hierarchy, project: project_file(engine), project_dir: engine.design().dir.clone(), parsed_symbols: None })
}

pub fn run_erc<T>(
    loaded: &LoadedSchematic,
    progress: Option<&ProgressReporter>,
    show_all_errors: bool,
    use_run: impl FnOnce(&Netlist, &ErcSettings, &[Marker]) -> T,
) -> Result<T, CommandError> {
    with_loaded(loaded, |netlist| {
        let settings = ErcSettings::from_project(netlist.loaded.project.as_ref());
        let markers = erc::run_dialog(netlist, &settings, progress, show_all_errors);
        Ok(use_run(netlist, &settings, &markers))
    })
    .map_err(CommandError::Refused)
}

fn with_erc<T>(engine: &Engine, show_all_errors: bool, use_run: impl FnOnce(&Netlist, &ErcSettings, &[Marker]) -> T) -> Result<T, CommandError> {
    run_erc(&erc_input(engine)?, None, show_all_errors, use_run)
}

fn erc_units(args: &Args) -> Units {
    match args.text("units") {
        "mils" => Units::Mils,
        "in" => Units::Inch,
        _ => Units::Mm,
    }
}

fn erc_markers(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let severities = severity_bits(args)?;
    with_erc(engine, args.bool("show_all_errors"), |netlist, settings, markers| {
        let lists = erc_lists(netlist, settings, markers, severities, erc_units(args));
        json!({
            "pages": [page_json(&lists.violations)],
            "errors": lists.errors,
            "warnings": lists.warnings,
            "exclusions": lists.exclusions,
            "ignored": ignored_json(&lists.ignored_title, &lists.ignored, ErcCode::key),
        })
    })
}

fn erc_report(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let text = erc_report_file(&erc_input(engine)?, severity_bits(args)?, erc_units(args), args.text("format") == "json", args.bool("show_all_errors"), None)?;
    Ok(json!({ "format": args.text("format"), "text": text }))
}

fn drc_marker(args: &Args) -> Result<&str, CommandError> {
    let marker = args.text("marker");
    Violation::deserialize(marker).map(|_| marker).ok_or_else(|| CommandError::argument("marker", "not the key of a DRC marker".to_string()))
}

fn erc_marker(args: &Args) -> Result<&str, CommandError> {
    let marker = args.text("marker");
    let key = marker.split('|').next().unwrap_or_default();
    ErcCode::from_key(key).map(|_| marker).ok_or_else(|| CommandError::argument("marker", "not the key of an ERC marker".to_string()))
}

fn severity_arg(args: &Args) -> i32 {
    match args.text("severity") {
        "ignore" => RPT_SEVERITY_IGNORE,
        "warning" => RPT_SEVERITY_WARNING,
        _ => RPT_SEVERITY_ERROR,
    }
}

fn drc_exclude(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let marker = drc_marker(args)?;
    edit_checks(commit, |checks| {
        checks.drc_exclusions.insert(marker.to_string(), args.text("comment").to_string());
    })
}

fn drc_include(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let marker = drc_marker(args)?;
    edit_checks(commit, |checks| {
        checks.drc_exclusions.remove(marker);
    })
}

fn drc_set_severity(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let code = DrcCode::from_settings_key(args.text("code"))
        .filter(|code| DrcCode::WITH_SEVERITIES.contains(code))
        .ok_or_else(|| CommandError::argument("code", "not a design rules test with a severity".to_string()))?;
    let severity = match severity_arg(args) {
        RPT_SEVERITY_IGNORE => Severity::Ignore,
        RPT_SEVERITY_WARNING => Severity::Warning,
        _ => Severity::Error,
    };
    edit_checks(commit, |checks| {
        checks.drc_severities.insert(code, severity);
    })
}

fn erc_exclude(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let marker = erc_marker(args)?;
    edit_checks(commit, |checks| {
        checks.erc_exclusions.insert(marker.to_string(), args.text("comment").to_string());
    })
}

fn erc_include(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let marker = erc_marker(args)?;
    edit_checks(commit, |checks| {
        checks.erc_exclusions.remove(marker);
    })
}

fn erc_set_severity(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let code = ErcCode::from_key(args.text("code"))
        .filter(|code| ErcCode::WITH_SEVERITIES.contains(code))
        .ok_or_else(|| CommandError::argument("code", "not an electrical rules test with a severity".to_string()))?;
    edit_checks(commit, |checks| {
        checks.erc_severities.insert(code, severity_arg(args));
    })
}
