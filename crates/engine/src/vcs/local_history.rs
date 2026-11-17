// Port of KiCad 10.0.8 common/local_history.cpp and common/history_lock.cpp: the snapshots of a project in the Git
// repository `<project>/.history`. The Git directory is `.history/.git` and the working directory is the project.
// The saver registry and the autosave files are in `history_savers`, the size limit in `history_limit`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::history::format_commit_date;
use super::history_config::{HistoryConfig, local_history_dir};
use super::{Git, Repo, VcsError};

pub(super) const AUTHOR_NAME: &str = "KiCad";
pub(super) const AUTHOR_EMAIL: &str = "noreply@kicad.org";
const STALE_LOCK_SECONDS: u64 = 300;
const BACKUPS_SUFFIX: &str = "-backups";

const GITIGNORE: &str = "# KiCad local history exclusions. Edit to add your own rules.\nfp-info-cache\n*-backups/\n";
const README: &str = "KiCad Local History Directory\n=============================\n\nThis directory contains automatic snapshots of your project files.\nKiCad periodically saves copies of your work here, allowing you to\nrecover from accidental changes or data loss.\n\nYou can browse and restore previous versions through KiCad's\nFile > Local History menu.\n\nTo disable this feature:\n  Preferences > Common > Project Backup > Enable automatic backups\n\nThis directory can be safely deleted if you no longer need the\nhistory, but doing so will permanently remove all saved snapshots.\n";

/// `SNAPSHOT_COMMIT_RESULT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotResult {
    Error,
    NoChanges,
    Committed,
}

/// `LOCAL_HISTORY_SNAPSHOT_INFO`: one commit of the history. `summary` is the title before the first colon of the
/// message, `files_changed` the count of a `N files changed` message, and `changed_files` the lines after the first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub hash: String,
    pub date: i64,
    pub summary: String,
    pub message: String,
    pub files_changed: i32,
    pub changed_files: Vec<String>,
}

/// The local history of one project directory.
#[derive(Debug, Clone)]
pub struct LocalHistory {
    pub(super) project: PathBuf,
    pub(super) history: PathBuf,
    pub(super) git: Git,
    pub(super) config: HistoryConfig,
}

/// `HISTORY_LOCK_MANAGER`: the lock file `.history/.repo.lock`, removed when it is older than five minutes, and
/// removed again when the guard drops.
pub(super) struct HistoryLock(PathBuf);

impl HistoryLock {
    pub(super) fn acquire(history: &Path) -> Result<HistoryLock, String> {
        let path = history.join(".repo.lock");
        let age = std::fs::metadata(&path).and_then(|meta| meta.modified()).ok().and_then(|time| time.elapsed().ok());
        if age.is_some_and(|age| age > Duration::from_secs(STALE_LOCK_SECONDS)) {
            let _ = std::fs::remove_file(&path);
        }
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => Ok(HistoryLock(path)),
            Err(_) => Err("History repository is locked".to_string()),
        }
    }
}

impl Drop for HistoryLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `isProjectDirectory`: the directory exists and holds a `.kicad_pro` file.
pub(super) fn is_project_directory(path: &Path) -> bool {
    std::fs::read_dir(path).is_ok_and(|entries| entries.flatten().any(|entry| entry.path().extension().is_some_and(|ext| ext == "kicad_pro") && entry.path().is_file()))
}

/// `isRestoreProtectedEntry`: top-level entries that a snapshot and a restore leave alone.
fn is_restore_protected_entry(name: &str) -> bool {
    name == ".history" || name == ".git" || name == "_restore_backup" || name.starts_with("_restore_backup_") || name == "_restore_temp" || name == "_restore_discard" || name.ends_with(BACKUPS_SUFFIX)
}

/// `isKiCadProjectFile`.
fn is_kicad_project_file(name: &str) -> bool {
    if name == "sym-lib-table" || name == "fp-lib-table" {
        return true;
    }
    name.rfind('.').filter(|dot| *dot > 0).is_some_and(|dot| name[dot + 1..].starts_with("kicad_"))
}

/// `collectProjectFiles`: the KiCad files of the project, without nested projects and without symbolic links.
pub(super) fn collect_project_files(project: &Path) -> Vec<PathBuf> {
    fn collect(path: &Path, top_level: bool, files: &mut Vec<PathBuf>) {
        if !top_level && is_project_directory(path) {
            return;
        }
        let Ok(entries) = std::fs::read_dir(path) else { return };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            if top_level && is_restore_protected_entry(&name) {
                continue;
            }
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                collect(&entry.path(), false, files);
            } else if kind.is_file() && name != "fp-info-cache" && is_kicad_project_file(&name) {
                files.push(entry.path());
            }
        }
    }
    let mut files = Vec::new();
    collect(project, true, &mut files);
    files
}

fn unix_now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

impl LocalHistory {
    /// The history in `<project>/.history`, with the default settings.
    pub fn new(project: &Path) -> LocalHistory {
        LocalHistory::with_config(project, HistoryConfig::default())
    }

    /// The history in the directory that the settings name (`GetLocalHistoryDirForPath`).
    pub fn with_config(project: &Path, config: HistoryConfig) -> LocalHistory {
        let history = local_history_dir(&config, project);
        LocalHistory { project: project.to_path_buf(), git: Git::with_git_dir(&history.join(".git"), project), history, config }
    }

    /// The history in another directory.
    pub fn at(project: &Path, history: &Path) -> LocalHistory {
        LocalHistory { project: project.to_path_buf(), history: history.to_path_buf(), git: Git::with_git_dir(&history.join(".git"), project), config: HistoryConfig::default() }
    }

    /// `LOCAL_HISTORY::HistoryExists`.
    pub fn history_exists(&self) -> bool {
        self.history.is_dir()
    }

    /// `LOCAL_HISTORY::Init`: creates the repository of the history with its `.gitignore` and `README.txt`. A
    /// directory that is not a project directory does not get one.
    pub fn init(&self) -> bool {
        if !is_project_directory(&self.project) {
            return false;
        }
        if !self.config.enabled {
            return true;
        }
        if !self.history.is_dir() && std::fs::create_dir_all(&self.history).is_err() {
            return false;
        }
        if !super::is_repository(&self.history) {
            let git = Git::new(&self.history);
            if git.run(&["init", "--quiet"]).is_err() || git.run(&["config", "core.autocrlf", "false"]).is_err() {
                return false;
            }
            for (name, text) in [(".gitignore", GITIGNORE), ("README.txt", README)] {
                let file = self.history.join(name);
                if !file.exists() {
                    let _ = std::fs::write(file, text);
                }
            }
        }
        true
    }

    fn relative(&self, file: &Path) -> String {
        match file.strip_prefix(&self.project) {
            Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
            Err(_) => file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }

    fn head_tree(&self) -> Result<String, VcsError> {
        if self.git.head_is_unborn() {
            return self.git.run_with(&["hash-object", "-t", "tree", "--stdin"], &[], b"", None).map(|oid| oid.trim().to_string());
        }
        self.git.run(&["rev-parse", "HEAD^{tree}"]).map(|oid| oid.trim().to_string())
    }

    /// `commitSnapshotWithLock`: stages the files that differ from the history, forced past the ignore rules, and
    /// commits when the tree changed. The message is `<title>: N files changed` and one `path added/deleted/updated`
    /// line for each changed file, where `updated` counts the lines that changed and the other two the rest.
    pub(super) fn commit_snapshot_locked(&self, files: &[PathBuf], title: &str) -> SnapshotResult {
        let mut wanted = Vec::new();
        for file in files {
            let relative = self.relative(file);
            let status = self.git.try_run(&["status", "--porcelain", "--ignored", "-z", "--", &relative]);
            if status.is_none_or(|status| !status.is_empty()) {
                wanted.push(relative);
            }
        }
        if wanted.is_empty() {
            return SnapshotResult::NoChanges;
        }
        let existing: Vec<&str> = wanted.iter().map(String::as_str).filter(|path| self.project.join(path).is_file()).collect();
        if !existing.is_empty() {
            let mut args = vec!["add", "--force", "--"];
            args.extend(&existing);
            if self.git.run(&args).is_err() {
                return SnapshotResult::Error;
            }
        }
        let Ok(parent_tree) = self.head_tree() else { return SnapshotResult::Error };
        let Ok(numstat) = self.git.run(&["diff", "--cached", "--numstat", "-z", "--no-renames", &parent_tree]) else { return SnapshotResult::Error };
        let changed: Vec<(usize, usize, &str)> = numstat
            .split('\0')
            .filter(|record| !record.is_empty())
            .filter_map(|record| {
                let mut fields = record.splitn(3, '\t');
                let (added, deleted, path) = (fields.next()?, fields.next()?, fields.next()?);
                Some((added.parse().unwrap_or(0), deleted.parse().unwrap_or(0), path))
            })
            .collect();
        if changed.is_empty() {
            return SnapshotResult::NoChanges;
        }
        let mut message = if title.is_empty() { String::new() } else { format!("{title}: ") };
        message.push_str(&format!("{} files changed", changed.len()));
        for (added, deleted, path) in &changed {
            let updated = added.min(deleted);
            message.push_str(&format!("\n{path} {}/{}/{updated}", added - updated, deleted - updated));
        }
        match Repo::commit_index(&self.git, &message, AUTHOR_NAME, AUTHOR_EMAIL, false) {
            Ok(()) => SnapshotResult::Committed,
            Err(_) => SnapshotResult::Error,
        }
    }

    /// `commitSnapshotForProject`: takes the lock, then commits.
    fn commit_snapshot_for_project(&self, files: &[PathBuf], title: &str) -> bool {
        let Ok(_lock) = HistoryLock::acquire(&self.history) else { return false };
        self.commit_snapshot_locked(files, title) == SnapshotResult::Committed
    }

    /// `LOCAL_HISTORY::CommitSnapshot`: no file is a success that does nothing.
    pub fn commit_snapshot(&self, files: &[PathBuf], title: &str) -> bool {
        if files.is_empty() || !self.config.enabled {
            return true;
        }
        if !self.init() {
            return false;
        }
        self.commit_snapshot_for_project(files, title)
    }

    /// `LOCAL_HISTORY::CommitFullProjectSnapshot`: every KiCad file of the project.
    pub fn commit_full_project_snapshot(&self, title: &str) -> bool {
        if !is_project_directory(&self.project) || !self.config.enabled {
            return false;
        }
        let files = collect_project_files(&self.project);
        if files.is_empty() || !self.init() {
            return false;
        }
        self.commit_snapshot_for_project(&files, title)
    }

    /// `LOCAL_HISTORY::GetHeadHash`: empty without a commit.
    pub fn head_hash(&self) -> String {
        self.git.try_run(&["rev-parse", "--verify", "-q", "HEAD"]).map(|oid| oid.trim().to_string()).unwrap_or_default()
    }

    /// `tagSaveAtHead`: the tag `Save_<type>_N` with the first free N, and `Last_Save_<type>` moved to HEAD.
    pub(super) fn tag_save_at_head(&self, file_type: &str) -> bool {
        let Some(head) = self.git.try_run(&["rev-parse", "--verify", "-q", "HEAD"]).map(|oid| oid.trim().to_string()) else { return false };
        let mut number = 1;
        let tag = loop {
            let tag = format!("Save_{file_type}_{number}");
            if !self.git.succeeds(&["rev-parse", "--verify", "-q", &format!("refs/tags/{tag}")]) {
                break tag;
            }
            number += 1;
        };
        let last = format!("Last_Save_{file_type}");
        let _ = self.git.run(&["update-ref", &format!("refs/tags/{tag}"), &head]);
        let _ = self.git.run(&["update-ref", &format!("refs/tags/{last}"), &head]);
        true
    }

    /// `LOCAL_HISTORY::TagSave`.
    pub fn tag_save(&self, file_type: &str) -> bool {
        if !self.config.enabled {
            return true;
        }
        if !is_project_directory(&self.project) {
            return false;
        }
        let Ok(_lock) = HistoryLock::acquire(&self.history) else { return false };
        self.tag_save_at_head(file_type)
    }

    /// `LOCAL_HISTORY::HeadNewerThanLastSave`: HEAD is newer than the newest `Last_Save_*` tag; true when there is a
    /// commit and no such tag.
    pub fn head_newer_than_last_save(&self) -> bool {
        let Some(head_time) = self.git.try_run(&["log", "-1", "--format=%ct", "HEAD"]).and_then(|time| time.trim().parse::<i64>().ok()) else {
            return false;
        };
        let tags = self.git.try_run(&["tag", "--list", "Last_Save_*"]).unwrap_or_default();
        let save_time = tags
            .lines()
            .filter_map(|tag| self.git.try_run(&["log", "-1", "--format=%ct", &format!("refs/tags/{tag}")]))
            .filter_map(|time| time.trim().parse::<i64>().ok())
            .max()
            .unwrap_or(0);
        save_time == 0 || head_time > save_time
    }

    /// `LOCAL_HISTORY::CommitDuplicateOfLastSave`: a commit on HEAD with the tree of `Last_Save_<type>`, which the
    /// tag then moves to. An empty message becomes `Discard unsaved <type>`.
    pub fn commit_duplicate_of_last_save(&self, file_type: &str, message: &str) -> bool {
        if !self.config.enabled {
            return true;
        }
        if !is_project_directory(&self.project) {
            return false;
        }
        let Ok(_lock) = HistoryLock::acquire(&self.history) else { return false };
        let last = format!("refs/tags/Last_Save_{file_type}");
        let Some(tree) = self.git.try_run(&["rev-parse", "--verify", "-q", &format!("{last}^{{tree}}")]).map(|oid| oid.trim().to_string()) else {
            return false;
        };
        let message = if message.is_empty() { format!("Discard unsaved {file_type}") } else { message.to_string() };
        let head = self.git.try_run(&["rev-parse", "--verify", "-q", "HEAD"]).map(|oid| oid.trim().to_string());
        let mut args = vec!["commit-tree", &tree];
        if let Some(head) = &head {
            args.extend(["-p", head]);
        }
        let env = [("GIT_AUTHOR_NAME", AUTHOR_NAME), ("GIT_AUTHOR_EMAIL", AUTHOR_EMAIL), ("GIT_COMMITTER_NAME", AUTHOR_NAME), ("GIT_COMMITTER_EMAIL", AUTHOR_EMAIL)];
        let Ok(commit) = self.git.run_with(&args, &env, message.as_bytes(), None) else { return false };
        let commit = commit.trim().to_string();
        self.git.run(&["update-ref", "HEAD", &commit]).is_ok() && self.git.run(&["update-ref", &last, &commit]).is_ok()
    }

    /// `LOCAL_HISTORY::LoadSnapshots`: every commit from HEAD, newest first.
    pub fn snapshots(&self) -> Vec<Snapshot> {
        if self.git.head_is_unborn() {
            return Vec::new();
        }
        let Some(log) = self.git.try_run(&["log", "--format=%H%x1f%ct%x1f%B%x1e", "HEAD", "--"]) else { return Vec::new() };
        log.split('\x1e')
            .map(|record| record.trim_start_matches('\n'))
            .filter(|record| !record.is_empty())
            .map(|record| {
                let mut fields = record.splitn(3, '\x1f');
                let hash = fields.next().unwrap_or_default().to_string();
                let date = fields.next().unwrap_or_default().parse().unwrap_or_default();
                let message = fields.next().unwrap_or_default().to_string();
                let (first_line, rest) = message.split_once('\n').unwrap_or((&message, ""));
                let remainder = first_line.split_once(':').map_or("", |(_, remainder)| remainder.trim());
                let files_changed = if remainder.ends_with("files changed") { remainder.split(' ').next().and_then(|count| count.parse().ok()).unwrap_or(0) } else { 0 };
                let summary = first_line.split(':').next().unwrap_or_default().to_string();
                let changed_files = rest.split('\n').filter(|line| !line.is_empty()).map(str::to_string).collect();
                Snapshot { hash, date, summary, message: message.clone(), files_changed, changed_files }
            })
            .collect()
    }

    /// The lock files `~name.ext.lck` of the project, which `checkForLockedFiles` takes for open files. Every lock
    /// file counts; KiCad also reads the owner out of the file and ignores the stale ones and its own.
    fn locked_files(&self) -> Vec<PathBuf> {
        fn find(dir: &Path, found: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name == ".history" || name == ".git" {
                    continue;
                }
                let Ok(kind) = entry.file_type() else { continue };
                if kind.is_dir() {
                    find(&entry.path(), found);
                } else if kind.is_file() && name.starts_with('~') && name.ends_with(".lck") {
                    found.push(entry.path());
                }
            }
        }
        let mut found = Vec::new();
        find(&self.project, &mut found);
        found
    }

    /// `extractCommitToTemp`: the files of a commit in a directory, through a private index file so that the index
    /// of the history stays as it is.
    fn extract_commit(&self, hash: &str, target: &Path) -> bool {
        let index = self.history.join(".git").join("kelvin-restore-index");
        let env = [("GIT_INDEX_FILE", index.to_str().unwrap_or_default())];
        let prefix = format!("{}/", target.to_string_lossy().replace('\\', "/"));
        let read = self.git.run_with(&["read-tree", hash], &env, b"", None);
        let written = read.and_then(|_| self.git.run_with(&["checkout-index", "-a", "-f", &format!("--prefix={prefix}")], &env, b"", None));
        let _ = std::fs::remove_file(index);
        written.is_ok()
    }

    /// `LOCAL_HISTORY::RestoreCommit`: overlays the files of a snapshot on the project. Files that the snapshot lacks
    /// stay, and each file that the overlay replaces is copied to `_restore_backup_<time>` first. A snapshot of the
    /// project before the restore and one after it let the restore be undone.
    pub fn restore_commit(&self, hash: &str) -> Result<(), String> {
        let locked = self.locked_files();
        if !locked.is_empty() {
            let list: String = locked.iter().map(|file| format!("\n  - {}", file.display())).collect();
            return Err(format!("Cannot restore - the following files are open by another user:{list}"));
        }
        let _lock = HistoryLock::acquire(&self.history)?;
        if hash.starts_with('-') || !self.git.succeeds(&["cat-file", "-e", &format!("{hash}^{{commit}}")]) {
            return Err(format!("Commit not found {hash}"));
        }
        let backup_files = collect_project_files(&self.project);
        if !backup_files.is_empty() && self.commit_snapshot_locked(&backup_files, "Pre-restore backup") == SnapshotResult::Error {
            return Err("Failed to create pre-restore backup".to_string());
        }
        let temp = self.project.join("_restore_temp");
        let _ = std::fs::remove_dir_all(&temp);
        if std::fs::create_dir_all(&temp).is_err() {
            return Err(format!("Failed to create temp directory {}", temp.display()));
        }
        if !self.extract_commit(hash, &temp) {
            let _ = std::fs::remove_dir_all(&temp);
            return Err("Extraction failed".to_string());
        }
        let now = unix_now();
        let stamp = format!("{}-{:03}", format_commit_date(now.as_secs() as i64).replace(' ', "T").replace(':', "-"), now.subsec_millis());
        let backup = self.project.join(format!("_restore_backup_{stamp}"));
        if overlay(&temp, &self.project, &backup).is_err() {
            if backup.is_dir() {
                let discard = self.project.join("_restore_discard");
                let _ = overlay(&backup, &self.project, &discard);
                let _ = std::fs::remove_dir_all(&discard);
                let _ = std::fs::remove_dir_all(&backup);
            }
            let _ = std::fs::remove_dir_all(&temp);
            return Err("Overlay failed, rolled back from backup".to_string());
        }
        let _ = std::fs::remove_dir_all(&temp);
        let result_files = collect_project_files(&self.project);
        self.commit_snapshot_locked(&result_files, &format!("Restored from {hash}"));
        self.tag_save_at_head("project");
        Ok(())
    }
}

/// `collectRelativeFiles`.
fn relative_files(root: &Path, dir: &Path, found: &mut BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            relative_files(root, &entry.path(), found);
        } else if kind.is_file()
            && let Ok(relative) = entry.path().strip_prefix(root)
        {
            found.insert(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// `overlaySnapshotFiles`: copies every file of `source` over `project`, after copying the file that it replaces to
/// `backup`.
fn overlay(source: &Path, project: &Path, backup: &Path) -> std::io::Result<()> {
    let mut files = BTreeSet::new();
    relative_files(source, source, &mut files);
    for relative in files {
        let (from, to) = (source.join(&relative), project.join(&relative));
        if to.is_file() {
            let saved = backup.join(&relative);
            std::fs::create_dir_all(saved.parent().unwrap_or(backup))?;
            std::fs::copy(&to, saved)?;
        }
        std::fs::create_dir_all(to.parent().unwrap_or(project))?;
        std::fs::copy(from, to)?;
    }
    Ok(())
}
