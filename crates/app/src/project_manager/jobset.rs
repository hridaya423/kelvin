// Port of KiCad 10.0.8 kicad/dialogs/panel_jobset.cpp (PANEL_JOBSET): the jobs and the destinations of a jobset file, with Save Jobset and Generate All Destinations.

use std::path::{Path, PathBuf};

use kelvin_engine::jobs::jobset::{DestinationType, Jobset, JobsetJob};
use kelvin_engine::jobs::{Job, REGISTERED_TYPES};
use kelvin_engine::kiid::Kiid;
use rune::{Cursor, El, ScrollSpec, TextEdit, col, el, icon, row, spacer, text, text_input};
use serde_json::{Number, Value};
use rune_kit::glyphs;

use super::jobset_options::{self, Kind, chosen_layers, job_label, kind_of, label, parse_list, placement, shown, toggled_layers};
use super::new::button;
use super::{Pane, Prompt, jobs};
use crate::shell::State;
use crate::shell::chrome::face;
use crate::shell::palette::form::chip;
use crate::theme::{Colors, motion, radius, space, text as ty};

pub struct Editor {
    pub path: PathBuf,
    pub jobset: Jobset,
    saved: String,
    pub adding: bool,
    pub adding_destination: bool,
    pub error: Option<String>,
    selected: Option<usize>,
    options: Vec<OptionField>,
    pub log: Option<(String, usize)>,
}

struct OptionField {
    key: String,
    label: String,
    section: Option<&'static str>,
    description: bool,
    kind: Kind,
    value: Value,
    edit: TextEdit,
}

fn parse_like(original: &Value, text: &str) -> Result<Value, String> {
    match original {
        Value::Array(_) => parse_list(original, text),
        Value::String(_) => Ok(Value::String(text.to_owned())),
        Value::Number(number) if number.is_f64() => text.trim().parse::<f64>().ok().and_then(Number::from_f64).map(Value::Number).ok_or_else(|| "A number is needed.".to_owned()),
        Value::Number(_) => text.trim().parse::<i64>().map(Value::from).map_err(|_| "A whole number is needed.".to_owned()),
        _ => serde_json::from_str(text).map_err(|error| error.to_string()),
    }
}

impl Editor {
    pub fn dirty(&self) -> bool {
        self.jobset.to_text() != self.saved
    }
}

pub fn open(s: &mut State, path: &Path) {
    if let Some(editor) = s.manager.editor.as_ref() {
        if editor.path == path {
            s.manager.pane = Pane::Jobset;
            return;
        }
        if editor.dirty() {
            s.manager.prompt = Some(Prompt::UnsavedJobset { file: file_name(&editor.path), next: path.to_path_buf() });
            return;
        }
    }
    load(s, path);
}

pub fn create(s: &mut State, path: &Path) {
    if path.exists() && std::fs::remove_file(path).is_err() {
        s.toast("Jobset", format!("Cannot replace {}", file_name(path)), false);
        return;
    }
    match kelvin_engine::atomic_file::write(path.as_ref(), Jobset::new(Vec::new(), Vec::new()).to_text().as_bytes()) {
        Ok(()) => open(s, path),
        Err(error) => s.toast("Jobset", format!("Cannot create {}: {error}", file_name(path)), false),
    }
}

pub fn open_after_unsaved(s: &mut State, save_first: bool) {
    let Some(Prompt::UnsavedJobset { next, .. }) = s.manager.prompt.take() else { return };
    if save_first && !save(s) {
        s.manager.pane = Pane::Jobset;
        return;
    }
    load(s, &next);
}

fn load(s: &mut State, path: &Path) {
    let loaded = std::fs::read_to_string(path).map_err(|error| error.to_string()).and_then(|text| Jobset::parse(&text).map(|jobset| (text, jobset)).map_err(|error| error.to_string()));
    match loaded {
        Ok((_, jobset)) => {
            let saved = jobset.to_text();
            s.manager.editor = Some(Box::new(Editor { path: path.to_path_buf(), jobset, saved, adding: false, adding_destination: false, error: None, selected: None, options: Vec::new(), log: None }));
            s.manager.pane = Pane::Jobset;
        }
        Err(error) => s.toast("Jobset", format!("Cannot open {}: {error}", file_name(path)), false),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn edit(s: &mut State, change: impl FnOnce(&mut Editor)) {
    if let Some(editor) = s.manager.editor.as_mut() {
        editor.error = None;
        change(editor);
    }
}

pub fn save(s: &mut State) -> bool {
    let Some(editor) = s.manager.editor.as_mut() else { return false };
    let text = editor.jobset.to_text();
    match kelvin_engine::atomic_file::write(&editor.path, text.as_bytes()) {
        Ok(()) => {
            editor.saved = text;
            editor.error = None;
            true
        }
        Err(error) => {
            editor.error = Some(format!("Cannot write {}: {error}", file_name(&editor.path)));
            false
        }
    }
}

pub(crate) fn add(s: &mut State, job_type: &'static str) {
    edit(s, |editor| {
        if let Some(job) = Job::create(job_type) {
            editor.jobset.jobs.push(JobsetJob { id: Kiid::random().to_string(), job_type: job_type.to_owned(), description: String::new(), job });
        }
        editor.adding = false;
    });
}

pub(crate) fn store_destination(s: &mut State, index: Option<usize>, destination: kelvin_engine::jobs::jobset::JobsetDestination) {
    edit(s, |editor| {
        editor.adding_destination = false;
        match index.filter(|at| *at < editor.jobset.destinations.len()) {
            Some(at) => editor.jobset.destinations[at] = destination,
            None => editor.jobset.destinations.push(destination),
        }
    });
}

pub(crate) fn remove_destination(s: &mut State, index: usize) {
    edit(s, |editor| {
        if index < editor.jobset.destinations.len() {
            editor.jobset.destinations.remove(index);
        }
    });
}

pub(crate) fn refresh_options(s: &mut State, index: usize) {
    if let Some(editor) = s.manager.editor.as_mut() {
        editor.selected = None;
        editor.options.clear();
    }
    select(s, index);
}

pub(crate) fn select(s: &mut State, index: usize) {
    edit(s, |editor| {
        if editor.selected == Some(index) {
            editor.selected = None;
            editor.options.clear();
            return;
        }
        let Some(entry) = editor.jobset.jobs.get(index) else { return };
        let mut options = vec![OptionField { key: "description".to_owned(), label: label("description"), section: None, description: true, kind: Kind::Text, value: Value::String(entry.description.clone()), edit: TextEdit::new(&entry.description) }];
        if let Value::Object(settings) = entry.job.to_settings() {
            options.extend(settings.into_iter().filter(|(key, _)| key != "description").map(|(key, value)| OptionField {
                kind: kind_of(&entry.job, &entry.job_type, &key, &value),
                edit: TextEdit::new(&shown(&value)),
                section: placement(&entry.job_type, &key).map(|(title, _)| title),
                label: job_label(&entry.job_type, &key),
                key,
                description: false,
                value,
            }));
            options[1..].sort_by_key(|field| match field.section {
                Some(_) => placement(&entry.job_type, &field.key).map_or(usize::MAX, |(_, rank)| rank),
                None => usize::from(!matches!(field.kind, Kind::Layers(_))),
            });
        }
        editor.selected = Some(index);
        editor.options = options;
    });
}

fn change(s: &mut State, k: usize, toggled: bool) {
    edit(s, |editor| {
        let Some(field) = editor.options.get(k) else { return };
        let value = if toggled { Ok(Value::Bool(!field.value.as_bool().unwrap_or(false))) } else { parse_like(&field.value, &field.edit.text) };
        match value {
            Ok(value) => commit(editor, k, value),
            Err(message) => editor.error = Some(format!("{}: {message}", field.label)),
        }
    });
}

fn pick(s: &mut State, k: usize, value: Value) {
    edit(s, |editor| commit(editor, k, value));
}

fn toggle_layer(s: &mut State, k: usize, name: &str) {
    edit(s, |editor| {
        let Some(field) = editor.options.get(k) else { return };
        let value = toggled_layers(&field.value, name);
        commit(editor, k, value);
    });
}

fn commit(editor: &mut Editor, k: usize, value: Value) {
    let (Some(index), Some(field)) = (editor.selected, editor.options.get_mut(k)) else { return };
    field.value = value.clone();
    if !matches!(field.kind, Kind::Text | Kind::List) {
        field.edit = TextEdit::new(&shown(&value));
    }
    let Some(entry) = editor.jobset.jobs.get_mut(index) else { return };
    if field.description {
        entry.description = shown(&value);
        return;
    }
    let Value::Object(mut settings) = entry.job.to_settings() else { return };
    settings.insert(field.key.clone(), value);
    if let Err(error) = entry.job.read_params(&Value::Object(settings)) {
        editor.error = Some(error.to_string());
    }
}

#[cfg(test)]
pub(crate) fn type_option(s: &mut State, key: &str, value: &str) {
    let Some(k) = s.manager.editor.as_ref().and_then(|editor| editor.options.iter().position(|field| field.key == key)) else { return };
    if let Some(editor) = s.manager.editor.as_mut() {
        editor.options[k].edit = TextEdit::new(value);
    }
    change(s, k, false);
}

fn option_index(s: &State, key: &str) -> Option<usize> {
    s.manager.editor.as_ref()?.options.iter().position(|field| field.key == key)
}

#[cfg(test)]
pub(crate) fn option_shape(s: &State, key: &str) -> Option<(String, &'static str, Vec<String>)> {
    let field = &s.manager.editor.as_ref()?.options[option_index(s, key)?];
    let (kind, names) = match &field.kind {
        Kind::Text => ("text", Vec::new()),
        Kind::Toggle => ("toggle", Vec::new()),
        Kind::Fixed => ("fixed", Vec::new()),
        Kind::List => ("list", Vec::new()),
        Kind::Choice(choices) => ("choice", choices.iter().map(|(_, name)| name.clone()).collect()),
        Kind::Layers(names) => ("layers", names.clone()),
    };
    Some((field.label.clone(), kind, names))
}

#[cfg(test)]
pub(crate) fn option_order(s: &State) -> Vec<(String, Option<&'static str>)> {
    s.manager.editor.as_ref().map(|editor| editor.options.iter().map(|field| (field.key.clone(), field.section)).collect()).unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn pick_option(s: &mut State, key: &str, value: Value) {
    if let Some(k) = option_index(s, key) {
        pick(s, k, value);
    }
}

pub(crate) fn toggle_option_layer(s: &mut State, key: &str, name: &str) {
    if let Some(k) = option_index(s, key) {
        toggle_layer(s, k, name);
    }
}

#[cfg(test)]
pub(crate) fn job_setting(s: &State, job: usize, key: &str) -> Value {
    s.manager.editor.as_ref().expect("open").jobset.jobs[job].job.to_settings()[key].clone()
}

pub(crate) fn remove(s: &mut State, index: usize) {
    edit(s, |editor| {
        editor.selected = None;
        editor.options.clear();
        let id = editor.jobset.jobs.remove(index).id;
        for destination in &mut editor.jobset.destinations {
            destination.only.retain(|only| *only != id);
        }
    });
}

pub(crate) fn shift(s: &mut State, index: usize, by: isize) {
    edit(s, |editor| {
        let to = index.saturating_add_signed(by);
        if to < editor.jobset.jobs.len() {
            editor.jobset.jobs.swap(index, to);
            editor.selected = None;
            editor.options.clear();
        }
    });
}

fn run(s: &mut State, destination: Option<String>) {
    if s.manager.editor.as_ref().is_some_and(|editor| editor.dirty()) && !save(s) {
        return;
    }
    let Some(path) = s.manager.editor.as_ref().map(|editor| editor.path.clone()) else { return };
    jobs::start(s, &path, destination.as_deref());
}

fn icon_button(key: String, glyph: &'static rune::Icon, help: &str, enabled: bool, c: &Colors) -> El {
    el().key(key)
        .size(space::CONTROL - 8.0, space::CONTROL - 8.0)
        .center()
        .radius(radius::ROW)
        .hover(c.hover)
        .press(c.pressed)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(help.to_owned())
        .help(help.to_owned())
        .motion(motion::FAST)
        .child(icon(glyph, 14.0).color(if enabled { c.ink_muted } else { c.rule }))
}

fn layer_checklist(k: usize, names: &[String], on: &[kelvin_engine::pcb::layer::PcbLayerId], label: &str, c: &Colors) -> El {
    let (copper, technical): (Vec<&String>, Vec<&String>) = names.iter().partition(|name| name.ends_with(".Cu"));
    let column = |names: Vec<&String>| {
        col().gap(1.0).shrink().min_w(0.0).children(
            names
                .into_iter()
                .map(|name| {
                    let chosen = kelvin_engine::pcb::layer::PcbLayerId::name_to_layer(name).is_some_and(|layer| on.contains(&layer));
                    let pressed = name.clone();
                    let mark = el().size(16.0, 16.0).center().radius(radius::KEYCAP).border(1.0, if chosen { c.accent } else { c.edge }).fill(if chosen { c.accent } else { rune::Color::TRANSPARENT }).motion(motion::FAST);
                    row().key(format!("jobset-option-{k}-{name}"))
                        .h(space::ROW_H - 4.0)
                        .px(6.0)
                        .gap(8.0)
                        .items_center()
                        .radius(radius::ROW)
                        .hover(c.hover).press(c.pressed)
                        .cursor(Cursor::Pointer)
                        .role("checkbox")
                        .label(name.clone())
                        .on_press(move |s: &mut State| toggle_layer(s, k, &pressed))
                        .child(mark.children(chosen.then(|| icon(&glyphs::CHECK_SMALL, 12.0).color(c.accent_ink))))
                        .child(text(name.clone()).font(ty::LABEL).color(c.ink))
                })
                .collect::<Vec<El>>(),
        )
    };
    row().role("group").label(label.to_owned()).gap(28.0).items_start().grow(1.0).shrink().min_w(0.0).px(6.0).py(6.0).radius(radius::ROW).fill(c.well).border(0.5, c.edge).child(column(copper)).child(column(technical))
}

fn option_row(k: usize, field: &OptionField, t: &crate::theme::Theme) -> El {
    let c = &t.c;
    let label = field.label.clone();
    let chips = |children: Vec<El>| row().role("radiogroup").label(label.clone()).flex_wrap().gap(6.0).grow(1.0).shrink().min_w(0.0).children(children);
    let input = match &field.kind {
        Kind::Toggle => {
            let on = field.value.as_bool().unwrap_or(false);
            button(&format!("jobset-option-{k}"), if on { "On" } else { "Off" }, on, &t.kit).on_press(move |s: &mut State| change(s, k, true))
        }
        Kind::Choice(choices) => chips(
            choices
                .iter()
                .enumerate()
                .map(|(at, (value, name))| {
                    let pressed = value.clone();
                    chip(format!("jobset-option-{k}-{at}"), name.clone(), *value == field.value, c).on_press(move |s: &mut State| pick(s, k, pressed.clone()))
                })
                .collect(),
        ),
        Kind::Layers(names) => layer_checklist(k, names, &chosen_layers(&field.value), &field.label, c),
        Kind::Fixed => text(jobset_options::choice_label(&field.value)).font(ty::LABEL).color(c.ink).grow(1.0),
        Kind::Text | Kind::List => row().h(space::CONTROL).px(10.0).items_center().grow(1.0).shrink().min_w(0.0).radius(radius::ROW).fill(c.well).border(0.5, c.edge).child(
            text_input(&field.edit, ty::BODY).color(c.ink)
                .key(format!("jobset-option-{k}"))
                .label(label.clone())
                .single_line()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .caret(c.accent, c.accent_wash)
                .on_edit(move |s: &mut State| &mut s.manager.editor.as_mut().expect("an option field belongs to the open jobset").options[k].edit)
                .on_input_change(move |s: &mut State, _| change(s, k, false)),
        ),
    };
    row().min_h(space::CONTROL + 4.0).py(2.0).gap(10.0).items_start().child(text(label).font(ty::LABEL).color(c.ink_muted).wrap().w(260.0).pt(6.0)).child(input)
}

fn job_row(i: usize, entry: &JobsetJob, last: bool, selected: bool, c: &Colors) -> El {
    let description = if entry.description.is_empty() { entry.job.default_description() } else { entry.description.clone() };
    row().key(format!("jobset-job-{i}"))
        .h(space::ROW_H + 8.0)
        .px(space::ROW_PAD)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .hover(c.hover).press(c.pressed)
        .fill(if selected { c.active } else { rune::Color::TRANSPARENT })
        .cursor(Cursor::Pointer)
        .role("listitem")
        .label(description.clone())
        .on_press(move |s: &mut State| select(s, i))
        .child(text(format!("{}", i + 1)).font(ty::FIGURE).color(c.ink_muted).w(20.0))
        .child(col().shrink().child(text(description).font(ty::LABEL_STRONG).color(c.ink).truncate()).child(text(entry.job_type.clone()).font(ty::MICRO).color(c.ink_muted).truncate()))
        .child(spacer())
        .child(icon_button(format!("jobset-up-{i}"), &glyphs::CHEVRON_UP, "Move up", i > 0, c).on_press(move |s: &mut State| shift(s, i, -1)))
        .child(icon_button(format!("jobset-down-{i}"), &glyphs::CHEVRON_DOWN, "Move down", !last, c).on_press(move |s: &mut State| shift(s, i, 1)))
        .child(icon_button(format!("jobset-remove-{i}"), &glyphs::CLOSE, "Remove the job", true, c).on_press(move |s: &mut State| remove(s, i)))
}

fn type_row(job_type: &'static str, c: &Colors) -> El {
    let description = Job::create(job_type).map(|job| job.default_description()).unwrap_or_default();
    row().key(format!("jobset-type-{job_type}"))
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .hover(c.hover)
        .press(c.pressed)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(description.clone())
        .on_press(move |s: &mut State| add(s, job_type))
        .child(text(description).font(ty::LABEL).color(c.ink))
        .child(spacer())
        .child(text(job_type).font(ty::MICRO).color(c.ink_muted))
}

fn section(title: &str, count: usize, c: &Colors) -> El {
    row().h(space::ROW_H).px(space::ROW_PAD).gap(8.0).items_center().child(text(title.to_owned()).font(ty::LABEL_STRONG).color(c.ink)).child(text(count.to_string()).font(ty::FIGURE).color(c.ink_muted))
}

fn source_of(job_type: &str) -> &'static str {
    if job_type.starts_with("pcb_") {
        "PCB"
    } else if job_type.starts_with("sch_") {
        "SCH"
    } else {
        ""
    }
}

pub(crate) fn toggle_log(s: &mut State, destination: &str) {
    edit(s, |editor| editor.log = if editor.log.as_ref().is_some_and(|(open, _)| open == destination) { None } else { Some((destination.to_owned(), 0)) });
}

pub(crate) fn select_log_job(s: &mut State, index: usize) {
    edit(s, |editor| {
        if let Some((_, job)) = editor.log.as_mut() {
            *job = index;
        }
    });
}

fn log_panel(s: &State, editor: &Editor, destination: &kelvin_engine::jobs::jobset::JobsetDestination, selected: usize, c: &Colors) -> Option<El> {
    let log = s.manager.run_logs.iter().find(|(path, kept)| *path == editor.path && kept.id == destination.id).map(|(_, kept)| kept)?;
    let jobs = editor.jobset.jobs_for_destination(destination);
    let name = if destination.description.is_empty() { destination.output_path.clone() } else { destination.description.clone() };
    let rows = jobs.iter().enumerate().map(|(k, job)| {
        let result = log.jobs.iter().find(|entry| entry.id == job.id);
        let glyph = match result {
            Some(entry) if entry.success => Some((&glyphs::CHECK, c.accent)),
            Some(_) => Some((&glyphs::CLOSE, c.error)),
            None => None,
        };
        let description = if job.description.is_empty() { job.job.default_description() } else { job.description.clone() };
        row().key(format!("jobset-log-job-{k}"))
            .h(space::ROW_H)
            .px(space::ROW_PAD)
            .gap(10.0)
            .items_center()
            .radius(radius::ROW)
            .hover(c.hover).press(c.pressed)
            .fill(if k == selected { c.active } else { rune::Color::TRANSPARENT })
            .cursor(Cursor::Pointer)
            .role("listitem")
            .label(description.clone())
            .on_press(move |s: &mut State| select_log_job(s, k))
            .child(el().w(16.0).children(glyph.map(|(glyph, color)| icon(glyph, 14.0).color(color))))
            .child(text(format!("{}", k + 1)).font(ty::FIGURE).color(c.ink_muted).w(20.0))
            .child(text(description).font(ty::LABEL).color(c.ink).truncate())
            .child(spacer())
            .child(text(source_of(&job.job_type)).font(ty::MICRO).color(c.ink_muted))
    });
    let messages = jobs.get(selected).and_then(|job| log.jobs.iter().find(|entry| entry.id == job.id)).map(|entry| entry.messages.as_str()).filter(|messages| !messages.is_empty()).unwrap_or("No output messages");
    Some(
        col().key("jobset-log")
            .px(space::ROW_PAD)
            .pt(8.0)
            .pb(8.0)
            .gap(4.0)
            .child(text(format!("Destination: {name}")).font(ty::LABEL_STRONG).color(c.ink))
            .children(rows)
            .child(col().key("jobset-log-messages").padding(8.0).radius(radius::ROW).fill(c.well).border(0.5, c.edge).h(120.0).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0).child(text(messages.to_owned()).font(ty::MONO).color(c.ink).wrap())),
    )
}

fn destination_row(i: usize, jobset: &Jobset, logged: bool, t: &crate::theme::Theme) -> El {
    let c = &t.c;
    let destination = &jobset.destinations[i];
    let count = jobset.jobs_for_destination(destination).len();
    let kind = match destination.destination_type {
        kelvin_engine::jobs::jobset::DestinationType::Folder => "Folder",
        kelvin_engine::jobs::jobset::DestinationType::Archive => "Archive",
    };
    let id = destination.id.clone();
    let name = if destination.description.is_empty() { destination.output_path.clone() } else { destination.description.clone() };
    row().key(format!("jobset-destination-{i}"))
        .h(space::ROW_H + 8.0)
        .px(space::ROW_PAD)
        .gap(10.0)
        .items_center()
        .child(col().shrink().child(text(name).font(ty::LABEL_STRONG).color(c.ink).truncate()).child(text(format!("{kind}: {} ({} {})", destination.output_path, count, if count == 1 { "job" } else { "jobs" })).font(ty::MICRO).color(c.ink_muted).truncate()))
        .child(spacer())
        .children(logged.then(|| button(&format!("jobset-destination-log-{i}"), "Log", false, &t.kit).on_press({
            let id = id.clone();
            move |s: &mut State| toggle_log(s, &id)
        })))
        .child(icon_button(format!("jobset-destination-edit-{i}"), &glyphs::FILE_CODE, "Edit the destination", true, c).on_press(move |s: &mut State| s.destination_edit(i)))
        .child(icon_button(format!("jobset-destination-remove-{i}"), &glyphs::CLOSE, "Remove the destination", true, c).on_press(move |s: &mut State| remove_destination(s, i)))
        .child(button(&format!("jobset-generate-{i}"), "Generate", false, &t.kit).on_press(move |s: &mut State| run(s, Some(id.clone()))))
}

pub fn view(s: &State, editor: &Editor, height: f32) -> El {
    let c = &s.theme.c;
    let busy = s.manager.jobs_running();
    let dirty = editor.dirty();
    let header = row()
        .h(space::CONTROL + 8.0)
        .pl(16.0)
        .pr(8.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(button("jobset-back", "Files", false, &s.theme.kit).on_press(|s: &mut State| s.manager.pane = Pane::Files))
        .child(col().shrink().child(text(file_name(&editor.path)).font(ty::BODY_STRONG).color(c.ink).truncate()).child(text(if dirty { "Unsaved changes".to_owned() } else { editor.path.parent().map(|p| p.display().to_string()).unwrap_or_default() }).font(ty::MICRO).color(if dirty { c.warning } else { c.ink_muted }).truncate()))
        .child(spacer())
        .child(button("jobset-add", "Add job", false, &s.theme.kit).on_press(|s: &mut State| edit(s, |editor| editor.adding = !editor.adding)))
        .child(button("jobset-save", "Save", false, &s.theme.kit).on_press(|s: &mut State| {
            save(s);
        }))
        .child(button("jobset-run", if busy { "Running\u{2026}" } else { "Run all" }, true, &s.theme.kit).on_press(|s: &mut State| run(s, None)));
    let count = editor.jobset.jobs.len();
    let jobs = editor.jobset.jobs.iter().enumerate().flat_map(|(i, entry)| {
        let selected = editor.selected == Some(i);
        let render = selected.then(|| match entry.job_type.as_str() {
            "pcb_render" => Some("Render options…"),
            "special_copyfiles" | "special_execute" | "pcb_drc" | "sch_erc" | "pcb_export_stats" => Some("Job settings…"),
            _ => None,
        });
        let job_type = entry.job_type.clone();
        let render = render.flatten().map(|label| row().h(space::CONTROL + 4.0).items_center().child(button("jobset-job-dialog", label, false, &s.theme.kit).on_press(move |s: &mut State| match job_type.as_str() {
            "pcb_render" => s.render_job_open(i),
            "special_copyfiles" | "special_execute" => s.job_settings_open(i),
            _ => s.check_job_open(i),
        })));
        let options = selected.then(|| {
            let mut section = None;
            let rows: Vec<El> = editor
                .options
                .iter()
                .enumerate()
                .flat_map(|(k, field)| {
                    let heading = field.section.filter(|title| !title.is_empty() && section != Some(*title)).map(|title| text(title).font(ty::LABEL_STRONG).color(c.ink).pt(12.0).pb(4.0));
                    section = field.section;
                    heading.into_iter().chain(std::iter::once(option_row(k, field, &s.theme)))
                })
                .collect();
            col().key("jobset-options").pl(40.0).pr(8.0).pb(8.0).gap(2.0).children(render).children(rows)
        });
        std::iter::once(job_row(i, entry, i + 1 == count, selected, c)).chain(options)
    });
    let empty = (count == 0).then(|| col().px(space::ROW_PAD).py(8.0).child(text("This jobset has no job. Press Add job to choose one.").font(ty::LABEL).color(c.ink_muted)));
    let types = editor.adding.then(|| col().key("jobset-types").px(4.0).py(4.0).gap(1.0).radius(radius::ROW).fill(c.well).border(0.5, c.edge).children(REGISTERED_TYPES.iter().map(|job_type| type_row(job_type, c))));
    let destinations = (0..editor.jobset.destinations.len()).flat_map(|i| {
        let destination = &editor.jobset.destinations[i];
        let logged = s.manager.run_logs.iter().any(|(path, kept)| *path == editor.path && kept.id == destination.id);
        let panel = editor.log.as_ref().filter(|(open, _)| *open == destination.id).and_then(|(_, selected)| log_panel(s, editor, destination, *selected, c));
        std::iter::once(destination_row(i, &editor.jobset, logged, &s.theme)).chain(panel)
    });
    let destination_types = editor.adding_destination.then(|| {
        col().key("jobset-destination-types").px(4.0).py(4.0).gap(1.0).radius(radius::ROW).fill(c.well).border(0.5, c.edge).children([DestinationType::Folder, DestinationType::Archive].map(|kind| {
            let name = crate::destination_dialog::default_description(kind);
            row().key(format!("jobset-destination-type-{name}")).h(space::ROW_H).px(space::ROW_PAD).items_center().radius(radius::ROW).hover(c.hover).press(c.pressed).cursor(Cursor::Pointer).role("button").label(name).on_press(move |s: &mut State| s.destination_new(kind)).child(text(name).font(ty::LABEL).color(c.ink))
        }))
    });
    let no_destination = editor.jobset.destinations.is_empty().then(|| col().px(space::ROW_PAD).py(8.0).child(text("No destination: the jobs run, and write where each job says.").font(ty::LABEL).color(c.ink_muted)));
    let error = editor.error.clone().map(|error| text(error).font(ty::LABEL).color(c.error).wrap());
    let body = col()
        .key("jobset-body")
        .padding(8.0)
        .gap(2.0)
        .scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0)
        .grow(1.0)
        .child(section("Jobs", count, c))
        .children(empty)
        .children(jobs)
        .children(types)
        .child(el().h(12.0))
        .child(row().items_center().child(section("Destinations", editor.jobset.destinations.len(), c)).child(spacer()).child(button("jobset-add-destination", "Add destination", false, &s.theme.kit).on_press(|s: &mut State| edit(s, |editor| editor.adding_destination = !editor.adding_destination))))
        .children(destination_types)
        .children(no_destination)
        .children(destinations)
        .children(error);
    face(col(), "pane-jobset").key("pane-jobset").h(height).child(header).child(body)
}

pub fn scene(s: &mut State) {
    use kelvin_engine::jobs::jobset::{DestinationType, JobsetDestination};
    let scene_dir = crate::shell::scene_dir::SceneDir::new("jobset");
    let path = scene_dir.path().join("release.kicad_jobset");
    let jobs: Vec<JobsetJob> = ["pcb_drc", "pcb_export_gerbers", "pcb_export_drill", "pcb_export_pos", "sch_export_bom"]
        .into_iter()
        .filter_map(|job_type| Some(JobsetJob { id: Kiid::random().to_string(), job_type: job_type.to_owned(), description: String::new(), job: Job::create(job_type)? }))
        .collect();
    let only = jobs.iter().filter(|entry| entry.job_type != "pcb_drc").map(|entry| entry.id.clone()).collect();
    let destinations = vec![JobsetDestination { id: Kiid::random().to_string(), destination_type: DestinationType::Folder, description: "Fab package".to_owned(), only, output_path: "fab".to_owned() }];
    let _ = std::fs::write(&path, Jobset::new(jobs, destinations).to_text());
    s.manager.editor = None;
    open(s, &path);
    s.manager.scene_dir = Some(scene_dir);
    select(s, 1);
}

pub fn scene_job(s: &mut State, index: usize) {
    scene(s);
    select(s, index);
}

pub fn scene_log(s: &mut State) {
    use kelvin_cli::cli::jobset_run::{DestinationRunLog, JobRunLog};
    scene(s);
    let Some(editor) = s.manager.editor.as_ref() else { return };
    let destination = editor.jobset.destinations[0].clone();
    let path = editor.path.clone();
    let results = [(true, ""), (true, "Wrote 3 drill files."), (false, "Cannot open the board file for the footprint positions."), (true, "")];
    let jobs = editor.jobset.jobs_for_destination(&destination).iter().zip(results).map(|(job, (success, messages))| JobRunLog { id: job.id.clone(), success, messages: messages.to_owned() }).collect();
    s.manager.run_logs.push((path, DestinationRunLog { id: destination.id.clone(), jobs }));
    edit(s, |editor| {
        editor.selected = None;
        editor.options.clear();
    });
    toggle_log(s, &destination.id);
    select_log_job(s, 2);
}

pub fn scene_unsaved(s: &mut State) {
    scene(s);
    add(s, "pcb_drc");
    let other = s.manager.editor.as_ref().map(|editor| editor.path.with_file_name("assembly.kicad_jobset")).expect("the jobset is open");
    let _ = std::fs::write(&other, Jobset::new(Vec::new(), Vec::new()).to_text());
    open(s, &other);
}
