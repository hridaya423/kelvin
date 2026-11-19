// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_drc.cpp and eeschema/dialogs/dialog_erc.cpp for the checks panel:
// a run with its progress and cancel (OnRunDRCClick, OnRunERCClick, OnCancelClick), the severity filter
// (OnSeverity, getSeverities), the selection of a marker (OnDRCItemSelected, OnERCItemSelected) and
// RC_TREE_MODEL::PrevMarker and NextMarker of common/rc_item.cpp.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use kelvin_engine::core::Call;
use kelvin_engine::core::checks::{DrcInput, erc_input, run_erc};
use kelvin_engine::geom::V2;
use kelvin_engine::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::pcb::drc::marker_list::{DrcMarkers, DrcPage};
use kelvin_engine::pcb::drc::provider::RunOptions;
use kelvin_engine::pcb::drc::run::phase_count;
use kelvin_engine::progress_reporter::ProgressReporter;
use kelvin_engine::rc_tree::{MarkerNode, TREE_LIMIT, next_marker, prev_marker};
use kelvin_engine::sch::erc::describe::Units as ErcUnits;
use kelvin_engine::sch::erc::marker_list::ErcMarkers;
use kelvin_render::sch::ScreenMarker;
use rune::{Tx, Waker};
use serde_json::json;

use super::super::model::{Place, Severity, Units, Violation};
use super::super::{BOARD, MARKER_REACH_NM, SCH_IU_NM, State, View};
use super::edit::CommentEdit;
use super::row_key;

/// A headless run shows a check in progress until this long after its start, then waits for it, so that snapshots
/// are reproducible.
const HEADLESS_WAIT: f64 = 0.25;
/// `DIALOG_DRC::updateUI` repaints at about 10 Hz.
const PROGRESS_REPAINT: Duration = Duration::from_millis(100);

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

    pub fn short(self) -> &'static str {
        match self {
            Checker::Electrical => "ERC",
            Checker::Design => "DRC",
        }
    }

    fn done(self) -> &'static str {
        match self {
            Checker::Electrical => "Electrical rules checked",
            Checker::Design => "Design rules checked",
        }
    }

    fn canceled(self) -> &'static str {
        match self {
            Checker::Electrical => "Electrical rules check canceled",
            Checker::Design => "Design rules check canceled",
        }
    }

    fn index(self) -> usize {
        match self {
            Checker::Electrical => 0,
            Checker::Design => 1,
        }
    }
}

/// A notebook page of KiCad's checker window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Violations,
    Unconnected,
    Parity,
    Ignored,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Section::Violations => "Violations",
            Section::Unconnected => "Unconnected",
            Section::Parity => "Parity",
            Section::Ignored => "Ignored",
        }
    }

    /// The page title of KiCad's window, without its count.
    pub fn full_title(self) -> &'static str {
        match self {
            Section::Violations => "Violations",
            Section::Unconnected => "Unconnected items",
            Section::Parity => "Schematic parity",
            Section::Ignored => "Ignored tests",
        }
    }

    fn of_page(page: DrcPage) -> Section {
        match page {
            DrcPage::Violations => Section::Violations,
            DrcPage::Unconnected => Section::Unconnected,
            DrcPage::Parity => Section::Parity,
        }
    }
}

/// One row of the shown page: a marker by its id, or an ignored test by its place in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Marker(u32),
    Group { first: u32, count: u32 },
    Ignored(usize),
}

/// The rows of a page of markers: a header for each run of two or more markers of one rule, then the markers, each with
/// the part of its message that the others of the run do not have.
fn grouped(ids: &[u32], violations: &[Violation]) -> (Vec<Row>, Vec<String>) {
    let by_id: HashMap<u32, &Violation> = violations.iter().map(|v| (v.id, v)).collect();
    let listed: Vec<&Violation> = ids.iter().filter_map(|id| by_id.get(id).copied()).collect();
    let (mut rows, mut texts) = (Vec::new(), Vec::new());
    let mut start = 0;
    while start < listed.len() {
        let rule = &listed[start].rule;
        let end = listed[start..].iter().position(|v| &v.rule != rule).map_or(listed.len(), |n| start + n);
        let run = &listed[start..end];
        if run.len() == 1 {
            rows.push(Row::Marker(run[0].id));
            texts.push(run[0].rule.clone());
        } else {
            rows.push(Row::Group { first: run[0].id, count: run.len() as u32 });
            texts.push(String::new());
            let messages: Vec<&str> = run.iter().map(|v| without_severity(&v.message)).collect();
            for (v, text) in run.iter().zip(distinct_parts(&messages)) {
                rows.push(Row::Marker(v.id));
                texts.push(text);
            }
        }
        start = end;
    }
    (rows, texts)
}

/// The text of a marker without the severity word that its list gives it, which changes when the marker is excluded.
fn without_severity(message: &str) -> &str {
    ["Excluded warning: ", "Excluded error: ", "Warning: ", "Error: "].iter().find_map(|prefix| message.strip_prefix(prefix)).unwrap_or(message)
}

/// Each message without the words that every message begins with, but for the word before the first difference. The
/// cut is marked by an ellipsis. Messages that are all the same give empty texts.
fn distinct_parts(messages: &[&str]) -> Vec<String> {
    let first = messages[0];
    if messages.iter().all(|message| *message == first) {
        return vec![String::new(); messages.len()];
    }
    let common = messages.iter().skip(1).fold(first.len(), |len, message| {
        let same = first.chars().zip(message.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum::<usize>();
        len.min(same)
    });
    let shared = &first[..common];
    let cut = shared.rfind(' ').and_then(|last| shared[..last].rfind(' ')).map_or(0, |previous| previous + 1);
    messages.iter().map(|message| if cut == 0 { (*message).to_owned() } else { format!("\u{2026}{}", &message[cut..]) }).collect()
}

/// The markers of a finished run, how long it took, and whether the user cancelled it.
pub struct Finished<T> {
    pub markers: T,
    pub seconds: f64,
    pub cancelled: bool,
}

enum Outcome {
    Design(Finished<DrcMarkers>),
    /// The markers, and the marker that each item of the run's list draws on its sheets.
    Electrical(Finished<ErcMarkers>, Vec<Option<ScreenMarker>>),
}

pub struct Running {
    pub checker: Checker,
    pub progress: Arc<ProgressReporter>,
    result: Receiver<Result<Outcome, String>>,
    started: f64,
}

/// The checks panel: the run in progress, the last result of each checker, the checker whose result shows, the
/// severity filter and the shown page of each checker, KiCad's options of the DRC window, and the rows of the page.
pub struct Checks {
    pub shown: Checker,
    pub running: Option<Running>,
    pub drc: Option<Finished<DrcMarkers>>,
    pub erc: Option<Finished<ErcMarkers>>,
    severities: [i32; 2],
    pages: [Section; 2],
    /// `m_cbRefillZones`, checked by default.
    pub refill_zones: bool,
    /// `m_cbTestFootprints`.
    pub test_footprints: bool,
    /// `m_DRCDialog.report_all_track_errors` of the window's menu.
    pub report_all_track_errors: bool,
    pub rows: Vec<Row>,
    /// The part of each marker's message that tells it from the others of its rule, by row.
    pub row_text: Vec<String>,
    scroll_to: Option<u32>,
    /// The `SCH_MARKER` of each item of the last ERC run, as the run listed them; none for a marker that the
    /// sheets do not draw or that was deleted.
    pub(super) erc_drawn: Vec<Option<ScreenMarker>>,
    /// The exclusion comment in edit.
    pub comment: Option<CommentEdit>,
    /// The resolution report of a violation or of the selected items.
    pub inspection: Option<super::inspect::Inspection>,
    /// Save report was asked; the next frame opens the file dialog.
    pub(super) save_asked: bool,
}

impl Default for Checks {
    fn default() -> Checks {
        Checks {
            shown: Checker::Electrical,
            running: None,
            drc: None,
            erc: None,
            severities: [RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING; 2],
            pages: [Section::Violations; 2],
            refill_zones: true,
            test_footprints: false,
            report_all_track_errors: false,
            rows: Vec::new(),
            row_text: Vec::new(),
            scroll_to: None,
            erc_drawn: Vec::new(),
            comment: None,
            inspection: None,
            save_asked: false,
        }
    }
}

impl Checks {
    /// `getSeverities` of the shown checker's window.
    pub fn severities(&self) -> i32 {
        self.severities[self.shown.index()]
    }

    /// The shown page of the shown checker's window.
    pub fn page(&self) -> Section {
        self.pages[self.shown.index()]
    }

    /// The pages of the shown checker's window, in KiCad's order.
    pub fn pages(&self) -> &'static [Section] {
        match self.shown {
            Checker::Electrical => &[Section::Violations, Section::Ignored],
            Checker::Design => &[Section::Violations, Section::Unconnected, Section::Parity, Section::Ignored],
        }
    }

    pub fn ran(&self) -> bool {
        match self.shown {
            Checker::Electrical => self.erc.is_some(),
            Checker::Design => self.drc.is_some(),
        }
    }

    /// The seconds and the cancel of the shown checker's last run.
    pub fn finished(&self) -> Option<(f64, bool)> {
        match self.shown {
            Checker::Electrical => self.erc.as_ref().map(|f| (f.seconds, f.cancelled)),
            Checker::Design => self.drc.as_ref().map(|f| (f.seconds, f.cancelled)),
        }
    }

    /// The error, warning and exclusion badges of the shown checker.
    pub fn badges(&self) -> Option<[(usize, bool); 3]> {
        match self.shown {
            Checker::Electrical => self.erc.as_ref().map(|f| {
                let m = &f.markers;
                [(m.errors, false), (m.warnings, false), (m.exclusions, false)]
            }),
            Checker::Design => self.drc.as_ref().map(|f| {
                let m = &f.markers;
                [(m.errors, m.errors_overflowed), (m.warnings, m.warnings_overflowed), (m.exclusions, false)]
            }),
        }
    }

    /// The count of a section header: the markers that the filter shows, as the page title counts them.
    pub fn count(&self, section: Section) -> String {
        let severities = self.severities();
        match (self.shown, section) {
            (Checker::Electrical, Section::Ignored) => self.erc.as_ref().map_or(0, |f| f.markers.ignored.len()).to_string(),
            (Checker::Electrical, _) => self.erc.as_ref().map_or(0, |f| f.markers.count(severities)).to_string(),
            (Checker::Design, Section::Ignored) => self.drc.as_ref().map_or(0, |f| f.markers.ignored.len()).to_string(),
            (Checker::Design, _) => {
                let page = DrcPage::ALL.into_iter().find(|&page| Section::of_page(page) == section).expect("a marker section is a page");
                self.drc.as_ref().map_or_else(String::new, |f| f.markers.count(page, severities))
            }
        }
    }

    pub fn ignored(&self) -> Vec<&str> {
        match self.shown {
            Checker::Electrical => self.erc.iter().flat_map(|f| &f.markers.ignored).map(|(_, text)| text.as_str()).collect(),
            Checker::Design => self.drc.iter().flat_map(|f| &f.markers.ignored).map(|(_, text)| text.as_str()).collect(),
        }
    }

    /// The tree node of a marker of the shown checker.
    pub fn node(&self, id: u32) -> Option<&MarkerNode> {
        let index = id.checked_sub(1)? as usize;
        match self.shown {
            Checker::Electrical => self.erc.as_ref()?.markers.markers.get(index).map(|m| &m.node),
            Checker::Design => self.drc.as_ref()?.markers.markers.get(index).map(|m| &m.node),
        }
    }

    /// The markers of the shown checker that the filter shows, by section: at most `TREE_LIMIT` in a section, as
    /// `RC_TREE_MODEL::rebuildTree` puts them in a tree. A marker's id is its place in the run's list, plus one.
    fn sections(&self) -> Vec<(Section, Vec<u32>)> {
        let severities = self.severities();
        let shown = |node: &MarkerNode| node.severity & severities != 0;
        let id = |index: usize| index as u32 + 1;
        match self.shown {
            Checker::Electrical => {
                let ids = self.erc.iter().flat_map(|f| f.markers.markers.iter().enumerate()).filter(|(_, m)| shown(&m.node)).map(|(i, _)| id(i));
                vec![(Section::Violations, ids.take(TREE_LIMIT).collect())]
            }
            Checker::Design => DrcPage::ALL
                .into_iter()
                .map(|page| {
                    let markers = self.drc.iter().flat_map(|f| f.markers.markers.iter().enumerate());
                    let ids = markers.filter(|(_, m)| m.page == page && shown(&m.node)).map(|(i, _)| id(i));
                    (Section::of_page(page), ids.take(TREE_LIMIT).collect())
                })
                .collect(),
        }
    }

    /// Whether the severity filter hides a marker of the shown page.
    pub fn hides_markers(&self) -> bool {
        let (severities, page) = (self.severities(), self.page());
        let hidden = |node: &MarkerNode| node.severity & severities == 0;
        match self.shown {
            Checker::Electrical => page == Section::Violations && self.erc.iter().flat_map(|f| &f.markers.markers).any(|m| hidden(&m.node)),
            Checker::Design => self.drc.iter().flat_map(|f| &f.markers.markers).any(|m| Section::of_page(m.page) == page && hidden(&m.node)),
        }
    }

    /// The markers of the shown page, in the order of its tree.
    fn page_ids(&self) -> Vec<u32> {
        let page = self.page();
        self.sections().into_iter().find(|&(section, _)| section == page).map(|(_, ids)| ids).unwrap_or_default()
    }
}

fn severity_of(node: &MarkerNode) -> Severity {
    match node.severity {
        RPT_SEVERITY_EXCLUSION => Severity::Exclusion,
        RPT_SEVERITY_WARNING => Severity::Warning,
        _ => Severity::Error,
    }
}

fn violation(id: u32, node: &MarkerNode, rule: &str, place: Place, at: V2, sheets: Vec<String>) -> Violation {
    Violation {
        id,
        severity: severity_of(node),
        rule: rule.to_owned(),
        message: node.text.clone(),
        items: node.items.iter().map(|(_, text)| text.clone()).collect(),
        ids: node.items.iter().map(|&(id, _)| id).collect(),
        place,
        at,
        sheets,
    }
}

/// Runs `check` on its own thread; `waker` wakes the window when the result is ready.
fn spawn(name: &str, waker: Option<Waker>, check: impl FnOnce() -> Result<Outcome, String> + Send + 'static) -> Receiver<Result<Outcome, String>> {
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

impl State {
    pub(super) fn report_units(&self) -> (EdaUnits, ErcUnits) {
        match self.doc.cursor.units {
            Units::Mm => (EdaUnits::Mm, ErcUnits::Mm),
            Units::Mil => (EdaUnits::Mils, ErcUnits::Mils),
        }
    }

    fn start_check(&mut self, checker: Checker, progress: Arc<ProgressReporter>, result: Receiver<Result<Outcome, String>>) {
        self.ui.checks_open = true;
        self.checks.shown = checker;
        self.checks.running = Some(Running { checker, progress, result, started: self.ui.now });
        self.ui.selected_violation = None;
        self.checks.comment = None;
    }

    /// `DIALOG_ERC::OnRunERCClick` on the open schematic, on its own thread.
    pub(in crate::shell) fn run_erc(&mut self) {
        if self.checks.running.is_some() {
            return;
        }
        let Some(Ok(loaded)) = self.engine.as_ref().map(erc_input) else {
            self.toast("No schematic", "The electrical rules check needs a schematic.", false);
            return;
        };
        let units = self.report_units().1;
        let progress = Arc::new(ProgressReporter::new(0));
        let reporter = progress.clone();
        let result = spawn("kelvin-erc", self.waker.clone(), move || {
            let started = Instant::now();
            let (markers, shown) = run_erc(&loaded, Some(&reporter), |netlist, settings, markers| {
                (ErcMarkers::new(netlist, settings, markers, units), markers.iter().map(|marker| ScreenMarker::new(marker, settings)).collect())
            })
            .map_err(|error| error.to_string())?;
            let seconds = started.elapsed().as_secs_f64();
            Ok(Outcome::Electrical(Finished { markers, seconds, cancelled: reporter.is_cancelled() }, shown))
        });
        self.start_check(Checker::Electrical, progress, result);
    }

    /// `DIALOG_DRC::OnRunDRCClick`: the zone refill as its own undoable step, then `DRC_TOOL::RunTests` on a copy of
    /// the board, on its own thread.
    pub(in crate::shell) fn run_drc(&mut self) {
        if self.checks.running.is_some() {
            return;
        }
        if self.engine.as_ref().is_some_and(|engine| engine.design().board.is_some()) && self.checks.refill_zones {
            self.engine_call(Call { command: "zone.fill".into(), args: json!({}) });
        }
        let Some(Ok(input)) = self.engine.as_ref().map(DrcInput::new) else {
            self.toast("No board", "The design rules check needs a board.", false);
            return;
        };
        let options = RunOptions {
            units: self.report_units().0,
            report_all_track_errors: self.checks.report_all_track_errors,
            test_footprints: self.checks.test_footprints,
        };
        let progress = Arc::new(ProgressReporter::new(phase_count()));
        let reporter = progress.clone();
        let result = spawn("kelvin-drc", self.waker.clone(), move || {
            let started = Instant::now();
            let markers = input.run(options, Some(&reporter), |context, engine, violations, parity| DrcMarkers::new(context, engine, violations, parity));
            let seconds = started.elapsed().as_secs_f64();
            Ok(Outcome::Design(Finished { markers, seconds, cancelled: reporter.is_cancelled() }))
        });
        self.start_check(Checker::Design, progress, result);
    }

    /// `OnCancelClick` while a check runs: the run stops at its next phase and shows what it found.
    pub(in crate::shell) fn cancel_check(&mut self) {
        if let Some(running) = &self.checks.running {
            running.progress.cancel();
        }
    }

    /// Shows the result of a finished check, and repaints the progress of a running one.
    pub(in crate::shell) fn take_check(&mut self, tx: &mut Tx) -> bool {
        if let Some(id) = self.checks.scroll_to.take() {
            tx.scroll_into_view(row_key(id));
        }
        self.ask_report(tx);
        let Some(running) = &self.checks.running else { return false };
        let received = match (rune::is_headless(), self.ui.now >= running.started + HEADLESS_WAIT) {
            (true, false) => {
                tx.wake_after(PROGRESS_REPAINT);
                return true;
            }
            (true, true) => running.result.recv().map_err(|_| TryRecvError::Disconnected),
            (false, _) => running.result.try_recv(),
        };
        let result = match received {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                tx.wake_after(PROGRESS_REPAINT);
                return true;
            }
            Err(TryRecvError::Disconnected) => Err("The check stopped before it finished.".into()),
        };
        self.finish_check(result);
        true
    }

    /// Waits for the running check and shows its outcome: the snapshot scenes need the lists at once.
    pub(super) fn wait_for_check(&mut self) {
        if let Some(Ok(result)) = self.checks.running.as_ref().map(|running| running.result.recv()) {
            self.finish_check(result);
        }
    }

    /// Shows the outcome of the check that ran: its lists, its markers on the canvases, and a toast.
    fn finish_check(&mut self, result: Result<Outcome, String>) {
        let Some(running) = self.checks.running.take() else { return };
        let checker = running.checker;
        let (cancelled, badges) = match result {
            Ok(Outcome::Design(finished)) => {
                let cancelled = finished.cancelled;
                self.checks.drc = Some(finished);
                (cancelled, self.checks.badges())
            }
            Ok(Outcome::Electrical(finished, drawn)) => {
                let cancelled = finished.cancelled;
                self.checks.erc = Some(finished);
                self.checks.erc_drawn = drawn;
                (cancelled, self.checks.badges())
            }
            Err(message) => {
                self.toast(format!("{} not run", checker.short()), message, false);
                return;
            }
        };
        if let Some([(errors, _), (warnings, _), _]) = badges {
            let title = if cancelled { checker.canceled() } else { checker.done() };
            self.toast(title, format!("{errors} errors, {warnings} warnings."), false);
        }
        self.checks.comment = None;
        self.show_markers();
    }

    /// The rows of the checks list and the violations that the palette searches, after a run or a change of the
    /// filter, the shown checker, or a collapsed section.
    pub(in crate::shell) fn sync_checks(&mut self) {
        let checks = &self.checks;
        let severities = checks.severities();
        let shown = |node: &MarkerNode| node.severity & severities != 0;
        let mut violations: Vec<Violation> = Vec::new();
        match checks.shown {
            Checker::Electrical => {
                for (i, m) in checks.erc.iter().flat_map(|f| f.markers.markers.iter().enumerate()).filter(|(_, m)| shown(&m.node)) {
                    violations.push(violation(i as u32 + 1, &m.node, m.code.title(), Place::Sheet(m.sheet.clone()), m.position, m.sheets.clone()));
                }
            }
            Checker::Design => {
                for (i, m) in checks.drc.iter().flat_map(|f| f.markers.markers.iter().enumerate()).filter(|(_, m)| shown(&m.node)) {
                    violations.push(violation(i as u32 + 1, &m.node, m.code.title(), Place::Board { marker: m.drawn() }, m.position, Vec::new()));
                }
            }
        }
        let (rows, row_text) = match checks.page() {
            Section::Ignored => ((0..checks.ignored().len()).map(Row::Ignored).collect(), Vec::new()),
            _ => grouped(&checks.page_ids(), &violations),
        };
        if self.ui.selected_violation.is_some_and(|id| !violations.iter().any(|v| v.id == id)) {
            self.ui.selected_violation = None;
        }
        self.checks.rows = rows;
        self.checks.row_text = row_text;
        self.doc.violations = violations;
    }

    /// The panel's checker: ERC or DRC.
    pub(in crate::shell) fn show_checker(&mut self, checker: Checker) {
        if self.checks.shown != checker {
            self.checks.shown = checker;
            self.ui.selected_violation = None;
            self.sync_checks();
        }
    }

    /// `OnSeverity`: shows or hides the markers of one severity.
    pub(in crate::shell) fn toggle_severity(&mut self, severity: i32) {
        self.checks.severities[self.checks.shown.index()] ^= severity;
        self.sync_checks();
    }

    /// The notebook's page change.
    pub(in crate::shell) fn show_page(&mut self, section: Section) {
        self.checks.pages[self.checks.shown.index()] = section;
        self.sync_checks();
    }

    /// Shows a marker on the board for each DRC marker of the last run that has a view layer.
    pub(in crate::shell) fn mark_board(&mut self) {
        let markers: Vec<(V2, Severity)> = self
            .checks
            .drc
            .iter()
            .flat_map(|f| &f.markers.markers)
            .filter(|m| m.drawn())
            .map(|m| (m.position, severity_of(&m.node)))
            .collect();
        if let Some(pcb) = self.pcb.as_mut() {
            pcb.mark(&mut self.canvases[BOARD].scene, markers);
        }
    }

    /// `RC_TREE_MODEL::NextMarker` and `PrevMarker` in the shown page, then the travel to the marker.
    pub(in crate::shell) fn step_marker(&mut self, forward: bool) {
        let ids = self.checks.page_ids();
        let current = self.ui.selected_violation.and_then(|id| ids.iter().position(|&x| x == id));
        let step = if forward { next_marker(ids.len(), current) } else { prev_marker(ids.len(), current) };
        if let Some(index) = step {
            self.travel_to_violation(ids[index]);
            self.checks.scroll_to = Some(ids[index]);
        }
    }

    /// Selects the violation, shows its sheet or the board, and frames its items, as `DIALOG_ERC` and `DIALOG_DRC`
    /// focus a marker. The panel shows the marker's page.
    pub fn travel_to_violation(&mut self, id: u32) {
        self.ui.selected_violation = Some(id);
        self.ui.checks_open = true;
        let Some(v) = self.doc.violations.iter().find(|v| v.id == id).cloned() else { return };
        let section = self.checks.sections().into_iter().find(|(_, ids)| ids.contains(&id)).map(|(section, _)| section);
        if let Some(section) = section.filter(|&section| section != self.checks.page()) {
            self.show_page(section);
        }
        let reach_nm = match &v.place {
            Place::Sheet(path) => {
                let Some(sheet) = self.sheets.as_ref().and_then(|s| s.entries.iter().position(|e| e.path == *path)) else { return };
                self.set_view(View::Schematic);
                self.go_to_sheet(sheet);
                MARKER_REACH_NM / SCH_IU_NM
            }
            Place::Board { .. } => {
                self.set_view(View::Board);
                MARKER_REACH_NM
            }
        };
        self.set_selection(v.ids.iter().copied().collect());
        match self.selection_bounds() {
            Some((lo, hi)) => self.probe_to(lo, hi, true),
            None => {
                let reach = V2::new(reach_nm, reach_nm);
                self.probe_to(v.at - reach, v.at + reach, true);
            }
        }
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "edit_tests.rs"]
mod edit_tests;
