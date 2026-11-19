use std::sync::mpsc::{Receiver, channel};

use kelvin_engine::core::Engine;
use kelvin_engine::geom::V2;
use kelvin_engine::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_WARNING};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::eeschema_helpers::{LoadedSchematic, same_file};
use kelvin_engine::sch::erc::describe::{IU_PER_MM, Units};
use kelvin_engine::sch::erc::item::ErcCode;
use kelvin_engine::sch::erc::settings::ErcSettings;
use kelvin_engine::sch::erc::{self, report};
use kelvin_engine::sch::hierarchy::{Schematic, compare_page_num};
use kelvin_engine::sch::netlist::with_loaded;
use kelvin_engine::sch::project_top_level_sheets;
use kelvin_render::sch::ScreenMarker;
use rune::{Color, Cursor, El, GrowthSpec, ScrollSpec, Waker, col, el, row, spacer, text};
use serde_json::Value;

use super::chrome::{face, glide, hovered, icon_button, surface};
use super::keymap::Action;
use super::model::{Severity, Violation};
use super::{List, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

pub type ErcRun = Receiver<Result<(Vec<Violation>, Vec<ScreenMarker>), String>>;

const VISIBLE_ROWS: f32 = 12.0;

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

/// Runs the electrical rules check on its own thread; `waker` wakes the window when the result is ready.
pub fn spawn_erc(loaded: LoadedSchematic, waker: Option<Waker>) -> ErcRun {
    let (send, result) = channel();
    std::thread::Builder::new()
        .name("kelvin-erc".into())
        .spawn(move || {
            let _ = send.send(run_erc(&loaded));
            if let Some(waker) = waker {
                waker();
            }
        })
        .expect("the check thread starts");
    result
}

/// `DIALOG_ERC` after a run: the errors and warnings in the order of the ERC report, and the markers that the run
/// left on the screens.
fn run_erc(loaded: &LoadedSchematic) -> Result<(Vec<Violation>, Vec<ScreenMarker>), String> {
    let (report, markers) = with_loaded(loaded, |netlist| {
        let settings = ErcSettings::from_project(netlist.loaded.project.as_ref());
        let markers = erc::run(netlist, &settings);
        let shown = markers.iter().filter_map(|marker| ScreenMarker::new(marker, &settings)).collect();
        Ok((report::json_report(netlist, &settings, &markers, RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING, Units::Mm), shown))
    })?;
    let report: Value = serde_json::from_str(&report).map_err(|error| error.to_string())?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let iu = |v: &Value| (v.as_f64().unwrap_or_default() * IU_PER_MM).round() as i32;
    let mut violations = Vec::new();
    for sheet in report["sheets"].as_array().into_iter().flatten() {
        for v in sheet["violations"].as_array().into_iter().flatten() {
            let items: Vec<&Value> = v["items"].as_array().into_iter().flatten().collect();
            violations.push(Violation {
                id: violations.len() as u32 + 1,
                severity: if v["severity"] == "error" { Severity::Error } else { Severity::Warning },
                rule: v["type"].as_str().and_then(ErcCode::from_key).map_or_else(|| text(&v["type"]), |code| code.title().to_owned()),
                message: text(&v["description"]),
                items: items.iter().map(|item| text(&item["description"])).collect(),
                ids: items.iter().filter_map(|item| item["uuid"].as_str().and_then(Kiid::parse)).collect(),
                sheet: text(&sheet["uuid_path"]),
                at: items.first().map_or(V2::ZERO, |item| V2::new(iu(&item["pos"]["x"]), iu(&item["pos"]["y"]))),
            });
        }
    }
    violations.sort_by_key(|v| v.severity != Severity::Error);
    Ok((violations, markers))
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
    let ran = s.checks_ran;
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

fn detail_height(s: &State) -> f32 {
    s.ui.selected_violation.and_then(|_| rune::memo::layout_size("violation-detail")).map_or(0.0, |[_, h]| h + 4.0)
}

/// The height the checks panel keeps when the inspector above it is tall: its height, but at most five rows and the detail.
pub fn floor(s: &State) -> f32 {
    let five_rows = space::CONTROL + 4.0 + space::ROW_H * 5.0 + detail_height(s);
    rune::memo::layout_size("checks").map_or(space::CONTROL, |[_, h]| h).min(five_rows)
}

pub fn view(s: &State, room: f32) -> El {
    let c = &s.theme.c;
    let hover = hovered(s, List::Checks);
    let run = s.keymap.binding(Action::RunErc).name.clone();
    let selected = s.ui.selected_violation.and_then(|id| s.doc.violations.iter().find(|v| v.id == id));
    let room = (room - space::CONTROL - 4.0 - detail_height(s)).min(space::ROW_H * VISIBLE_ROWS).max(space::ROW_H * 3.0);
    let body = if s.erc.is_some() {
        note("Checking", "The electrical rules check is running.".into(), c)
    } else if !s.checks_ran {
        note("No checks have run", format!("Run \u{201c}{run}\u{201d} from the command palette. The design rules check is not in this build yet."), c)
    } else if s.doc.violations.is_empty() {
        note("No violations", "The electrical rules check found no errors or warnings.".into(), c)
    } else {
        let count = s.doc.violations.len();
        let rows = col().key("violations").growth(GrowthSpec::default()).virtual_rows(
            count,
            space::ROW_H,
            |s: &State, i| row_key(s.doc.violations[i].id).into(),
            |s: &State, i| violation_row(s, &s.doc.violations[i], &s.theme.c),
        );
        let list = col().px(4.0).pb(4.0).child(glide(List::Checks, hover, space::ROW_H, count, [rows], c));
        list.max_h(room).scroll(ScrollSpec { stick_bottom: false })
    };
    surface(c)
        .key("checks")
        .w(super::inspector::WIDTH)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "checks-face").child(header(s, c)).child(body))
        .children(selected.map(|v| detail(v, c)))
}
