// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_drc.cpp and eeschema/dialogs/dialog_erc.cpp for the checks panel:
// OnDRCItemRClick, OnERCItemRClick, OnIgnoredItemRClick (exclusions with comments, the severity of a test),
// OnDeleteOneClick, OnDeleteAllClick and OnSaveReport.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{TryRecvError, channel};

use kelvin_engine::core::Call;
use kelvin_engine::core::checks::{CheckSettings, DrcInput, erc_input, erc_report_file};
use kelvin_engine::jobs::{RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
use kelvin_engine::pcb::drc::marker_list::DrcMarkers;
use kelvin_engine::sch::erc::item::ErcCode;
use kelvin_engine::sch::erc::settings::ErcSettings;
use rune::{FileDialogOptions, PointerEvent, TextEdit, Tx};
use serde_json::json;

use super::super::keymap::Action;
use super::super::palette::menu::{Menu, Pick, Row};
use super::super::{SHEET, State, View};
use crate::theme::space;
use super::Checker;
use super::run::PROGRESS_REPAINT;

pub struct CommentEdit {
    pub id: u32,
    pub edit: TextEdit,
    pub excluded: bool,
}

pub const COMMENT_FIELD: &str = "checks-comment";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Ignore,
}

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
    ExcludeMany(Vec<u32>),
    IncludeMany(Vec<u32>),
}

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

    fn rule_ids(&self, rule: &str) -> Vec<u32> {
        let named = |i: usize, name: Option<&String>| (name.is_some_and(|n| n == rule)).then_some(i as u32 + 1);
        match self.shown {
            Checker::Electrical => Vec::new(),
            Checker::Design => self.drc.iter().flat_map(|f| f.markers.markers.iter().enumerate()).filter_map(|(i, m)| named(i, m.rule.as_ref())).collect(),
        }
    }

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

pub fn row_rect(at: PointerEvent) -> [f32; 4] {
    let left = at.window_x - at.x;
    let top = at.window_y - at.y;
    [left, top, left + super::super::inspector::WIDTH, top + space::ROW_H]
}

pub fn marker_menu(s: &mut State, id: u32, row: [f32; 4]) {
    let Some(subject) = s.checks.subject(id) else { return };
    s.ui.selected_violation = Some(id);
    let mut rows = Vec::new();
    let picked = if s.checks.picked.contains(&id) { s.checks.picked.clone() } else { Vec::new() };
    if picked.len() > 1 {
        let (excluded, open): (Vec<u32>, Vec<u32>) = picked.iter().partition(|id| s.checks.subject(**id).is_some_and(|subject| subject.excluded));
        if !open.is_empty() {
            rows.push(item(format!("Exclude {} violations", open.len()), CheckPick::ExcludeMany(open)));
        }
        if !excluded.is_empty() {
            rows.push(item(format!("Remove {} exclusions", excluded.len()), CheckPick::IncludeMany(excluded)));
        }
        rows.push(Row::Separator);
    }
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
    if let Some(kind) = super::inspect::kind_of(s.checks.shown, subject.code) {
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
    s.palette.menu = Some(Menu { at: [row[0], row[3]], rows, open: None, open_sub: None, clear: Some(row), anchor: None });
}

pub fn ignored_menu(s: &mut State, index: usize, at: [f32; 2]) {
    let Some(code) = s.checks.ignored_code(index) else { return };
    s.palette.menu = Some(Menu { at, rows: level_rows(code, Level::Ignore), open: None, open_sub: None, clear: None, anchor: None });
}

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
        CheckPick::ExcludeMany(ids) => each_of(s, ids, true),
        CheckPick::IncludeMany(ids) => each_of(s, ids, false),
    }
}

fn command(checker: Checker, name: &str) -> String {
    format!("{}.{name}", if checker == Checker::Design { "drc" } else { "erc" })
}

fn apply(s: &mut State, calls: Vec<Call>) {
    let Some(engine) = s.engine.as_mut() else { return };
    if let Err(error) = engine.apply_batch(&calls) {
        let words = s.command_error_words(&error.command, &error.error);
        s.toast("Not done", words, false);
    }
    s.refresh(crate::shell::BoardChange::None);
}

fn exclude_call(checker: Checker, key: &str, comment: &str) -> Call {
    Call { command: command(checker, "exclude"), args: json!({ "marker": key, "comment": comment }) }
}

fn include_call(checker: Checker, key: &str) -> Call {
    Call { command: command(checker, "include"), args: json!({ "marker": key }) }
}

pub fn exclude(s: &mut State, id: u32, comment: &str) {
    let Some(subject) = s.checks.subject(id) else { return };
    apply(s, vec![exclude_call(s.checks.shown, &subject.key, comment)]);
}

fn checker_of_view(s: &State) -> Checker {
    if s.ui.view == View::Board { Checker::Design } else { Checker::Electrical }
}

pub fn can_exclude_selected(s: &State) -> bool {
    s.checks.shown == checker_of_view(s) && s.ui.selected_violation.and_then(|id| s.checks.subject(id)).is_some_and(|subject| !subject.excluded)
}

pub fn exclude_selected(s: &mut State) {
    if !can_exclude_selected(s) {
        return;
    }
    if let Some(id) = s.ui.selected_violation {
        exclude(s, id, "");
    }
}

fn include(s: &mut State, id: u32) {
    let Some(subject) = s.checks.subject(id) else { return };
    apply(s, vec![include_call(s.checks.shown, &subject.key)]);
}

fn each_of_rule(s: &mut State, id: u32, exclude: bool) {
    let Some(rule) = s.checks.subject(id).and_then(|subject| subject.rule) else { return };
    let ids = s.checks.rule_ids(&rule);
    each_of(s, &ids, exclude);
}

fn each_of(s: &mut State, ids: &[u32], exclude: bool) {
    let checker = s.checks.shown;
    let calls = ids
        .iter()
        .filter_map(|id| s.checks.subject(*id))
        .filter(|subject| subject.excluded != exclude)
        .map(|subject| if exclude { exclude_call(checker, &subject.key, "") } else { include_call(checker, &subject.key) })
        .collect::<Vec<_>>();
    if !calls.is_empty() {
        apply(s, calls);
    }
}

fn open_comment(s: &mut State, id: u32) {
    let Some(subject) = s.checks.subject(id) else { return };
    s.ui.selected_violation = Some(id);
    s.checks.comment = Some(CommentEdit { id, edit: TextEdit::new(subject.comment.unwrap_or_default()), excluded: subject.excluded });
}

pub fn commit_comment(s: &mut State) {
    let Some(comment) = s.checks.comment.take() else { return };
    exclude(s, comment.id, &comment.edit.text);
}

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
    pub(in crate::shell) fn delete_board_markers(&mut self) {
        if let Some(found) = self.checks.drc.as_mut() {
            found.markers.delete_all(true);
        }
        self.ui.selected_violation = None;
        self.checks.comment = None;
        self.show_markers();
    }

    pub(in crate::shell) fn show_markers(&mut self) {
        self.sync_checks();
        self.mark_board();
        let mut sheet_changed = false;
        if let Some(sheets) = self.sheets.as_mut() {
            let markers = self.checks.erc_screen();
            sheet_changed = sheets.markers != markers;
            sheets.markers = markers;
        }
        let preview_on_the_sheet = self.sheets.as_ref().is_some_and(|sheets| self.tools.active.is_some() || !sheets.owns(&self.canvases[SHEET].scene));
        if sheet_changed || preview_on_the_sheet {
            self.rebuild_sheet();
        } else {
            self.emphasize();
        }
    }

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
        let show_all_errors = self.ui.eeschema.erc_show_all_errors;
        let Some(engine) = self.engine.as_ref() else {
            self.toast("Report not saved", "No project is open.", false);
            return;
        };
        let text: Result<ReportText, String> = match checker {
            Checker::Design => DrcInput::new(engine).map_err(|e| e.to_string()).map(|input| {
                let markers = self.checks.drc.as_ref().map_or_else(DrcMarkers::empty, |finished| finished.markers.clone());
                Box::new(move || Ok(input.marker_report(&markers, units.0, severities, json))) as ReportText
            }),
            Checker::Electrical => erc_input(engine).map_err(|e| e.to_string()).map(|loaded| {
                Box::new(move || erc_report_file(&loaded, severities, units.1, json, show_all_errors, None).map_err(|e| e.to_string())) as ReportText
            }),
        };
        match text {
            Ok(text) => self.write_report(path, text),
            Err(message) => self.toast("Report not saved", message, false),
        }
    }

    fn write_report(&mut self, path: PathBuf, text: ReportText) {
        let (send, saved) = channel();
        let waker = self.waker.clone();
        std::thread::Builder::new()
            .name("kelvin-report".into())
            .spawn(move || {
                let written = text().and_then(|text| kelvin_engine::richio::write_text(&path, text.as_bytes()).map_err(|e| format!("Cannot write {}: {e}", path.display())));
                let _ = send.send(written.map(|()| path));
                if let Some(waker) = waker {
                    waker();
                }
            })
            .expect("the report thread starts");
        self.checks.saving.push(saved);
    }

    pub(super) fn take_saved_reports(&mut self, tx: &mut Tx) {
        while let Some(saved) = self.checks.saving.first() {
            let received = if rune::is_headless() { saved.recv().map_err(|_| TryRecvError::Disconnected) } else { saved.try_recv() };
            if received == Err(TryRecvError::Empty) {
                tx.wake_after(PROGRESS_REPAINT);
                return;
            }
            self.checks.saving.remove(0);
            self.report_saved(received.unwrap_or_else(|_| Err("The report was not written.".into())));
        }
    }

    pub(super) fn wait_for_saved_reports(&mut self) {
        for saved in std::mem::take(&mut self.checks.saving) {
            self.report_saved(saved.recv().unwrap_or_else(|_| Err("The report was not written.".into())));
        }
    }

    fn report_saved(&mut self, saved: SavedReport) {
        match saved {
            Ok(path) => self.toast("Report saved", path.display().to_string(), false),
            Err(message) => self.toast("Report not saved", message, false),
        }
    }
}

type ReportText = Box<dyn FnOnce() -> Result<String, String> + Send>;

pub(super) type SavedReport = Result<PathBuf, String>;

impl super::Checks {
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

pub fn comment_of(s: &State, id: u32) -> Option<&CommentEdit> {
    s.checks.comment.as_ref().filter(|c| c.id == id)
}

pub fn press_row(s: &mut State, id: u32, toggle: bool, range: bool) {
    let anchor = s.ui.selected_violation.filter(|_| range);
    if !toggle && !range {
        s.checks.picked.clear();
        s.click_violation(id);
        return;
    }
    if s.checks.picked.is_empty() {
        s.checks.picked.extend(s.ui.selected_violation);
    }
    let markers: Vec<u32> = s.checks.rows.iter().filter_map(|row| if let super::Row::Marker(id) = row { Some(*id) } else { None }).collect();
    let at = |id: u32| markers.iter().position(|m| *m == id);
    match anchor.and_then(at).zip(at(id)) {
        Some((a, b)) => s.checks.picked = markers[a.min(b)..=a.max(b)].to_vec(),
        None if s.checks.picked.contains(&id) => s.checks.picked.retain(|m| *m != id),
        None => s.checks.picked.push(id),
    }
    if !range {
        s.ui.selected_violation = Some(id);
    }
}

pub fn pick_group(s: &mut State, first: u32, count: u32) {
    let markers = s.checks.rows.iter().filter_map(|row| if let super::Row::Marker(id) = row { Some(*id) } else { None });
    s.checks.picked = markers.skip_while(|id| *id != first).take(count as usize).collect();
    s.ui.selected_violation = Some(first);
}
