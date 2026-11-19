// Port of KiCad 10.0.8 common/local_history.cpp: the saver registry (`RegisterSaver` and the runners), the autosave
// files, the background commit of the mirror mode (`commitInBackground`), and `DIR_LOOP_GUARD` of common/gestfich.cpp
// with the CONFINE_TO_ROOT policy.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::thread::JoinHandle;

use super::history_config::{BackupLocation, HistoryConfig, autosave_root};
use super::history_limit::{read_commit, write_commit};
use super::local_history::{AUTHOR_EMAIL, AUTHOR_NAME, HistoryLock, LocalHistory, is_project_directory};
use super::{Git, Repo};
use crate::sexpr::{FormatMode, prettify};

const AUTOSAVE_PREFIX: &str = "_autosave-";

/// `HISTORY_FILE_DATA`: one file that a saver wants in the history. `content` is the text to write, or empty with a
/// `source_path` to copy; `prettify` formats the content as a KiCad file first.
#[derive(Debug, Clone, Default)]
pub struct HistoryFileData {
    pub relative_path: String,
    pub content: Vec<u8>,
    pub source_path: Option<PathBuf>,
    pub prettify: Option<FormatMode>,
}

/// The callback of a saver: the project path in, the files out.
pub type Saver = Box<dyn Fn(&Path, &mut Vec<HistoryFileData>) + Send>;

/// `SAVER_ENTRY`: a saver and the liveness token of the document that it serialises. A saver whose token was alive at
/// the registration is dropped when the token expires.
struct SaverEntry {
    saver: Saver,
    lifetime: Weak<()>,
    tracked: bool,
}

/// The savers, the changed files, and the background save of one project.
pub struct HistoryManager {
    history: LocalHistory,
    pending_files: BTreeSet<PathBuf>,
    savers: BTreeMap<u64, SaverEntry>,
    pending: Option<JoinHandle<bool>>,
    in_progress: Arc<AtomicBool>,
}

fn invalid_path(relative: &str) -> bool {
    let path = Path::new(relative);
    relative.is_empty() || path.is_absolute() || path.has_root()
}

fn join_destination(root: &Path, relative: &str) -> PathBuf {
    relative.split(['/', '\\']).filter(|part| !part.is_empty()).fold(root.to_path_buf(), |path, part| path.join(part))
}

/// `resolveAutosaveDestination`: next to the original with the prefix `_autosave-` in the project directory, and
/// under the user root with the name of the original otherwise.
fn resolve_autosave_destination(root: &Path, relative: &str, location: BackupLocation) -> PathBuf {
    let path = join_destination(root, relative);
    match location {
        BackupLocation::ProjectDir => {
            let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            path.with_file_name(format!("{AUTOSAVE_PREFIX}{name}"))
        }
        BackupLocation::UserDir => path,
    }
}

/// `sourceForAutosaveFile`: empty when the file is not an autosave file of its location.
fn source_for_autosave_file(autosave: &Path, project: &Path, root: &Path, location: BackupLocation) -> Option<PathBuf> {
    match location {
        BackupLocation::ProjectDir => {
            let name = autosave.file_name()?.to_string_lossy().into_owned();
            let stripped = name.strip_prefix(AUTOSAVE_PREFIX)?;
            Some(autosave.with_file_name(stripped))
        }
        BackupLocation::UserDir => autosave.strip_prefix(root).ok().map(|relative| project.join(relative)),
    }
}

fn files_content_equal(a: &Path, b: &Path) -> bool {
    match (std::fs::read(a), std::fs::read(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn payload(entry: &HistoryFileData) -> Option<Vec<u8>> {
    if !entry.content.is_empty() {
        return Some(match (entry.prettify, std::str::from_utf8(&entry.content)) {
            (Some(mode), Ok(text)) => prettify(text, mode).into_bytes(),
            _ => entry.content.clone(),
        });
    }
    std::fs::read(entry.source_path.as_ref()?).ok()
}

/// `DIR_LOOP_GUARD` with the CONFINE_TO_ROOT policy: a directory is entered when its canonical path lies in the
/// canonical root and no earlier visit entered it.
struct DirLoopGuard {
    root: PathBuf,
    visited: HashSet<PathBuf>,
}

impl DirLoopGuard {
    fn new(root: &Path) -> Option<DirLoopGuard> {
        let root = std::fs::canonicalize(root).ok()?;
        Some(DirLoopGuard { visited: HashSet::from([root.clone()]), root })
    }

    fn should_descend(&mut self, directory: &Path) -> bool {
        match std::fs::canonicalize(directory) {
            Ok(canonical) if canonical.starts_with(&self.root) => self.visited.insert(canonical),
            _ => false,
        }
    }
}

/// `LOCAL_HISTORY::CollectAutosaveFilePairs`: every (autosave file, source file) pair under the autosave root, with
/// no filter on the times. The walk skips `.history` and `-backups` directories in the project directory, does not
/// enter a link that leaves the root, and enters each directory once.
pub fn collect_autosave_file_pairs(root: &Path, project: &Path, location: BackupLocation) -> Vec<(PathBuf, PathBuf)> {
    let mut results = Vec::new();
    if !root.is_dir() {
        return results;
    }
    let Some(mut guard) = DirLoopGuard::new(root) else { return results };
    fn walk(dir: &Path, root: &Path, project: &Path, location: BackupLocation, guard: &mut DirLoopGuard, results: &mut Vec<(PathBuf, PathBuf)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let (name, path) = (entry.file_name().to_string_lossy().into_owned(), entry.path());
            if path.is_dir() {
                if location == BackupLocation::ProjectDir && (name == ".history" || name.ends_with("-backups")) {
                    continue;
                }
                if guard.should_descend(&path) {
                    walk(&path, root, project, location, guard, results);
                }
            } else if (location != BackupLocation::ProjectDir || name.starts_with(AUTOSAVE_PREFIX))
                && let Some(source) = source_for_autosave_file(&path, project, root, location)
            {
                results.push((path, source));
            }
        }
    }
    walk(root, root, project, location, &mut guard, &mut results);
    results
}

impl LocalHistory {
    /// `commitInBackground`: writes the files of the savers under the history directory, stages them there, and
    /// commits when the tree changed. With no change and a title other than `Autosave`, the message of HEAD becomes
    /// the title. A first commit that only mirrors the disk is skipped unless the save was manual.
    pub(super) fn commit_in_background(&self, title: &str, data: &[HistoryFileData], manual: bool) -> bool {
        let history = &self.history;
        if std::fs::create_dir_all(history).is_err() {
            return false;
        }
        for entry in data {
            let destination = join_destination(history, &entry.relative_path);
            if destination.parent().is_some_and(|parent| std::fs::create_dir_all(parent).is_err()) {
                continue;
            }
            if let Some(bytes) = payload(entry) {
                let _ = std::fs::write(&destination, bytes);
            }
        }
        let Ok(_lock) = HistoryLock::acquire(history) else { return false };
        let git = Git::with_git_dir(&history.join(".git"), history);
        for entry in data {
            let relative = entry.relative_path.replace('\\', "/");
            if join_destination(history, &entry.relative_path).is_file() {
                let _ = git.run(&["add", "--force", "--", &relative]);
            }
        }
        let Ok(index_tree) = git.run(&["write-tree"]) else { return false };
        let index_tree = index_tree.trim();
        let head = git.try_run(&["rev-parse", "--verify", "-q", "HEAD"]).map(|oid| oid.trim().to_string());
        let has_changes = match &head {
            Some(_) => git.try_run(&["rev-parse", "--verify", "-q", "HEAD^{tree}"]).is_none_or(|tree| tree.trim() != index_tree),
            None => manual || !data.iter().all(|entry| files_content_equal(&self.project.join(&entry.relative_path), &join_destination(history, &entry.relative_path))),
        };
        if !has_changes {
            if let Some(head) = head.as_deref().filter(|_| !title.is_empty() && title != "Autosave")
                && let Some(commit) = read_commit(&git, head)
                && commit.message.trim() != title
                && let Ok(amended) = write_commit(&git, &commit, commit.parents.first().map(String::as_str), title)
            {
                let _ = git.run(&["update-ref", "HEAD", &amended, head]);
            }
            return false;
        }
        let message = if title.is_empty() { "Autosave" } else { title };
        Repo::commit_index(&git, message, AUTHOR_NAME, AUTHOR_EMAIL, false).is_ok()
    }
}

impl HistoryManager {
    pub fn new(history: LocalHistory) -> HistoryManager {
        HistoryManager { history, pending_files: BTreeSet::new(), savers: BTreeMap::new(), pending: None, in_progress: Arc::new(AtomicBool::new(false)) }
    }

    pub fn history(&self) -> &LocalHistory {
        &self.history
    }

    fn config(&self) -> &HistoryConfig {
        &self.history.config
    }

    /// `NoteFileChange`.
    pub fn note_file_change(&mut self, file: &Path) {
        if file.file_name().is_some_and(|name| name == "fp-info-cache") || !self.config().enabled {
            return;
        }
        self.pending_files.insert(file.to_path_buf());
    }

    /// `CommitPending`: a snapshot of the changed files with the title `Autosave`.
    pub fn commit_pending(&mut self) -> bool {
        let files: Vec<PathBuf> = std::mem::take(&mut self.pending_files).into_iter().collect();
        self.history.commit_snapshot(&files, "Autosave")
    }

    /// `RegisterSaver`: a saver with an id that is registered already stays as it is.
    pub fn register_saver(&mut self, id: u64, saver: Saver, lifetime: Weak<()>) {
        let tracked = lifetime.upgrade().is_some();
        self.savers.entry(id).or_insert(SaverEntry { saver, lifetime, tracked });
    }

    /// `UnregisterSaver`.
    pub fn unregister_saver(&mut self, id: u64) {
        self.wait_for_pending_save();
        self.savers.remove(&id);
    }

    /// `ClearAllSavers`.
    pub fn clear_all_savers(&mut self) {
        self.wait_for_pending_save();
        self.savers.clear();
    }

    pub fn saver_count(&self) -> usize {
        self.savers.len()
    }

    /// `pruneExpiredSavers`.
    fn prune_expired_savers(&mut self) {
        self.savers.retain(|_, entry| !(entry.tracked && entry.lifetime.strong_count() == 0));
    }

    fn collect(&self) -> Vec<HistoryFileData> {
        let mut data = Vec::new();
        for entry in self.savers.values() {
            (entry.saver)(&self.history.project, &mut data);
        }
        data
    }

    /// `WaitForPendingSave`.
    pub fn wait_for_pending_save(&mut self) {
        if let Some(handle) = self.pending.take() {
            let _ = handle.join();
        }
    }

    /// `RunRegisteredSaversAndCommit`: collects the files of every saver and commits them on a thread of their own.
    /// A manual save (a tag file type) waits for the commit and the tag. An autosave that finds the previous save
    /// still running is dropped.
    pub fn run_registered_savers_and_commit(&mut self, title: &str, tag_file_type: &str) -> bool {
        if !self.config().enabled {
            return true;
        }
        if !is_project_directory(&self.history.project) {
            return false;
        }
        self.history.init();
        if self.savers.is_empty() {
            return false;
        }
        if !tag_file_type.is_empty() {
            self.wait_for_pending_save();
        } else if self.in_progress.load(Ordering::Acquire) {
            return false;
        }
        self.prune_expired_savers();
        let mut data = self.collect();
        data.retain(|entry| !invalid_path(&entry.relative_path));
        if data.is_empty() {
            return false;
        }
        self.in_progress.store(true, Ordering::Release);
        let (history, flag, title, tag) = (self.history.clone(), self.in_progress.clone(), title.to_string(), tag_file_type.to_string());
        let spawned = std::thread::Builder::new().spawn(move || {
            let result = history.commit_in_background(&title, &data, !tag.is_empty());
            if !tag.is_empty() {
                history.tag_save(&tag);
            }
            flag.store(false, Ordering::Release);
            result
        });
        match spawned {
            Ok(handle) => self.pending = Some(handle),
            Err(_) => {
                self.in_progress.store(false, Ordering::Release);
                return false;
            }
        }
        if !tag_file_type.is_empty() {
            self.wait_for_pending_save();
        }
        true
    }

    /// `RunRegisteredSaversAsAutosaveFiles`: the files of the savers as autosave files, not as commits. True when a
    /// file was written, and true when backups are off.
    pub fn run_registered_savers_as_autosave_files(&mut self) -> bool {
        if !self.config().backup_enabled {
            return true;
        }
        if self.savers.is_empty() {
            return false;
        }
        let location = self.config().location;
        let root = autosave_root(self.config(), &self.history.project);
        if std::fs::create_dir_all(&root).is_err() {
            return false;
        }
        self.prune_expired_savers();
        let mut any_written = false;
        for entry in self.collect() {
            if invalid_path(&entry.relative_path) {
                continue;
            }
            let destination = resolve_autosave_destination(&root, &entry.relative_path, location);
            if destination.parent().is_some_and(|parent| std::fs::create_dir_all(parent).is_err()) {
                continue;
            }
            let Some(bytes) = payload(&entry) else { continue };
            if std::fs::write(&destination, bytes).is_ok() {
                any_written = true;
            }
        }
        any_written
    }

    fn autosave_pairs(&self) -> Vec<(PathBuf, PathBuf)> {
        let config = self.config();
        collect_autosave_file_pairs(&autosave_root(config, &self.history.project), &self.history.project, config.location)
    }

    /// `FindStaleAutosaveFiles`: the autosave files of the sources with one of the extensions (compared without case)
    /// that are newer than their source and differ from it, or whose source is missing.
    pub fn find_stale_autosave_files(&self, extensions: &[&str]) -> Vec<(PathBuf, PathBuf)> {
        if extensions.is_empty() {
            return Vec::new();
        }
        self.autosave_pairs()
            .into_iter()
            .filter(|(autosave, source)| {
                let extension = source.extension().map(|ext| ext.to_string_lossy().into_owned()).unwrap_or_default();
                if !extensions.iter().any(|wanted| wanted.eq_ignore_ascii_case(&extension)) {
                    return false;
                }
                let modified = |path: &Path| std::fs::metadata(path).and_then(|meta| meta.modified()).ok();
                match (modified(source), modified(autosave)) {
                    (None, _) => true,
                    (Some(source_time), Some(autosave_time)) => autosave_time > source_time && !files_content_equal(autosave, source),
                    (Some(_), None) => false,
                }
            })
            .collect()
    }

    /// `RemoveAutosaveFiles` without a list: every autosave file of the project, whatever the times.
    pub fn remove_autosave_files(&self) {
        for (autosave, _) in self.autosave_pairs() {
            let _ = std::fs::remove_file(autosave);
        }
    }

    /// `RemoveAutosaveFiles` with a list: only the autosave files of these sources.
    pub fn remove_autosave_files_of(&self, sources: &[PathBuf]) {
        if sources.is_empty() {
            return;
        }
        for (autosave, source) in self.autosave_pairs() {
            if sources.iter().any(|target| target == &source) {
                let _ = std::fs::remove_file(autosave);
            }
        }
    }
}

impl Drop for HistoryManager {
    fn drop(&mut self) {
        self.wait_for_pending_save();
    }
}
