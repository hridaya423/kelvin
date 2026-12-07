use rune::{Color, Cursor, El, col, el, row, spacer, text};

use kelvin_engine::core::Diff;

use super::form::Form;
use crate::shell::State;
use crate::theme::{Colors, motion, radius, text as ty};

pub struct Details {
    pub title: String,
    groups: Vec<Group>,
    selectable: bool,
    pub selected: Option<usize>,
    table: Option<Table>,
}

struct Table {
    headers: [&'static str; 4],
    rows: Vec<[String; 4]>,
}

struct Group {
    name: String,
    rows: Vec<[String; 3]>,
    missing: Option<String>,
}

impl Details {
    #[cfg(test)]
    pub fn members(&self) -> (String, usize) {
        self.groups.first().map(|group| (group.name.clone(), group.rows.len())).unwrap_or_default()
    }

    pub fn list(title: &str, name: String, lines: Vec<String>) -> Box<Details> {
        Box::new(Details {
            title: title.to_owned(),
            groups: vec![Group { name, rows: lines.into_iter().map(|line| [String::new(), line, String::new()]).collect(), missing: None }],
            selectable: false,
            selected: None,
            table: None,
        })
    }

    pub fn table(title: &str, headers: [&'static str; 4], rows: Vec<[String; 4]>) -> Box<Details> {
        Box::new(Details { title: title.to_owned(), groups: Vec::new(), selectable: false, selected: None, table: Some(Table { headers, rows }) })
    }

    #[cfg(test)]
    pub fn lines(&self) -> Vec<String> {
        self.groups.first().map(|group| group.rows.iter().map(|row| row[1].clone()).collect()).unwrap_or_default()
    }

    pub fn set_line(&mut self, at: usize, line: String) {
        if let Some(row) = self.groups.first_mut().and_then(|group| group.rows.get_mut(at)) {
            row[1] = line;
        }
    }

    pub fn choosable_list(title: &str, name: String, lines: Vec<String>, selected: Option<usize>) -> Box<Details> {
        let mut details = Details::list(title, name, lines);
        details.selectable = true;
        details.selected = selected;
        details
    }

    pub fn of(value: &serde_json::Value) -> Option<Box<Details>> {
        let text = |value: &serde_json::Value, key: &str| value[key].as_str().unwrap_or_default().to_owned();
        let groups = value["groups"]
            .as_array()?
            .iter()
            .map(|group| Group {
                name: text(group, "name"),
                rows: group["rows"].as_array().into_iter().flatten().map(|row| [text(row, "label"), text(row, "value"), text(row, "note")]).collect(),
                missing: group["missing"].as_str().map(str::to_owned),
            })
            .collect();
        Some(Box::new(Details { title: text(value, "title"), groups, selectable: false, selected: None, table: None }))
    }
}

const DETAIL_LABEL_W: f32 = 72.0;

fn select_row(s: &mut State, at: usize) {
    if let Some(details) = s.palette.form.as_mut().and_then(|form| form.details.as_deref_mut()) {
        details.selected = Some(at);
    }
    if let Some(form) = s.palette.form.as_mut()
        && let Some(dialog) = form.dialog
    {
        (dialog.changed)(form, "details");
    }
}

fn details_panel(details: &Details, c: &Colors) -> El {
    let group = |group: &Group| {
        let rows = group.rows.iter().enumerate().map(|(at, [label, value, note])| {
            let lines = col().gap(crate::theme::step::HALF).grow(1.0).min_w(0.0).child(text(value.clone()).font(ty::BODY).color(c.ink).wrap().w_full()).children((!note.is_empty()).then(|| text(note.clone()).font(ty::LABEL).color(c.ink_muted).wrap().w_full()));
            let line = row().gap(12.0).w_full().children((!label.is_empty()).then(|| text(label.clone()).font(ty::LABEL).color(c.ink_muted).w(DETAIL_LABEL_W))).child(lines);
            if !details.selectable {
                return line;
            }
            let on = details.selected == Some(at);
            line.key(format!("details-row-{at}"))
                .px(crate::theme::step::S1H)
                .py(3.0)
                .radius(radius::ROW)
                .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
                .hover(c.hover).press(c.pressed)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .role("option")
                .label(value.clone())
                .on_press(move |s: &mut State| select_row(s, at))
        });
        let missing = group.missing.iter().map(|words| text(words.clone()).font(ty::LABEL).color(c.warning).wrap().w_full());
        col().key(format!("details-{}", group.name)).gap(8.0).w_full().child(text(group.name.clone()).font(ty::LABEL_STRONG).color(c.ink)).children(rows).children(missing)
    };
    col()
        .key("arg-details")
        .px(12.0)
        .pt(12.0)
        .pb(12.0)
        .gap(crate::theme::step::S3H)
        .shrink()
        .min_h(0.0)
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .child(text(details.title.clone()).font(ty::BODY_STRONG).color(c.ink))
        .children(details.table.as_ref().map(|table| table_panel(table, c)))
        .children(details.groups.iter().map(group))
}

fn table_panel(table: &Table, c: &Colors) -> El {
    let cells = |cells: [&str; 4], strong: bool| {
        row().gap(12.0).w_full().children(cells.into_iter().map(|cell| {
            let words = text(cell.to_owned()).font(if strong { ty::LABEL_STRONG } else { ty::LABEL }).color(if strong { c.ink_muted } else { c.ink }).wrap().w_full();
            el().grow(1.0).w(0.0).min_w(0.0).child(words)
        }))
    };
    col()
        .key("details-table")
        .gap(crate::theme::step::S1H)
        .w_full()
        .child(cells(table.headers, true).pb(4.0).border_sides([0.0, 0.0, 0.5, 0.0], c.rule))
        .children(table.rows.iter().enumerate().map(|(at, row)| cells([&row[0], &row[1], &row[2], &row[3]], false).key(format!("details-table-row-{at}"))))
}

pub(super) fn report_panel(form: &Form, room: f32, c: &Colors) -> Option<El> {
    if let Some(details) = form.details.as_deref() {
        return Some(details_panel(details, c));
    }
    if let Some(log) = form.export.as_ref().and_then(|export| export.log.as_ref()) {
        let title = form.export.as_ref().and_then(|export| export.spec.job).map_or("Report", |job| job.report);
        let lines: Vec<El> = log.iter().map(|line| text(line.trim_end().to_owned()).font(ty::LABEL).color(c.ink).wrap().w_full()).collect();
        let well = col().key("arg-messages").w_full().h(DIALOG_MESSAGES_H * 2.0).px(crate::theme::step::S2H).py(8.0).gap(4.0).fill(c.well).radius(radius::ROW).border(0.5, c.edge).scroll(rune::ScrollSpec { stick_bottom: false }).role("log").label(title).children(lines);
        return Some(col().px(12.0).py(crate::theme::step::S2H).gap(crate::theme::step::S1H).child(text(title).font(ty::LABEL_STRONG).color(c.ink)).child(well));
    }
    let title = form.dialog.map(|d| d.report).filter(|title| !title.is_empty())?;
    let shown = shown_messages(form);
    let shown_count = if form.messages.is_empty() { shown.len().max(IDLE_ROWS) } else { shown.len() };
    let lines: Vec<El> = if form.messages.is_empty() {
        vec![text(form.dialog.map_or("", |d| d.idle)).font(ty::LABEL).color(c.ink_muted).wrap().w_full()]
    } else {
        shown
            .into_iter()
            .map(|(severity, message)| {
                let excluded = form.checker.as_ref().is_some_and(|checker| checker.excluded.contains(message));
                let color = match severity.as_str() {
                    _ if excluded => c.ink_muted,
                    "error" => c.error,
                    "warning" => c.warning,
                    _ => c.ink,
                };
                let line = text(message.clone()).font(ty::LABEL).color(color).wrap().w_full();
                let descriptions = form.checker.as_ref().and_then(|checker| checker.descriptions.iter().find(|(shown, _)| shown == message)).map(|(_, lines)| lines.as_slice()).unwrap_or_default();
                let chosen = form.checker.as_ref().is_some_and(|checker| checker.selected.as_ref() == Some(message));
                let line = col().w_full().child(line).children(descriptions.iter().map(|description| text(description.clone()).font(ty::LABEL).color(c.ink_muted).wrap().w_full().pl(16.0)));
                match form.targets.iter().find(|(shown, _, _)| shown == message) {
                    Some((_, at, items)) => {
                        let (at, items, chosen_message) = (*at, items.clone(), message.clone());
                        row().key(format!("marker-{message}"))
                            .w_full()
                            .fill(if chosen { c.accent_wash } else { Color::TRANSPARENT })
                            .hover(c.hover).press(c.pressed)
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .role("button")
                            .label(message.clone())
                            .child(line)
                            .on_press(move |s: &mut State| {
                                if let Some(checker) = s.palette.form.as_mut().and_then(|form| form.checker.as_deref_mut()) {
                                    checker.selected = Some(chosen_message.clone());
                                }
                                s.go_to_marker(at, &items);
                            })
                    }
                    None => line,
                }
            })
            .collect()
    };
    let well = col().key("arg-messages").w_full().px(crate::theme::step::S2H).py(WELL_PAD).gap(WELL_GAP).fill(c.well).radius(radius::ROW).border(0.5, c.edge).scroll(rune::ScrollSpec { stick_bottom: false }).role("log").label(title).children(lines);
    let well = well.h(well_height(shown_count, room));
    let summary = form.summary.as_ref().map(|line| text(line.clone()).key("report-summary").font(ty::LABEL_STRONG).color(c.ink).wrap().w_full());
    let head = row().gap(crate::theme::step::S1H).items_center().child(text(title).font(ty::LABEL_STRONG).color(c.ink)).child(spacer()).children(form.pool.is_empty().then(|| row().gap(crate::theme::step::S1H).children(filters(form).iter().enumerate().map(|(index, (name, _))| filter_chip(form, index, name, c)))));
    Some(col().px(12.0).pt(8.0).pb(crate::theme::step::S2H).gap(crate::theme::step::S1H).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(head).children(summary).child(well))
}

pub(super) fn summary_line(command: &str, output: &serde_json::Value, dry_run: bool) -> Option<String> {
    let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    match command {
        "schematic.annotate" | "annotation.clear" => {
            let changed = output["changed"].as_u64()? as usize;
            let (already, done) = if command == "annotation.clear" { ("no symbol had a reference to clear", "cleared") } else { ("every symbol already has its reference", "annotated") };
            Some(if changed == 0 { format!("Nothing changed: {already}.") } else { format!("{} {done}.", plural(changed, "symbol", "symbols")) })
        }
        "board.update_from_schematic" => {
            let rows = output["report"].as_array()?;
            let count = |severity: &str| rows.iter().filter(|row| row["severity"] == severity && !row["message"].as_str().unwrap_or_default().is_empty()).count();
            let (actions, warnings, errors) = (count("action"), count("warning"), count("error"));
            let mut line = match (actions, dry_run) {
                (0, _) => "Nothing changed: the board already matches the schematic.".to_owned(),
                (n, true) => format!("Dry run: {} would be made.", plural(n, "change", "changes")),
                (n, false) => format!("{} made.", plural(n, "change", "changes")),
            };
            for (n, one, many) in [(warnings, "warning", "warnings"), (errors, "error", "errors")] {
                if n > 0 {
                    line.push_str(&format!(" {} {}.", plural(n, one, many), if n == 1 { "needs a look" } else { "need a look" }));
                }
            }
            Some(line)
        }
        _ => None,
    }
}

const IDLE_ROWS: usize = 6;

fn well_height(count: usize, room: f32) -> f32 {
    let fits = ((room * WELL_SHARE - 2.0 * WELL_PAD + WELL_GAP) / (WELL_ROW + WELL_GAP)) as usize;
    let rows = count.clamp(WELL_ROWS as usize, fits.max(WELL_ROWS as usize)) as f32;
    WELL_PAD * 2.0 + rows * WELL_ROW + (rows - 1.0) * WELL_GAP
}

const FILTERS: [(&str, &str); 5] = [("All", ""), ("Errors", "error"), ("Warnings", "warning"), ("Actions", "action"), ("Infos", "info")];
const CHECKER_FILTERS: [(&str, &str); 4] = [("All", ""), ("Errors", "error"), ("Warnings", "warning"), ("Exclusions", "exclusion")];

fn filters(form: &Form) -> &'static [(&'static str, &'static str)] {
    if form.checker.is_some() { &CHECKER_FILTERS } else { &FILTERS }
}

fn severity_rank(severity: &str) -> usize {
    FILTERS.iter().position(|(_, kind)| *kind == severity).unwrap_or(FILTERS.len())
}

fn in_filter(form: &Form, kind: &str, severity: &str, message: &str) -> bool {
    match &form.checker {
        Some(checker) => {
            let excluded = checker.excluded.iter().any(|shown| shown == message);
            match kind {
                "" => true,
                "exclusion" => excluded,
                _ => !excluded && severity == kind,
            }
        }
        None => kind.is_empty() || severity == kind,
    }
}

pub(in crate::shell) fn shown_messages(form: &Form) -> Vec<&(String, String)> {
    let kind = filters(form)[form.filter].1;
    let mut shown: Vec<&(String, String)> = form.messages.iter().filter(|(severity, message)| in_filter(form, kind, severity, message)).collect();
    shown.sort_by_key(|(severity, _)| severity_rank(severity));
    shown
}

fn filter_chip(form: &Form, index: usize, name: &'static str, c: &Colors) -> El {
    let kind = filters(form)[index].1;
    let count = form.messages.iter().filter(|(severity, message)| in_filter(form, kind, severity, message)).count();
    let on = form.filter == index;
    let label = format!("{name} {count}");
    row().key(format!("report-filter-{index}"))
        .h(24.0)
        .px(crate::theme::step::S2H)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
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

pub(super) fn report_line(form: &Form) -> String {
    let problems = form.messages.iter().any(|(severity, _)| severity == "error" || severity == "warning");
    if form.changed == Some(0) && !problems && !form.messages.is_empty() {
        return crate::shell::words::NOTHING_CHANGED.to_owned();
    }
    counts(&form.messages)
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
const WELL_ROW: f32 = 16.0;
const WELL_SHARE: f32 = 0.3;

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

#[cfg(test)]
mod summary_tests {
    use serde_json::json;

    use super::summary_line;

    #[test]
    fn annotate_says_what_changed_or_that_nothing_did() {
        assert_eq!(summary_line("schematic.annotate", &json!({ "changed": 0 }), false).as_deref(), Some("Nothing changed: every symbol already has its reference."));
        assert_eq!(summary_line("schematic.annotate", &json!({ "changed": 1 }), false).as_deref(), Some("1 symbol annotated."));
        assert_eq!(summary_line("schematic.annotate", &json!({ "changed": 12 }), false).as_deref(), Some("12 symbols annotated."));
        assert_eq!(summary_line("annotation.clear", &json!({ "changed": 3 }), false).as_deref(), Some("3 symbols cleared."));
        assert_eq!(summary_line("annotation.clear", &json!({ "changed": 0 }), false).as_deref(), Some("Nothing changed: no symbol had a reference to clear."));
    }

    #[test]
    fn update_pcb_counts_actions_and_names_the_warnings() {
        let report = |rows: &[(&str, &str)]| json!({ "report": rows.iter().map(|(severity, message)| json!({ "severity": severity, "message": message })).collect::<Vec<_>>() });
        assert_eq!(summary_line("board.update_from_schematic", &report(&[("info", "Reading netlist")]), false).as_deref(), Some("Nothing changed: the board already matches the schematic."));
        assert_eq!(summary_line("board.update_from_schematic", &report(&[("action", "Add R1"), ("action", "Add R2")]), false).as_deref(), Some("2 changes made."));
        assert_eq!(summary_line("board.update_from_schematic", &report(&[("action", "Add R1")]), true).as_deref(), Some("Dry run: 1 change would be made."));
        assert_eq!(summary_line("board.update_from_schematic", &report(&[("action", "Add R1"), ("warning", "No footprint")]), false).as_deref(), Some("1 change made. 1 warning needs a look."));
        assert_eq!(summary_line("board.update_from_schematic", &report(&[("error", "a"), ("error", "b")]), false).as_deref(), Some("Nothing changed: the board already matches the schematic. 2 errors need a look."));
    }

    #[test]
    fn other_reports_get_no_summary() {
        assert_eq!(summary_line("board.run_drc", &json!({}), false), None);
    }
}
