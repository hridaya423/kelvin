// Port of KiCad 10.0.8 kicad/dialogs/panel_jobset.cpp (PANEL_JOBSET): the jobs and the destinations of a jobset file, with Save Jobset and Generate All Destinations.

use std::path::{Path, PathBuf};

use kelvin_engine::jobs::jobset::{Jobset, JobsetJob};
use kelvin_engine::jobs::{Job, REGISTERED_TYPES};
use kelvin_engine::kiid::Kiid;
use rune::{Cursor, El, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::glyphs;

use super::new::button;
use super::{Pane, jobs};
use crate::shell::State;
use crate::shell::chrome::face;
use crate::theme::{Colors, motion, radius, space, text as ty};

pub struct Editor {
    pub path: PathBuf,
    pub jobset: Jobset,
    saved: String,
    pub adding: bool,
    pub error: Option<String>,
}

impl Editor {
    pub fn dirty(&self) -> bool {
        self.jobset.to_text() != self.saved
    }
}

pub fn open(s: &mut State, path: &Path) {
    let loaded = std::fs::read_to_string(path).map_err(|error| error.to_string()).and_then(|text| Jobset::parse(&text).map(|jobset| (text, jobset)).map_err(|error| error.to_string()));
    match loaded {
        Ok((_, jobset)) => {
            let saved = jobset.to_text();
            s.manager.editor = Some(Box::new(Editor { path: path.to_path_buf(), jobset, saved, adding: false, error: None }));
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
    match std::fs::write(&editor.path, &text) {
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

pub(crate) fn remove(s: &mut State, index: usize) {
    edit(s, |editor| {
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
        .press(c.active)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(help.to_owned())
        .help(help.to_owned())
        .motion(motion::FAST)
        .child(icon(glyph, 14.0).color(if enabled { c.ink_muted } else { c.rule }))
}

fn job_row(i: usize, entry: &JobsetJob, last: bool, c: &Colors) -> El {
    let description = if entry.description.is_empty() { entry.job.default_description() } else { entry.description.clone() };
    row().key(format!("jobset-job-{i}"))
        .h(space::ROW_H + 8.0)
        .px(space::ROW_PAD)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .hover(c.hover)
        .role("listitem")
        .label(description.clone())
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
        .press(c.active)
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

fn destination_row(i: usize, jobset: &Jobset, c: &Colors) -> El {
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
        .child(button(&format!("jobset-generate-{i}"), "Generate", false, c).on_press(move |s: &mut State| run(s, Some(id.clone()))))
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
        .child(button("jobset-back", "Files", false, c).on_press(|s: &mut State| s.manager.pane = Pane::Files))
        .child(col().shrink().child(text(file_name(&editor.path)).font(ty::BODY_STRONG).color(c.ink).truncate()).child(text(if dirty { "Unsaved changes".to_owned() } else { editor.path.parent().map(|p| p.display().to_string()).unwrap_or_default() }).font(ty::MICRO).color(if dirty { c.warning } else { c.ink_muted }).truncate()))
        .child(spacer())
        .child(button("jobset-add", "Add job", false, c).on_press(|s: &mut State| edit(s, |editor| editor.adding = !editor.adding)))
        .child(button("jobset-save", "Save", false, c).on_press(|s: &mut State| {
            save(s);
        }))
        .child(button("jobset-run", if busy { "Running\u{2026}" } else { "Run all" }, true, c).on_press(|s: &mut State| run(s, None)));
    let count = editor.jobset.jobs.len();
    let jobs = editor.jobset.jobs.iter().enumerate().map(|(i, entry)| job_row(i, entry, i + 1 == count, c));
    let empty = (count == 0).then(|| col().px(space::ROW_PAD).py(8.0).child(text("This jobset has no job. Press Add job to choose one.").font(ty::LABEL).color(c.ink_muted)));
    let types = editor.adding.then(|| col().key("jobset-types").px(4.0).py(4.0).gap(1.0).radius(radius::ROW).fill(c.well).border(0.5, c.edge).children(REGISTERED_TYPES.iter().map(|job_type| type_row(job_type, c))));
    let destinations = (0..editor.jobset.destinations.len()).map(|i| destination_row(i, &editor.jobset, c));
    let no_destination = editor.jobset.destinations.is_empty().then(|| col().px(space::ROW_PAD).py(8.0).child(text("No destination: the jobs run, and write where each job says.").font(ty::LABEL).color(c.ink_muted)));
    let error = editor.error.clone().map(|error| text(error).font(ty::LABEL).color(c.error).wrap());
    let body = col()
        .key("jobset-body")
        .padding(8.0)
        .gap(2.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .grow(1.0)
        .child(section("Jobs", count, c))
        .children(empty)
        .children(jobs)
        .children(types)
        .child(el().h(12.0))
        .child(section("Destinations", editor.jobset.destinations.len(), c))
        .children(no_destination)
        .children(destinations)
        .children(error);
    face(col(), "pane-jobset").key("pane-jobset").h(height).child(header).child(body)
}

pub fn scene(s: &mut State) {
    use kelvin_engine::jobs::jobset::{DestinationType, JobsetDestination};
    let directory = std::env::temp_dir().join("kelvin-jobset-scene");
    let _ = std::fs::create_dir_all(&directory);
    let path = directory.join("release.kicad_jobset");
    let jobs: Vec<JobsetJob> = ["pcb_drc", "pcb_export_gerbers", "pcb_export_drill", "pcb_export_pos", "sch_export_bom"]
        .into_iter()
        .filter_map(|job_type| Some(JobsetJob { id: Kiid::random().to_string(), job_type: job_type.to_owned(), description: String::new(), job: Job::create(job_type)? }))
        .collect();
    let only = jobs.iter().filter(|entry| entry.job_type != "pcb_drc").map(|entry| entry.id.clone()).collect();
    let destinations = vec![JobsetDestination { id: Kiid::random().to_string(), destination_type: DestinationType::Folder, description: "Fab package".to_owned(), only, output_path: "fab".to_owned() }];
    let _ = std::fs::write(&path, Jobset::new(jobs, destinations).to_text());
    open(s, &path);
}
