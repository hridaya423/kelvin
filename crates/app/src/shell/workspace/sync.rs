use std::time::Instant;

use kelvin_engine::core::{BatchError, Call};
use rune::{Cursor, El, col, el, row, text};
use serde_json::{Value, json};

use super::super::engine_away::{Preview, Returned};
use super::super::keymap::Action;
use super::super::open::Opening;
use super::super::{State, View, chrome};
use crate::theme::{Colors, motion, radius, space, text as ty};

const SETTLE: f64 = 0.35;
const LISTED: usize = 8;
pub const COMMAND: &str = "board.update_from_schematic";

pub struct Sync {
    checked: bool,
    pub(in super::super) stale: bool,
    stale_at: Option<f64>,
    pub changes: Vec<Change>,
    pub problem: Option<String>,
    pub open: bool,
    pub check_ms: f64,
}

impl Default for Sync {
    fn default() -> Sync {
        Sync { checked: false, stale: true, stale_at: None, changes: Vec::new(), problem: None, open: false, check_ms: 0.0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub severity: String,
    pub message: String,
    pub references: Vec<String>,
}

impl Change {
    pub fn count(&self) -> usize {
        self.references.len().max(1)
    }

    pub fn shown(&self) -> String {
        match self.references.as_slice() {
            [] | [_] => self.message.clone(),
            [a, b] => self.message.replacen(a, &format!("{a} and {b}"), 1),
            [a, b, c] => self.message.replacen(a, &format!("{a}, {b} and {c}"), 1),
            [a, b, rest @ ..] => self.message.replacen(a, &format!("{a}, {b} and {} more", rest.len()), 1),
        }
    }
}

pub fn changes_of(report: &Value) -> (Vec<Change>, Vec<Change>) {
    let mut groups: Vec<(String, String, Change)> = Vec::new();
    for row in report["report"].as_array().into_iter().flatten() {
        let severity = row["severity"].as_str().unwrap_or_default();
        let message = row["message"].as_str().unwrap_or_default();
        if severity == "info" || message.is_empty() {
            continue;
        }
        let reference = row["reference"].as_str().filter(|reference| !reference.is_empty() && message.contains(*reference));
        let template = reference.map_or_else(|| message.to_owned(), |reference| message.replacen(reference, "\u{0}", 1));
        match groups.iter_mut().find(|(kind, pattern, _)| kind == severity && *pattern == template) {
            Some((_, _, change)) if reference.is_some() => change.references.extend(reference.map(str::to_owned)),
            Some(_) => {}
            None => groups.push((severity.to_owned(), template, Change { severity: severity.to_owned(), message: message.to_owned(), references: reference.map(str::to_owned).into_iter().collect() })),
        }
    }
    groups.into_iter().map(|(_, _, change)| change).partition(|change| change.severity == "action")
}

pub fn mark_stale(s: &mut State) {
    s.sync.stale = true;
}

fn watched(s: &State) -> bool {
    matches!(s.opening, Opening::Ready) && s.pcb.is_some() && s.sheets.is_some() && super::split::shows(s, View::Board) && s.tools.active.is_none() && !s.engine_running()
}

pub fn poll(s: &mut State, now: f64) -> bool {
    if !s.sync.stale || !watched(s) {
        return false;
    }
    let since = *s.sync.stale_at.get_or_insert(now);
    if s.sync.checked && now - since < SETTLE {
        return true;
    }
    check(s);
    true
}

fn check(s: &mut State) {
    let call = Call { command: COMMAND.into(), args: json!({ "dry_run": true }) };
    (s.sync.checked, s.sync.stale, s.sync.stale_at) = (true, false, None);
    if s.may_go_away() {
        s.send_away(Preview::None, None, move |engine| {
            let started = Instant::now();
            let result = engine.preview_batch_output(&[call]).map(|(_, output)| output);
            Returned::SyncChecked(Box::new(result), started.elapsed().as_secs_f64() * 1000.0)
        });
        return;
    }
    let started = Instant::now();
    let Some(engine) = s.engine.as_mut() else { return };
    let result = engine.preview_batch_output(&[call]).map(|(_, output)| output);
    checked(s, result, started.elapsed().as_secs_f64() * 1000.0);
}

pub(in super::super) fn checked(s: &mut State, result: Result<Vec<Value>, BatchError>, ms: f64) {
    s.sync.check_ms = ms;
    match result {
        Ok(output) => {
            let (actions, problems) = changes_of(output.first().unwrap_or(&Value::Null));
            s.sync.problem = problems.iter().find(|row| row.severity == "error").map(|row| row.message.clone());
            s.sync.changes = actions;
            s.sync.changes.extend(problems.into_iter().filter(|row| row.severity == "warning"));
        }
        Err(error) => {
            s.sync.changes.clear();
            s.sync.problem = Some(error.to_string());
        }
    }
    if s.sync.changes.is_empty() {
        s.sync.open = false;
    }
}

pub fn apply(s: &mut State) {
    let before = s.engine.as_ref().map(kelvin_engine::core::Engine::revision);
    s.engine_call(Call { command: COMMAND.into(), args: json!({}) });
    if s.engine.as_ref().map(kelvin_engine::core::Engine::revision) != before {
        s.sync.open = false;
        let count = pending(s);
        s.toast("Board updated from the schematic", format!("{count} {} applied as one step. Undo reverts all of them.", if count == 1 { "change" } else { "changes" }), false);
    }
}

pub fn pending(s: &State) -> usize {
    s.sync.changes.iter().filter(|change| change.severity == "action").map(Change::count).sum()
}

fn change_row(c: &Colors, change: &Change) -> El {
    let warning = change.severity == "warning";
    row().gap(8.0)
        .items_start()
        .min_h(20.0)
        .child(el().mt(6.0).size(6.0, 6.0).radius(radius::FULL).fill(if warning { c.warning } else { c.ink_muted }).a11y_hidden())
        .child(text(change.shown()).font(ty::LABEL).color(c.ink).wrap().min_w(0.0).grow(1.0))
}

fn badge(s: &State, c: &Colors, count: usize) -> El {
    let open = s.sync.open;
    row().key("sync-badge")
        .h(space::ROW_H)
        .px(10.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .role("button")
        .label("Board updates from the schematic")
        .focus_selected(open)
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .press(c.pressed)
        .motion(motion::FAST)
        .on_press_tx(|s: &mut State, tx| {
            tx.instant();
            s.sync.open = !s.sync.open;
        })
        .child(el().size(8.0, 8.0).radius(radius::FULL).fill(c.accent).a11y_hidden())
        .child(text(format!("{count} {} from the schematic", if count == 1 { "board update" } else { "board updates" })).font(ty::LABEL_STRONG).color(c.ink))
        .child(chrome::disclosure(c, open))
}

pub fn view(s: &State) -> Option<El> {
    let count = pending(s);
    if !watched(s) || (count == 0 && s.sync.problem.is_none()) {
        return None;
    }
    let c = &s.theme.c;
    let k = &s.theme.kit;
    if count == 0 {
        let problem = s.sync.problem.clone().unwrap_or_default();
        return Some(
            chrome::pill(c)
                .key("sync")
                .px(12.0)
                .gap(8.0)
                .help(problem.clone())
                .transition(motion::fade(motion::MODERATE, motion::FAST_EXIT))
                .child(el().size(8.0, 8.0).radius(radius::FULL).fill(c.warning).a11y_hidden())
                .child(text(problem).font(ty::LABEL).color(c.ink_muted).truncate().max_w(420.0)),
        );
    }
    let mut panel = chrome::surface(c).key("sync").padding(4.0).gap(2.0).max_w(460.0).transition(motion::fade(motion::MODERATE, motion::FAST_EXIT)).child(badge(s, c, count));
    if s.sync.open {
        let more = s.sync.changes.len().saturating_sub(LISTED);
        let list = col().key("sync-list")
            .px(10.0)
            .py(6.0)
            .gap(4.0)
            .children(s.sync.changes.iter().take(LISTED).map(|change| change_row(c, change)))
            .children((more > 0).then(|| text(format!("and {more} more")).font(ty::LABEL).color(c.ink_muted)));
        let keeps = text("Placement and routing stay. Footprints without a symbol are kept.").font(ty::LABEL).color(c.ink_muted).wrap();
        let buttons = row().gap(space::BUTTON_GAP)
            .justify_end()
            .child(chrome::button(k, "sync-options", "Options…", chrome::Weight::Secondary).on_press(|s: &mut State| s.run(Action::UpdatePcbFromSchematic)))
            .child(chrome::button(k, "sync-apply", &format!("Update board ({count})"), chrome::Weight::Primary).on_press(apply));
        panel = panel.child(el().h(0.5).mx(6.0).fill(c.rule)).child(list).child(col().px(10.0).pb(6.0).gap(10.0).child(keeps).child(buttons));
    }
    Some(panel.clip_rounded(radius::PANEL))
}
