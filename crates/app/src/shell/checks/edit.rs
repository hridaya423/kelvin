// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_drc.cpp and eeschema/dialogs/dialog_erc.cpp for the checks panel:
// OnDRCItemRClick, OnERCItemRClick, OnIgnoredItemRClick (exclusions with comments, the severity of a test),
// OnDeleteOneClick, OnDeleteAllClick and OnSaveReport.

use std::path::{Path, PathBuf};

use kelvin_engine::core::Call;
use kelvin_engine::core::checks::{CheckSettings, DrcInput, erc_input, erc_report_file};
use kelvin_engine::jobs::{RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
use kelvin_engine::pcb::drc::provider::RunOptions;
use kelvin_engine::sch::erc::item::ErcCode;
use kelvin_engine::sch::erc::settings::ErcSettings;
use rune::{FileDialogOptions, PointerEvent, TextEdit, Tx};
use serde_json::json;

use super::super::keymap::Action;
use super::super::palette::menu::{Menu, Pick, Row};
use super::super::{State, View};
use crate::theme::space;
use super::Checker;

/// The exclusion comment that the panel edits in place of `WX_TEXT_ENTRY_DIALOG`.
pub struct CommentEdit {
    pub id: u32,
    pub edit: TextEdit,
    /// The marker is excluded already: the comment changes, and nothing else.
    pub excluded: bool,
}

pub const COMMENT_FIELD: &str = "checks-comment";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Ignore,
}

/// What a menu row of the panel does.
#[derive(Clone, Debug, PartialEq)]
pub enum CheckPick {
    Exclude(u32),
    Comment(u32),
    RemoveExclusion(u32),
    ExcludeRule(u32),
    RemoveRule(u32),
    Severity(String, Level),
    Setup(&'static str),
    Delete(u32),
    Inspect(u32),
    DeleteAll(bool),
    Save,
}

/// The facts of a marker that the menu names.
pub struct Subject {
    pub key: String,
    pub code: &'static str,
    pub title: &'static str,
    pub excluded: bool,
    pub comment: Option<String>,
    pub test_severity: i32,
    pub rule: Option<String>,
    pub changes_severity: bool,
    pub pin_to_pin: bool,
    pub off_grid: bool,
}

impl super::Checks {
    /// The marker with the id of the shown checker.
    pub fn subject(&self, id: u32) -> Option<Subject> {
        let index = id.checked_sub(1)? as usize;
        match self.shown {
            Checker::Electrical => {
                let m = self.erc.as_ref()?.markers.markers.get(index)?;
                let pin_to_pin = matches!(m.code, ErcCode::PinToPinWarning | ErcCode::PinToPinError);
                Some(Subject {
                    key: m.node.key.clone(),
                    code: m.code.key(),
                    title: m.code.title(),
                    excluded: m.node.is_excluded(),
                    comment: m.node.comment.clone(),
                    test_severity: m.node.code_severity(),
                    rule: None,
                    changes_severity: !pin_to_pin,
                    pin_to_pin,
                    off_grid: m.code == ErcCode::EndpointOffGrid,
                })
            }
            Checker::Design => {
                let m = self.drc.as_ref()?.markers.markers.get(index)?;
                Some(Subject {
                    key: m.node.key.clone(),
                    code: m.code.settings_key(),
                    title: m.code.title(),
                    excluded: m.node.is_excluded(),
                    comment: m.node.comment.clone(),
                    test_severity: m.node.code_severity(),
                    rule: m.rule.clone(),
                    changes_severity: true,
                    pin_to_pin: false,
                    off_grid: false,
                })
            }
        }
    }

    /// The ids of the markers of the shown checker that break the rule `rule`.
    fn rule_ids(&self, rule: &str) -> Vec<u32> {
        let named = |i: usize, name: Option<&String>| (name.is_some_and(|n| n == rule)).then_some(i as u32 + 1);
        match self.shown {
            Checker::Electrical => Vec::new(),
            Checker::Design => self.drc.iter().flat_map(|f| f.markers.markers.iter().enumerate()).filter_map(|(i, m)| named(i, m.rule.as_ref())).collect(),
        }
    }

    /// The test of a row of the ignored list.
    pub fn ignored_code(&self, index: usize) -> Option<&'static str> {
        match self.shown {
            Checker::Electrical => self.erc.as_ref()?.markers.ignored.get(index).map(|(code, _)| code.key()),
            Checker::Design => self.drc.as_ref()?.markers.ignored.get(index).map(|(code, _)| code.settings_key()),
        }
    }
}

fn item(label: impl Into<String>, pick: CheckPick) -> Row {
    Row::Item { label: label.into(), keys: Vec::new(), pick: Pick::Check(pick), disabled: None, checked: None }
}

fn level_rows(code: &str, current: Level) -> Vec<Row> {
    [("Error", Level::Error), ("Warning", Level::Warning), ("Ignore", Level::Ignore)]
        .into_iter()
        .map(|(label, level)| Row::Item {
            label: label.into(),
            keys: Vec::new(),
            pick: Pick::Check(CheckPick::Severity(code.to_owned(), level)),
            disabled: None,
            checked: Some(level == current),
        })
        .collect()
}

/// The panel row under a press, as its left, top, right and bottom in window points.
pub fn row_rect(at: PointerEvent) -> [f32; 4] {
    let left = at.window_x - at.x;
    let top = at.window_y - at.y;
    [left, top, left + super::super::inspector::WIDTH, top + space::ROW_H]
}

/// `OnDRCItemRClick` and `OnERCItemRClick`: the menu of a marker.
pub fn marker_menu(s: &mut State, id: u32, row: [f32; 4]) {
    let Some(subject) = s.checks.subject(id) else { return };
    s.ui.selected_violation = Some(id);
    let mut rows = Vec::new();
    if subject.excluded {
        rows.push(item("Remove exclusion for this violation", CheckPick::RemoveExclusion(id)));
        rows.push(item("Edit exclusion comment", CheckPick::Comment(id)));
        if let Some(rule) = &subject.rule {
            rows.push(item(format!("Remove every exclusion of \u{2018}{rule}\u{2019}"), CheckPick::RemoveRule(id)));
        }
    } else {
        rows.push(item("Exclude this violation", CheckPick::Exclude(id)));
        rows.push(item("Exclude with comment", CheckPick::Comment(id)));
        if let Some(rule) = &subject.rule {
            rows.push(item(format!("Exclude every \u{2018}{rule}\u{2019} violation"), CheckPick::ExcludeRule(id)));
        }
    }
    rows.push(Row::Separator);
    if let Some(kind) = (s.checks.shown == Checker::Design).then(|| super::inspect::kind_of(subject.code)).flatten() {
        rows.push(item(kind, CheckPick::Inspect(id)));
        rows.push(Row::Separator);
    }
    let title = subject.title;
    if subject.changes_severity {
        let (level, to) = if subject.test_severity == RPT_SEVERITY_WARNING { (Level::Error, "an error") } else { (Level::Warning, "a warning") };
        rows.push(item(format!("Make \u{2018}{title}\u{2019} {to}"), CheckPick::Severity(subject.code.into(), level)));
    }
    rows.push(item(format!("Ignore \u{2018}{title}\u{2019}"), CheckPick::Severity(subject.code.into(), Level::Ignore)));
    rows.push(Row::Separator);
    if subject.pin_to_pin {
        rows.push(item("Edit pin-to-pin conflict map", CheckPick::Setup("Pin Conflicts Map")));
    } else {
        rows.push(item("Edit violation severities", CheckPick::Setup("Violation Severity")));
    }
    if subject.off_grid {
        rows.push(item("Edit connection grid spacing", CheckPick::Setup("Formatting")));
    }
    rows.push(Row::Separator);
    rows.push(item("Delete marker", CheckPick::Delete(id)));
    s.palette.menu = Some(Menu { at: [row[0], row[3]], rows, open: None, clear: Some(row) });
}

/// `OnIgnoredItemRClick`: the severity of an ignored test.
pub fn ignored_menu(s: &mut State, index: usize, at: [f32; 2]) {
    let Some(code) = s.checks.ignored_code(index) else { return };
    s.palette.menu = Some(Menu { at, rows: level_rows(code, Level::Ignore), open: None, clear: None });
}

/// A press that has no `Tx` in its handler; the comment field then takes no focus.
pub fn pick_now(s: &mut State, choice: CheckPick) {
    match choice {
        CheckPick::Comment(id) => open_comment(s, id),
        other => run_pick(s, &other),
    }
}

pub fn pick(s: &mut State, choice: &CheckPick, tx: &mut Tx) {
    if let CheckPick::Comment(id) = choice {
        open_comment(s, *id);
        tx.focus_when_shown(COMMENT_FIELD, false);
    } else {
        run_pick(s, choice);
    }
}

fn run_pick(s: &mut State, choice: &CheckPick) {
    match choice {
        CheckPick::Exclude(id) => exclude(s, *id, ""),
        CheckPick::Comment(_) => {}
        CheckPick::RemoveExclusion(id) => include(s, *id),
        CheckPick::ExcludeRule(id) => each_of_rule(s, *id, true),
        CheckPick::RemoveRule(id) => each_of_rule(s, *id, false),
        CheckPick::Severity(code, level) => set_severity(s, code, *level),
        CheckPick::Setup(page) => open_setup(s, page),
        CheckPick::Delete(id) => delete_marker(s, *id),
        CheckPick::Inspect(id) => s.inspect_violation(*id),
        CheckPick::DeleteAll(with_exclusions) => delete_all(s, *with_exclusions),
        CheckPick::Save => s.checks.save_asked = true,
    }
}

fn command(checker: Checker, name: &str) -> String {
    format!("{}.{name}", if checker == Checker::Design { "drc" } else { "erc" })
}

/// Runs the calls as one undoable step and shows the result.
fn apply(s: &mut State, calls: Vec<Call>) {
    let Some(engine) = s.engine.as_mut() else { return };
    if let Err(error) = engine.apply_batch(&calls) {
        s.toast("Not done", error.error.to_string(), false);
    }
    s.refresh(false);
}

fn exclude_call(checker: Checker, key: &str, comment: &str) -> Call {
    Call { command: command(checker, "exclude"), args: json!({ "marker": key, "comment": comment }) }
}

fn include_call(checker: Checker, key: &str) -> Call {
    Call { command: command(checker, "include"), args: json!({ "marker": key }) }
}

/// `ID_ADD_EXCLUSION` and `ID_ADD_EXCLUSION_WITH_COMMENT`, and the change of a comment.
pub fn exclude(s: &mut State, id: u32, comment: &str) {
    let Some(subject) = s.checks.subject(id) else { return };
    apply(s, vec![exclude_call(s.checks.shown, &subject.key, comment)]);
}

/// `ID_REMOVE_EXCLUSION`.
fn include(s: &mut State, id: u32) {
    let Some(subject) = s.checks.subject(id) else { return };
    apply(s, vec![include_call(s.checks.shown, &subject.key)]);
}

/// `ID_ADD_EXCLUSION_ALL` and `ID_REMOVE_EXCLUSION_ALL`: one undo step for the rule's markers. As KiCad does, the
/// exclusions made for the rule have no comment.
fn each_of_rule(s: &mut State, id: u32, exclude: bool) {
    let Some(rule) = s.checks.subject(id).and_then(|subject| subject.rule) else { return };
    let checker = s.checks.shown;
    let calls = s
        .checks
        .rule_ids(&rule)
        .into_iter()
        .filter_map(|id| s.checks.subject(id))
        .filter(|subject| subject.excluded != exclude)
        .map(|subject| if exclude { exclude_call(checker, &subject.key, "") } else { include_call(checker, &subject.key) })
        .collect::<Vec<_>>();
    if !calls.is_empty() {
        apply(s, calls);
    }
}

/// `ID_EDIT_EXCLUSION_COMMENT` and `ID_ADD_EXCLUSION_WITH_COMMENT`: the comment field opens in the detail of the
/// marker.
fn open_comment(s: &mut State, id: u32) {
    let Some(subject) = s.checks.subject(id) else { return };
    s.ui.selected_violation = Some(id);
    s.checks.comment = Some(CommentEdit { id, edit: TextEdit::new(subject.comment.unwrap_or_default()), excluded: subject.excluded });
}

pub fn commit_comment(s: &mut State) {
    let Some(comment) = s.checks.comment.take() else { return };
    exclude(s, comment.id, &comment.edit.text);
}

/// `ID_SET_SEVERITY_TO_ERROR`, `_WARNING` and `_IGNORE`, and the menu of an ignored test.
fn set_severity(s: &mut State, code: &str, level: Level) {
    let checker = s.checks.shown;
    let name = match level {
        Level::Error => "error",
        Level::Warning => "warning",
        Level::Ignore => "ignore",
    };
    let call = Call { command: command(checker, "set_severity"), args: json!({ "code": code, "severity": name }) };
    let ignored_before = s.checks.ignored().len();
    apply(s, vec![call]);
    if level != Level::Ignore && ignored_before > s.checks.ignored().len() {
        s.toast(format!("{} runs again to list it", checker.short()), "Violations of this test show after the next run.", false);
    }
}

/// `ID_EDIT_SEVERITIES`, `ID_EDIT_PIN_CONFLICT_MAP` and `ID_EDIT_CONNECTION_GRID`: the setup page.
fn open_setup(s: &mut State, page: &str) {
    let action = if s.checks.shown == Checker::Design { Action::BoardSetup } else { Action::SchematicSetup };
    if action == Action::SchematicSetup {
        s.set_view(View::Schematic);
    }
    s.run(action);
    if let Some(dialog) = s.setup.as_mut() {
        dialog.current = dialog.page_index(page);
    }
}

fn delete_marker(s: &mut State, id: u32) {
    let index = id as usize - 1;
    match s.checks.shown {
        Checker::Electrical => {
            if let Some(raw) = s.checks.erc.as_ref().and_then(|f| f.markers.markers.get(index)).map(|m| m.raw) {
                s.checks.forget_drawn(&[raw]);
            }
            if let Some(f) = s.checks.erc.as_mut() {
                f.markers.delete(index);
            }
        }
        Checker::Design => {
            if let Some(f) = s.checks.drc.as_mut() {
                f.markers.delete(index);
            }
        }
    }
    s.ui.selected_violation = None;
    s.checks.comment = None;
    s.show_markers();
}

fn delete_all(s: &mut State, with_exclusions: bool) {
    match s.checks.shown {
        Checker::Electrical => {
            let raws: Vec<usize> = s.checks.erc.iter().flat_map(|f| &f.markers.markers).filter(|m| with_exclusions || !m.node.is_excluded()).map(|m| m.raw).collect();
            s.checks.forget_drawn(&raws);
            if let Some(f) = s.checks.erc.as_mut() {
                f.markers.delete_all(with_exclusions);
            }
        }
        Checker::Design => {
            if let Some(f) = s.checks.drc.as_mut() {
                f.markers.delete_all(with_exclusions);
            }
        }
    }
    s.ui.selected_violation = None;
    s.checks.comment = None;
    s.show_markers();
}

impl State {
    /// The lists, the board markers and the sheet markers after a change of the markers.
    pub(in crate::shell) fn show_markers(&mut self) {
        self.sync_checks();
        self.mark_board();
        if let Some(sheets) = self.sheets.as_mut() {
            sheets.markers = self.checks.erc_screen();
        }
        self.rebuild_sheet();
    }

    /// The exclusions and severities of the project file, in the lists of the last runs: they change by a command
    /// of the panel, by the setup dialogs, and by undo.
    pub(in crate::shell) fn sync_check_settings(&mut self) {
        if self.checks.drc.is_none() && self.checks.erc.is_none() {
            return;
        }
        let Some(file) = self.engine.as_ref().and_then(|engine| engine.project.as_ref()).map(|project| &project.file) else { return };
        let drc = CheckSettings::load(file);
        let erc = ErcSettings::from_project(Some(file));
        let mut changed = false;
        if let Some(f) = self.checks.drc.as_mut() {
            changed |= f.markers.apply_settings(&drc.drc_exclusions, &drc.drc_severities);
        }
        changed |= self.checks.apply_erc(&erc);
        if changed {
            if self.checks.comment.as_ref().is_some_and(|c| self.checks.subject(c.id).is_none()) {
                self.checks.comment = None;
            }
            self.show_markers();
        }
    }

    /// `OnSaveReport`: the file dialog, then the report of the shown checker in the format of the file's extension.
    pub(in crate::shell) fn ask_report(&mut self, tx: &mut Tx) {
        if !std::mem::take(&mut self.checks.save_asked) || self.checks.running.is_some() {
            return;
        }
        let checker = self.checks.shown;
        let board = self.engine.as_ref().and_then(|e| e.design().board.as_ref().map(|(path, _)| path.clone()));
        let sheet = self.engine.as_ref().and_then(|e| e.design().schematic.as_ref().map(|_| e.design().dir.clone()));
        let directory = self.engine.as_ref().and_then(|e| e.project.as_ref()).and_then(|p| p.path.parent().map(Path::to_path_buf)).or_else(|| board.as_deref().and_then(Path::parent).map(Path::to_path_buf)).or(sheet);
        let name = if checker == Checker::Design { "DRC.rpt" } else { "ERC.rpt" };
        let options = FileDialogOptions { title: "Save Report File".into(), directory, file_name: Some(name.into()), ..Default::default() }
            .filter("Report files", &["rpt"])
            .filter("JSON files", &["json"]);
        tx.save_file(options, move |s: &mut State, result, _| {
            if let Ok(Some(path)) = result {
                s.save_report(checker, path);
            }
        });
    }

    pub(super) fn save_report(&mut self, checker: Checker, path: PathBuf) {
        let path = if path.extension().is_none() { path.with_extension("rpt") } else { path };
        let json = path.extension().is_some_and(|ext| ext == "json");
        let severities = self.checks.severities();
        let units = self.report_units();
        let outcome: Result<String, String> = match (checker, self.engine.as_ref()) {
            (_, None) => Err("No project is open.".into()),
            (Checker::Design, Some(engine)) => DrcInput::new(engine).map_err(|e| e.to_string()).map(|input| {
                let options = RunOptions { units: units.0, report_all_track_errors: self.checks.report_all_track_errors, test_footprints: self.checks.test_footprints };
                input.report(options, severities, json, None)
            }),
            (Checker::Electrical, Some(engine)) => erc_input(engine).and_then(|loaded| erc_report_file(&loaded, severities, units.1, json, None)).map_err(|e| e.to_string()),
        };
        match outcome.and_then(|text| std::fs::write(&path, text).map_err(|e| format!("Cannot write {}: {e}", path.display()))) {
            Ok(()) => self.toast("Report saved", path.display().to_string(), false),
            Err(message) => self.toast("Report not saved", message, false),
        }
    }
}

impl super::Checks {
    /// The `SCH_MARKER`s of the last ERC run that the sheets draw: a listed marker takes the colour of its severity.
    pub fn erc_screen(&self) -> Vec<kelvin_render::sch::ScreenMarker> {
        use kelvin_engine::settings::layer_ids::{LAYER_ERC_ERR, LAYER_ERC_EXCLUSION, LAYER_ERC_WARN};
        let layer = |severity: i32| match severity {
            RPT_SEVERITY_EXCLUSION => LAYER_ERC_EXCLUSION,
            RPT_SEVERITY_WARNING => LAYER_ERC_WARN,
            _ => LAYER_ERC_ERR,
        };
        let listed: std::collections::HashMap<usize, i32> = self.erc.iter().flat_map(|f| &f.markers.markers).map(|m| (m.raw, layer(m.node.severity))).collect();
        self.erc_drawn
            .iter()
            .enumerate()
            .filter_map(|(raw, marker)| {
                let mut marker = marker.clone()?;
                if let Some(&layer) = listed.get(&raw) {
                    marker.marker.layer = layer;
                }
                Some(marker)
            })
            .collect()
    }

    pub(super) fn forget_drawn(&mut self, raws: &[usize]) {
        for &raw in raws {
            if let Some(marker) = self.erc_drawn.get_mut(raw) {
                *marker = None;
            }
        }
    }

    /// `apply_settings` of the ERC lists; a marker that leaves them leaves the sheets.
    fn apply_erc(&mut self, settings: &ErcSettings) -> bool {
        let Some(finished) = self.erc.as_mut() else { return false };
        let before: Vec<usize> = finished.markers.markers.iter().map(|m| m.raw).collect();
        let changed = finished.markers.apply_settings(settings);
        let after: Vec<usize> = finished.markers.markers.iter().map(|m| m.raw).collect();
        let gone: Vec<usize> = before.into_iter().filter(|raw| !after.contains(raw)).collect();
        self.forget_drawn(&gone);
        changed
    }
}

/// The text field of the detail: its value, with the check that an exclusion needs none.
pub fn comment_of(s: &State, id: u32) -> Option<&CommentEdit> {
    s.checks.comment.as_ref().filter(|c| c.id == id)
}
