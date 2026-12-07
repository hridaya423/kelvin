use std::path::{Path, PathBuf};

use kelvin_engine::core::DocId;

use super::super::confirm::{self, Dialog, Icon, Reply};
use super::super::open::Opening;
use super::super::State;
use super::{opened_file, tabs};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedElsewhere {
    pub file: PathBuf,
    pub by: String,
}

fn canonical(dir: &Path, file: &Path) -> PathBuf {
    let file = if file.is_relative() { dir.join(file) } else { file.to_path_buf() };
    file.canonicalize().unwrap_or(file)
}

fn file_of(s: &State, doc: DocId) -> Option<PathBuf> {
    let design = s.engine.as_ref()?.design();
    match doc {
        DocId::Board => design.board.as_ref().map(|(file, _)| canonical(&design.dir, file)),
        DocId::Screen(index) => design.schematic.as_ref()?.screens.get(index).map(|loaded| canonical(&design.dir, &loaded.file)),
        _ => None,
    }
}

pub fn held(s: &State) -> Vec<PathBuf> {
    let Some(engine) = s.engine.as_ref() else { return Vec::new() };
    let design = engine.design();
    let screens = design.schematic.as_ref().map_or(0, |schematic| schematic.screens.len());
    (0..screens).map(DocId::Screen).chain(design.board.is_some().then_some(DocId::Board)).filter_map(|doc| file_of(s, doc)).collect()
}

pub fn unsaved(s: &State) -> Vec<PathBuf> {
    let Some(engine) = s.engine.as_ref() else { return Vec::new() };
    engine.modified().iter().filter_map(|&doc| file_of(s, doc)).collect()
}

pub fn written(s: &mut State, files: &[PathBuf]) {
    if s.workspace.tabs.len() < 2 {
        return;
    }
    let dir = s.engine.as_ref().map(|engine| engine.design().dir.clone()).unwrap_or_default();
    s.workspace.written.extend(files.iter().map(|file| canonical(&dir, file)));
}

fn name_of(file: &Path) -> String {
    file.file_name().map_or_else(|| file.display().to_string(), |name| name.to_string_lossy().into_owned())
}

pub(super) fn spread(s: &mut State) -> bool {
    let active = s.workspace.active;
    let mut writes: Vec<(usize, String, Vec<PathBuf>)> = Vec::new();
    if !s.workspace.written.is_empty() {
        writes.push((active, s.doc.project.clone(), std::mem::take(&mut s.workspace.written)));
    }
    for (index, tab) in s.workspace.tabs.iter_mut().enumerate() {
        if let Some(parked) = tab.parked.as_deref_mut().filter(|parked| !parked.workspace.written.is_empty()) {
            writes.push((index, parked.doc.project.clone(), std::mem::take(&mut parked.workspace.written)));
        }
    }
    if writes.is_empty() || s.workspace.tabs.len() < 2 {
        return false;
    }
    let holds: Vec<Vec<PathBuf>> = (0..s.workspace.tabs.len()).map(|index| held(s.workspace.tabs[index].parked.as_deref().unwrap_or(s))).collect();
    for (from, by, files) in writes {
        for (index, tab) in s.workspace.tabs.iter_mut().enumerate().filter(|(index, _)| *index != from) {
            for file in files.iter().filter(|file| holds[index].contains(file)) {
                let changed = ChangedElsewhere { file: file.clone(), by: by.clone() };
                if !tab.changed.contains(&changed) {
                    tab.changed.push(changed);
                    tab.quiet = false;
                }
            }
        }
    }
    true
}

pub(super) fn announce(s: &mut State) {
    let active = s.workspace.active;
    if s.workspace.tabs.len() < 2 || s.workspace.tabs[active].announced || !matches!(s.opening, Opening::Ready) {
        return;
    }
    s.workspace.tabs[active].announced = true;
    let mine = held(s);
    let others: Vec<(String, Vec<PathBuf>)> = s.workspace.tabs.iter().filter_map(|tab| tab.parked.as_deref()).map(|parked| (parked.doc.project.clone(), held(parked))).collect();
    let shared: Vec<(String, String)> = others.iter().flat_map(|(project, files)| mine.iter().filter(|file| files.contains(file)).map(move |file| (name_of(file), project.clone()))).collect();
    let Some((file, project)) = shared.first().cloned() else { return };
    let more = if shared.len() > 1 { format!(" and {} more files are", shared.len() - 1) } else { " is".to_owned() };
    s.toast("Shared with another tab", format!("{file}{more} also open in {project}. When one tab saves a shared file, the other asks whether to reload."), false);
}

pub fn holds_back_save(s: &mut State) -> bool {
    spread(s);
    let active = s.workspace.active;
    let Some(tab) = s.workspace.tabs.get(active) else { return false };
    if tab.changed.is_empty() {
        return false;
    }
    let mine = unsaved(s);
    if !tab.changed.iter().any(|changed| mine.contains(&changed.file)) {
        return false;
    }
    ask(s);
    true
}

fn listed(names: &[String]) -> String {
    match names {
        [] => "other parts of the project".to_owned(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

pub(super) fn ask_when_due(s: &mut State) {
    if !s.workspace.tabs.get(s.workspace.active).is_some_and(|tab| tab.quiet) {
        ask(s);
    }
}

fn forget(s: &mut State) -> Vec<ChangedElsewhere> {
    let active = s.workspace.active;
    s.workspace.tabs.get_mut(active).map(|tab| {
        tab.quiet = false;
        std::mem::take(&mut tab.changed)
    }).unwrap_or_default()
}

fn save_before_reload(s: &mut State) -> bool {
    let marks = forget(s);
    let saved = s.save_now() && !s.unsaved_work();
    if !saved {
        let active = s.workspace.active;
        if let Some(tab) = s.workspace.tabs.get_mut(active) {
            tab.changed = marks;
            tab.quiet = true;
        }
    }
    saved
}

pub(super) fn ask(s: &mut State) {
    let active = s.workspace.active;
    let changed = match s.workspace.tabs.get(active) {
        Some(tab) if !tab.changed.is_empty() && !s.confirm.is_open() && !super::busy(s) && matches!(s.opening, Opening::Ready) => tab.changed.clone(),
        _ => return,
    };
    let mine = unsaved(s);
    let names: Vec<String> = changed.iter().map(|changed| format!("{} (saved in {})", name_of(&changed.file), changed.by)).collect();
    let files: Vec<String> = changed.iter().map(|changed| name_of(&changed.file)).collect();
    let mut tabs: Vec<String> = changed.iter().map(|changed| changed.by.clone()).collect();
    tabs.sort();
    tabs.dedup();
    let (file, by) = (listed(&files), listed(&tabs));
    let title = match files.as_slice() {
        [one] => format!("{one} changed in another tab"),
        many => format!("{} files changed in another tab", many.len()),
    };
    let dirty = s.unsaved_work();
    let message = if dirty {
        let work: Vec<String> = mine.iter().map(|file| name_of(file)).collect();
        let over: Vec<String> = changed.iter().filter(|changed| mine.contains(&changed.file)).map(|changed| name_of(&changed.file)).collect();
        let overwrite = if over.is_empty() { String::new() } else { format!("; saving {} there writes over {by}'s change", listed(&over)) };
        format!("{by} saved {file}, which this tab also holds. This tab has unsaved changes to {}. Reload first asks whether to save them{overwrite}, then loads the project from disk. Keep this copy keeps this tab as it is.", listed(&work))
    } else {
        format!("{by} saved {file}, which this tab also holds. Reload loads the project from disk with that change. Keep this copy keeps the version this tab loaded: its next save of {file} writes over the other tab's change.")
    };
    let dialog = Dialog::new(&title, &message, |s: &mut State, answer| {
        let active = s.workspace.active;
        if answer.reply == Reply::No {
            forget(s);
            return;
        }
        if let Some(tab) = s.workspace.tabs.get_mut(active) {
            tab.quiet = true;
        }
        if answer.reply != Reply::Yes {
            return;
        }
        s.before_dropping_the_project("reloading", save_before_reload, |s| {
            forget(s);
            reload(s);
        });
    })
    .icon(Icon::Warning)
    .extra(&names.join("\n"))
    .buttons(&[(Reply::Yes, "Reload"), (Reply::No, "Keep this copy")], Some(if dirty { Reply::No } else { Reply::Yes }));
    confirm::show(s, dialog);
}

fn reload(s: &mut State) {
    let Some(file) = opened_file(s) else { return };
    let title = tabs(s).get(s.workspace.active).map(|tab| tab.title.clone()).unwrap_or_default();
    crate::project_manager::open_in_place(s, file, true);
    s.toast("Reloaded", format!("{title} now holds the files as they are on disk."), false);
}
