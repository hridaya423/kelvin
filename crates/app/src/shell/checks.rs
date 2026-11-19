use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use kelvin_engine::core::Engine;
use kelvin_engine::geom::V2;
use kelvin_engine::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_WARNING};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::drc::job::DrcBoard;
use kelvin_engine::pcb::text_vars;
use kelvin_engine::project::project_file::ProjectFile;
use kelvin_engine::pcb::drc::provider::RunOptions;
use kelvin_engine::pcb::drc::report::{Providers, ReportContext, SEVERITY_ERROR, SEVERITY_WARNING, effective_exclusions, resolve_exclusions};
use kelvin_engine::pcb::drc::run::run_tests;
use kelvin_engine::sch::eeschema_helpers::{LoadedSchematic, same_file};
use kelvin_engine::sch::erc::describe::Units;
use kelvin_engine::sch::erc::item::{ErcCode, Marker};
use kelvin_engine::sch::erc::settings::ErcSettings;
use kelvin_engine::sch::erc::{self, report};
use kelvin_engine::sch::hierarchy::{Schematic, compare_page_num};
use kelvin_engine::sch::netlist::{Netlist, with_loaded};
use kelvin_engine::sch::project_top_level_sheets;
use kelvin_render::sch::ScreenMarker;
use rune::{Color, Cursor, El, GrowthSpec, ScrollSpec, Waker, col, el, row, spacer, text};
use serde_json::Value;

use super::chrome::{face, glide, hovered, icon_button, surface};
use super::keymap::Action;
use super::model::{Place, Severity, Violation};
use super::{List, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

/// The violations of a check and the markers that an electrical rules check leaves on the screens.
pub type CheckRun = Receiver<Result<(Vec<Violation>, Vec<ScreenMarker>), String>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checker {
    Electrical,
    Design,
}

impl Checker {
    pub fn name(self) -> &'static str {
        match self {
            Checker::Electrical => "electrical rules check",
            Checker::Design => "design rules check",
        }
    }

    pub fn done(self) -> &'static str {
        match self {
            Checker::Electrical => "Electrical rules checked",
            Checker::Design => "Design rules checked",
        }
    }
}

const VISIBLE_ROWS: f32 = 12.0;
const MIN_ROWS: f32 = 5.0;

/// The names of the top-level sheets as `EESCHEMA_HELPERS::LoadSchematic` gives them: the project's list when the
/// schematic has several, else the project's entry for the root file, else `Root`.
fn top_names(engine: &Engine, schematic: &Schematic) -> Vec<String> {
    let dir = &engine.design().dir;
    let root = &schematic.screens[schematic.top_levels[0].screen].file;
    let sheets = engine
        .project
        .as_ref()
        .filter(|p| p.file.get("meta.version").is_some_and(Value::is_number))
        .and_then(|p| std::fs::read_to_string(&p.path).ok().map(|text| project_top_level_sheets(&text, dir, &p.name)))
        .unwrap_or_default();
    let named = sheets.iter().find(|info| same_file(&dir.join(&info.file_name), root));
    if sheets.len() > 1 && named.is_some() {
        return sheets.iter().filter(|info| dir.join(&info.file_name).exists()).map(|info| info.name.clone()).collect();
    }
    vec![named.map(|info| info.name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| "Root".to_owned())]
}

/// The open schematic as `LoadSchematic` leaves it for the ERC, with the hierarchy in page order.
pub fn erc_input(engine: &Engine) -> Option<LoadedSchematic> {
    let schematic = engine.design().schematic.clone()?;
    let top_names = top_names(engine, &schematic);
    let mut hierarchy: Vec<usize> = (0..schematic.hierarchy.len()).collect();
    hierarchy.sort_by(|&a, &b| compare_page_num(&schematic.hierarchy[a].page_number, &schematic.hierarchy[b].page_number));
    let project = engine.project.as_ref().map(|p| p.file.clone());
    Some(LoadedSchematic { schematic, top_names, hierarchy, project, project_dir: engine.design().dir.clone() })
}

/// Runs `check` on its own thread; `waker` wakes the window when the result is ready.
fn spawn(name: &str, waker: Option<Waker>, check: impl FnOnce() -> Result<(Vec<Violation>, Vec<ScreenMarker>), String> + Send + 'static) -> CheckRun {
    let (send, result) = channel();
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _ = send.send(check());
            if let Some(waker) = waker {
                waker();
            }
        })
        .expect("the check thread starts");
    result
}

pub fn spawn_erc(loaded: LoadedSchematic, waker: Option<Waker>) -> CheckRun {
    spawn("kelvin-erc", waker, move || run_erc(&loaded))
}

pub fn spawn_drc(path: PathBuf, board: Board, project: Option<ProjectFile>, waker: Option<Waker>) -> CheckRun {
    spawn("kelvin-drc", waker, move || Ok((run_drc(&path, board, project)?, Vec::new())))
}

/// One violation of a JSON report as `kicad-cli` writes it: its message and items.
fn row_of(index: usize, v: &Value, rule: String, place: Place, at: V2, sheets: Vec<String>) -> Violation {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let items: Vec<&Value> = v["items"].as_array().into_iter().flatten().collect();
    Violation {
        id: index as u32 + 1,
        severity: if v["severity"] == "error" { Severity::Error } else { Severity::Warning },
        rule,
        message: text(&v["description"]),
        items: items.iter().map(|item| text(&item["description"])).collect(),
        ids: items.iter().filter_map(|item| item["uuid"].as_str().and_then(Kiid::parse)).collect(),
        place,
        at,
        sheets,
    }
}

/// Where the canvas shows one ERC marker: the sheet that a travel shows, the sheets that draw the marker, and its
/// position.
struct MarkerPlace {
    travel: String,
    sheets: Vec<String>,
    at: V2,
}

/// The sheets of `marker` in page order: a screen's items show on each sheet of that screen, and
/// `SCH_MARKER::ViewGetLayers` hides a sheet-specific marker on the other sheets. A travel shows the sheet of the main
/// item when the marker shows there, else the first of them.
fn marker_place(netlist: &Netlist, marker: &Marker) -> MarkerPlace {
    let design = netlist.design;
    let path = |k: usize| design.sheets[k].path.as_string();
    let shows = |k: usize| marker.item.specific_sheet.map_or(design.sheets[k].screen == marker.screen, |specific| specific == k);
    let sheets: Vec<String> = netlist.loaded.hierarchy.iter().copied().filter(|&k| shows(k)).map(path).collect();
    let main = marker.item.main_sheet.filter(|&k| shows(k)).map(path);
    let travel = main.or_else(|| sheets.first().cloned()).unwrap_or_default();
    MarkerPlace { travel, sheets, at: marker.position }
}

/// `DIALOG_ERC` after a run: the errors and warnings in the order of the ERC report, each at its marker, and the
/// markers that the run left on the screens.
fn run_erc(loaded: &LoadedSchematic) -> Result<(Vec<Violation>, Vec<ScreenMarker>), String> {
    let severities = RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING;
    let (report, places, shown) = with_loaded(loaded, |netlist| {
        let settings = ErcSettings::from_project(netlist.loaded.project.as_ref());
        let markers = erc::run(netlist, &settings);
        let ordered = report::report_sheets(netlist, &settings, &markers, severities).into_iter().flat_map(|(_, ordered)| ordered);
        let places: Vec<MarkerPlace> = ordered.map(|m| marker_place(netlist, &markers[m])).collect();
        let shown = markers.iter().filter_map(|marker| ScreenMarker::new(marker, &settings)).collect();
        Ok((report::json_report(netlist, &settings, &markers, severities, Units::Mm), places, shown))
    })?;
    let report: Value = serde_json::from_str(&report).map_err(|error| error.to_string())?;
    let rows = report["sheets"].as_array().into_iter().flatten().flat_map(|sheet| sheet["violations"].as_array().into_iter().flatten());
    let mut violations = Vec::new();
    for (v, place) in rows.zip(places) {
        let key = v["type"].as_str().unwrap_or_default();
        let rule = ErcCode::from_key(key).map_or(key, |code| code.title()).to_owned();
        violations.push(row_of(violations.len(), v, rule, Place::Sheet(place.travel), place.at, place.sheets));
    }
    violations.sort_by_key(|v| v.severity != Severity::Error);
    Ok((violations, shown))
}

/// `DIALOG_DRC` after `DRC_TOOL::RunTests` on the board in memory with the project settings in memory, with the
/// options of `kicad-cli pcb drc`: the violations, which have markers, then the unconnected items, errors first.
fn run_drc(path: &Path, mut board: Board, project: Option<ProjectFile>) -> Result<Vec<Violation>, String> {
    text_vars::set_project(&mut board, path);
    let mut drc = DrcBoard::new(path, board, project);
    drc.rebuild_connectivity();
    let expr = drc.expr_board();
    let engine = drc.engine(&expr);
    let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: false, test_footprints: false };
    let mut found = run_tests(&engine, &expr, &drc.state, options);
    resolve_exclusions(&mut found, &effective_exclusions(&expr));
    let severities = SEVERITY_ERROR | SEVERITY_WARNING;
    let providers = Providers::new(&found, &drc.design, severities);
    let context = ReportContext::new(&expr, EdaUnits::Mm, Kiid::random(), path.to_string_lossy().into_owned(), String::new());
    let report: Value = serde_json::from_str(&context.json_report(&found, &providers, severities)).map_err(|error| error.to_string())?;
    let mut violations = Vec::new();
    for (section, list, marker) in [("violations", &providers.markers, true), ("unconnected_items", &providers.ratsnest, false)] {
        for (v, &i) in report[section].as_array().into_iter().flatten().zip(list) {
            violations.push(row_of(violations.len(), v, found[i].code.title().to_owned(), Place::Board { marker }, found[i].position, Vec::new()));
        }
    }
    violations.sort_by_key(|v| v.severity != Severity::Error);
    Ok(violations)
}

pub fn severity_mark(severity: Severity, c: &Colors) -> El {
    match severity {
        Severity::Error => el().size(8.0, 8.0).radius(4.0).fill(c.error),
        Severity::Warning => el().size(7.0, 7.0).radius(1.5).fill(c.warning).rotate(std::f32::consts::FRAC_PI_4),
    }
}

fn violation_row(s: &State, v: &Violation, c: &Colors) -> El {
    let id = v.id;
    let selected = s.ui.selected_violation == Some(id);
    row().h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if selected { c.accent_wash } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut State| s.travel_to_violation(id))
        .child(el().size(10.0, 10.0).center().child(severity_mark(v.severity, c)))
        .child(text(v.rule.clone()).font(ty::LABEL).color(c.ink).truncate().shrink())
        .child(spacer())
        .child(text(subject(s, v)).font(ty::LABEL).color(c.ink_muted).truncate().max_w(120.0))
}

/// The reference of the component that the first item belongs to, else the first item's description.
fn subject(s: &State, v: &Violation) -> String {
    let component = v.ids.first().and_then(|id| s.doc.components.iter().find(|c| c.symbols.iter().any(|r| r.id == *id)));
    component.map_or_else(|| v.items.first().cloned().unwrap_or_default(), |c| c.reference.clone())
}

fn detail(v: &Violation, c: &Colors) -> El {
    col().key("violation-detail")
        .mx(4.0)
        .mb(4.0)
        .padding(10.0)
        .gap(6.0)
        .radius(radius::ROW)
        .fill(c.well)
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .child(text(v.rule.clone()).font(ty::LABEL_STRONG).color(c.ink).wrap())
        .child(text(v.message.clone()).font(ty::LABEL).color(c.ink).wrap())
        .children(v.items.iter().map(|item| text(item.clone()).font(ty::LABEL).color(c.ink_muted).wrap()))
}

fn header(s: &State, c: &Colors) -> El {
    let (errors, warnings) = (s.doc.errors(), s.doc.warnings());
    let count = |n: usize, severity: Severity| row().gap(6.0).items_center().child(severity_mark(severity, c)).child(text(n.to_string()).font(ty::FIGURE).color(c.ink));
    let ran = s.checked.is_some();
    row().h(space::CONTROL)
        .pl(12.0)
        .pr(4.0)
        .gap(12.0)
        .items_center()
        .child(text("Checks").font(ty::LABEL_STRONG).color(c.ink))
        .children(ran.then(|| count(errors, Severity::Error)))
        .children(ran.then(|| count(warnings, Severity::Warning)))
        .child(spacer())
        .child(
            icon_button(c, "checks-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .help("Hide Checks")
                .help_keys(s.keymap.caps(Action::ToggleChecks))
                .on_press(|s: &mut State| s.run(Action::ToggleChecks)),
        )
}

fn note(title: &str, line: String, c: &Colors) -> El {
    col().px(12.0).pb(12.0).gap(4.0).child(text(title.to_owned()).font(ty::LABEL).color(c.ink)).child(text(line).font(ty::LABEL).color(c.ink_muted).wrap())
}

pub fn row_key(id: u32) -> String {
    format!("violation{id}")
}

/// The checks panel: the list scrolls, and shrinks to `MIN_ROWS` rows when the inspector above it is tall.
pub fn view(s: &State) -> El {
    let c = &s.theme.c;
    let hover = hovered(s, List::Checks);
    let selected = s.ui.selected_violation.and_then(|id| s.doc.violations.iter().find(|v| v.id == id));
    let body = if let Some((checker, _)) = &s.check {
        note("Checking", format!("The {} is running.", checker.name()), c)
    } else if s.checked.is_none() {
        let (erc, drc) = (&s.keymap.binding(Action::RunErc).name, &s.keymap.binding(Action::RunDrc).name);
        note("No checks have run", format!("Run \u{201c}{erc}\u{201d} or \u{201c}{drc}\u{201d} from the command palette."), c)
    } else if let (true, Some(checker)) = (s.doc.violations.is_empty(), s.checked) {
        note("No violations", format!("The {} found no errors or warnings.", checker.name()), c)
    } else {
        let count = s.doc.violations.len();
        let rows = col().key("violations").growth(GrowthSpec::default()).virtual_rows(
            count,
            space::ROW_H,
            |s: &State, i| row_key(s.doc.violations[i].id).into(),
            |s: &State, i| violation_row(s, &s.doc.violations[i], &s.theme.c),
        );
        let list = col().px(4.0).pb(4.0).child(glide(List::Checks, hover, space::ROW_H, count, [rows], c));
        let rows = |n: f32| space::ROW_H * n + 4.0;
        list.shrink().min_h(rows((count as f32).min(MIN_ROWS))).max_h(rows(VISIBLE_ROWS)).scroll(ScrollSpec { stick_bottom: false })
    };
    surface(c)
        .key("checks")
        .w(super::inspector::WIDTH)
        .shrink()
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "checks-face").shrink().child(header(s, c)).child(body))
        .children(selected.map(|v| detail(v, c)))
}
