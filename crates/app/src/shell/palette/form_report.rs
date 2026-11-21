use rune::{Color, Cursor, El, col, row, spacer, text};

use kelvin_engine::core::Diff;

use super::form::Form;
use crate::shell::State;
use crate::theme::{Colors, motion, radius, text as ty};

pub(super) fn report_panel(form: &Form, c: &Colors) -> Option<El> {
    if let Some(log) = form.export.as_ref().and_then(|export| export.log.as_ref()) {
        let title = form.export.as_ref().and_then(|export| export.spec.job).map_or("Report", |job| job.report);
        let lines: Vec<El> = log.iter().map(|line| text(line.trim_end().to_owned()).font(ty::LABEL).color(c.ink).wrap().w_full()).collect();
        let well = col().key("arg-messages").w_full().h(DIALOG_MESSAGES_H * 2.0).px(10.0).py(8.0).gap(4.0).fill(c.well).radius(radius::ROW).border(0.5, c.edge).scroll(rune::ScrollSpec { stick_bottom: false }).role("log").label(title).children(lines);
        return Some(col().px(12.0).py(10.0).gap(6.0).child(text(title).font(ty::LABEL_STRONG).color(c.ink)).child(well));
    }
    let title = form.dialog.map(|d| d.report).filter(|title| !title.is_empty())?;
    let shown = shown_messages(form);
    let lines: Vec<El> = if form.messages.is_empty() {
        vec![text(form.dialog.map_or("", |d| d.idle)).font(ty::LABEL).color(c.ink_muted)]
    } else {
        shown
            .into_iter()
            .map(|(severity, message)| {
                let color = match severity.as_str() {
                    "error" => c.error,
                    "warning" => c.warning,
                    _ => c.ink,
                };
                text(message.clone()).font(ty::LABEL).color(color).wrap().w_full()
            })
            .collect()
    };
    let well = col().key("arg-messages").w_full().h(WELL_H).px(10.0).py(WELL_PAD).gap(WELL_GAP).fill(c.well).radius(radius::ROW).border(0.5, c.edge).scroll(rune::ScrollSpec { stick_bottom: false }).role("log").label(title).children(lines);
    let head = row().gap(6.0).items_center().child(text(title).font(ty::LABEL_STRONG).color(c.ink)).child(spacer()).children(form.pool.is_empty().then(|| row().gap(6.0).children(FILTERS.iter().enumerate().map(|(index, (name, _))| filter_chip(form, index, name, c)))));
    Some(col().px(12.0).pt(8.0).pb(10.0).gap(6.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(head).child(well))
}

const FILTERS: [(&str, &str); 5] = [("All", ""), ("Errors", "error"), ("Warnings", "warning"), ("Actions", "action"), ("Infos", "info")];

fn severity_rank(severity: &str) -> usize {
    FILTERS.iter().position(|(_, kind)| *kind == severity).unwrap_or(FILTERS.len())
}

fn shown_messages(form: &Form) -> Vec<&(String, String)> {
    let kind = FILTERS[form.filter].1;
    let mut shown: Vec<&(String, String)> = form.messages.iter().filter(|(severity, _)| kind.is_empty() || severity == kind).collect();
    shown.sort_by_key(|(severity, _)| severity_rank(severity));
    shown
}

fn filter_chip(form: &Form, index: usize, name: &'static str, c: &Colors) -> El {
    let kind = FILTERS[index].1;
    let count = form.messages.iter().filter(|(severity, _)| kind.is_empty() || severity == kind).count();
    let on = form.filter == index;
    let label = format!("{name} {count}");
    row().key(format!("report-filter-{index}"))
        .h(24.0)
        .px(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .hover(c.hover)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("radio")
        .checked(on)
        .label(label.clone())
        .motion(motion::FAST)
        .child(text(label).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(if on { c.ink } else { c.ink_muted }))
        .on_press(move |s: &mut State| {
            if let Some(form) = s.palette.form.as_mut() {
                form.filter = index;
            }
        })
}

pub(super) fn counts(messages: &[(String, String)]) -> String {
    let parts: Vec<String> = [("error", "error", "errors"), ("warning", "warning", "warnings"), ("action", "action", "actions")]
        .into_iter()
        .filter_map(|(kind, one, many)| {
            let n = messages.iter().filter(|(severity, _)| severity == kind).count();
            (n > 0).then(|| format!("{n} {}", if n == 1 { one } else { many }))
        })
        .collect();
    match (parts.is_empty(), messages.len()) {
        (false, _) => parts.join(", "),
        (true, 0) => String::new(),
        (true, n) => format!("{n} {}", if n == 1 { "message" } else { "messages" }),
    }
}

const DIALOG_MESSAGES_H: f32 = 120.0;
const WELL_ROWS: f32 = 4.0;
const WELL_PAD: f32 = 4.0;
const WELL_GAP: f32 = 4.0;
const WELL_H: f32 = WELL_PAD * 2.0 + WELL_ROWS * 16.0 + (WELL_ROWS - 1.0) * WELL_GAP;

pub(super) fn summary(diff: &Diff, changed: Option<usize>) -> String {
    match changed {
        Some(0) => return "No reference changes.".into(),
        Some(n) => return format!("{n} {} changed", if n == 1 { "symbol" } else { "symbols" }),
        None => {}
    }
    let (added, removed, modified) = (diff.added.len(), diff.removed.len(), diff.modified.len());
    if added + removed + modified == 0 {
        return "No changes.".into();
    }
    let parts: Vec<String> = [(added, "added"), (removed, "removed"), (modified, "changed")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, verb)| format!("{n} {verb}"))
        .collect();
    let mut kinds: Vec<&str> = diff.added.iter().chain(&diff.removed).chain(&diff.modified).map(|c| c.kind).collect();
    kinds.dedup();
    let kinds = if kinds.len() <= 3 { format!(" \u{b7} {}", kinds.join(", ")) } else { String::new() };
    format!("{}{kinds}", parts.join(", "))
}
