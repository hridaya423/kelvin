use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::local_history::{HistoryLock, collect_project_files, is_project_directory};
use super::sha256::hash256_hex_string;
use super::{LocalHistory, SnapshotResult};

const VIEW_STATE_EXTENSION: &str = ".kicad_prl";
const OPENED: &str = "open";
const DISK_UNDER_AUTOSAVE: &str = "kelvin-disk-under-autosave";
const SAVE_JOURNAL: &str = "kelvin-save-journal";

pub struct SaveJournal {
    journal: PathBuf,
    project: PathBuf,
    record: String,
    failure: Option<String>,
}

impl SaveJournal {
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    fn write(&mut self) {
        if let Err(error) = crate::atomic_file::write(&self.journal, self.record.as_bytes()) {
            self.failure = Some(format!("{}: {error}", self.journal.display()));
        }
    }

    pub fn note(&mut self, file: &Path, text: &str) {
        let mut bytes = Vec::with_capacity(text.len());
        if crate::richio::write_text_mode(&mut bytes, text.as_bytes()).is_ok() {
            self.add(file, &bytes);
        }
    }

    fn add(&mut self, file: &Path, bytes: &[u8]) {
        let Ok(relative) = file.strip_prefix(&self.project) else { return };
        let relative = relative.to_string_lossy().replace('\\', "/");
        if relative.ends_with(VIEW_STATE_EXTENSION) {
            return;
        }
        self.record.push_str(&format!("{}\t{relative}\n", hash256_hex_string(bytes)));
        self.write();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryOffer {
    pub head: String,
    pub autosaved: SystemTime,
    pub saved: SystemTime,
    pub changed_since: Vec<(String, Option<SystemTime>)>,
    pub left_alone: Vec<String>,
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

impl LocalHistory {
    fn commit_time(&self, commit: &str) -> Option<u64> {
        self.git.try_run(&["log", "-1", "--format=%ct", commit])?.trim().parse().ok()
    }

    fn marked_saves(&self) -> HashSet<String> {
        let refs = self.git.try_run(&["for-each-ref", "--format=%(objectname)", "refs/tags/Last_Save_*"]).unwrap_or_default();
        refs.lines().map(str::to_owned).collect()
    }

    fn latest_marked_ancestor(&self, head: &str) -> Option<String> {
        let marks = self.marked_saves();
        if marks.is_empty() {
            return None;
        }
        let ancestors = self.git.try_run(&["rev-list", head])?;
        ancestors.lines().find(|commit| marks.contains(*commit)).map(str::to_owned)
    }

    fn blobs(&self, commit: &str) -> Option<BTreeMap<String, String>> {
        let listing = self.git.try_run(&["ls-tree", "-r", "-z", commit])?;
        Some(listing.split('\0').filter_map(|record| record.split_once('\t')).filter_map(|(about, path)| Some((path.to_owned(), about.split(' ').nth(2)?.to_owned()))).collect())
    }

    pub fn store_blob(&self, bytes: &[u8]) -> Option<String> {
        let blob = self.git.run_with(&["hash-object", "-w", "--no-filters", "--stdin"], &[], bytes, None).ok()?;
        Some(blob.trim().to_owned())
    }

    pub fn store_file(&self, file: &Path) -> Option<String> {
        let input = format!("{}\n", file.display());
        let blob = self.git.run_with(&["hash-object", "-w", "--no-filters", "--stdin-paths"], &[], input.as_bytes(), None).ok()?;
        Some(blob.trim().to_owned())
    }

    fn blobs_on_disk<'a>(&self, paths: impl Iterator<Item = &'a String>) -> Option<HashMap<&'a str, String>> {
        let present: Vec<&String> = paths.filter(|path| self.project.join(path).is_file()).collect();
        let input: String = present.iter().map(|path| format!("{}\n", self.project.join(path).display())).collect();
        let output = self.git.run_with(&["hash-object", "--no-filters", "--stdin-paths"], &[], input.as_bytes(), None).ok()?;
        let hashes: Vec<&str> = output.lines().collect();
        (hashes.len() == present.len()).then(|| present.into_iter().map(String::as_str).zip(hashes.into_iter().map(str::to_owned)).collect())
    }

    fn modified_seconds(&self, path: &str) -> Option<u64> {
        std::fs::metadata(self.project.join(path)).and_then(|meta| meta.modified()).ok().map(seconds)
    }

    pub fn note_the_files_under_the_autosave(&self, opened: &[String]) -> bool {
        let head = self.head_hash();
        let Some(held) = self.blobs(&head) else { return true };
        let Some(on_disk) = self.blobs_on_disk(held.keys()) else { return true };
        let on_disk = on_disk.iter().map(|(path, blob)| format!("{blob}\t{path}\n"));
        let opened = opened.iter().map(|path| format!("{OPENED}\t{path}\n"));
        let record: String = std::iter::once(format!("{head}\n")).chain(on_disk).chain(opened).collect();
        let file = self.history.join(DISK_UNDER_AUTOSAVE);
        let Err(error) = crate::atomic_file::write(&file, record.as_bytes()) else { return true };
        let _ = crate::fs_retry::remove_file(&file);
        eprintln!("kelvin: local history: {}: {error}", file.display());
        false
    }

    fn under_autosave(&self, head: &str) -> (HashMap<String, String>, HashSet<String>) {
        let record = std::fs::read_to_string(self.history.join(DISK_UNDER_AUTOSAVE)).unwrap_or_default();
        let (mut on_disk, mut opened) = (HashMap::new(), HashSet::new());
        let mut lines = record.lines();
        if lines.next() == Some(head) {
            for (what, path) in lines.filter_map(|line| line.split_once('\t')) {
                if what == OPENED {
                    opened.insert(path.to_owned());
                } else {
                    on_disk.insert(path.to_owned(), what.to_owned());
                }
            }
        }
        (on_disk, opened)
    }

    pub fn start_save_journal(&self, written: &[PathBuf]) -> Option<SaveJournal> {
        let head = self.head_hash();
        if !self.config.enabled || head.is_empty() {
            return None;
        }
        let mut journal = SaveJournal { journal: self.history.join(SAVE_JOURNAL), project: self.project.clone(), record: format!("{head}\n"), failure: None };
        journal.write();
        for file in written {
            if let Ok(bytes) = std::fs::read(file) {
                journal.add(file, &bytes);
            }
        }
        Some(journal)
    }

    pub fn drop_save_journal(&self) {
        let _ = std::fs::remove_file(self.history.join(SAVE_JOURNAL));
    }

    fn written_by_an_unfinished_save(&self, held: &BTreeMap<String, String>) -> (HashSet<String>, HashSet<String>) {
        let record = std::fs::read_to_string(self.history.join(SAVE_JOURNAL)).unwrap_or_default();
        let mut lines = record.lines();
        let Some(before) = lines.next().and_then(|head| self.blobs(head)) else { return Default::default() };
        let written: HashSet<String> = lines
            .filter_map(|line| line.split_once('\t'))
            .take_while(|(hash, path)| std::fs::read(self.project.join(path)).is_ok_and(|bytes| hash256_hex_string(&bytes) == *hash))
            .map(|(_, path)| path.to_owned())
            .collect();
        let nothing_newer = written.iter().filter(|path| held.get(*path) == before.get(*path)).cloned().collect();
        (written, nothing_newer)
    }

    pub fn recovery_offer(&self) -> Option<RecoveryOffer> {
        let head = self.head_hash();
        if head.is_empty() {
            return None;
        }
        let mark = self.latest_marked_ancestor(&head)?;
        if mark == head {
            return None;
        }
        let autosaved = self.commit_time(&head)?;
        let (held, saved_then) = (self.blobs(&head)?, self.blobs(&mark)?);
        let on_disk = self.blobs_on_disk(held.keys())?;
        let replaced: Vec<&String> = held.iter().filter(|(path, blob)| on_disk.get(path.as_str()) != Some(blob)).map(|(path, _)| path).collect();
        let (own, nothing_newer) = self.written_by_an_unfinished_save(&held);
        let unsaved: Vec<&String> = replaced.iter().copied().filter(|path| saved_then.get(*path) != held.get(*path) && !nothing_newer.contains(*path)).collect();
        let (under, opened) = self.under_autosave(&head);
        let written_over_since = |path: &String| !own.contains(path) && on_disk.get(path.as_str()).zip(under.get(path)).is_some_and(|(now, then)| now != then);
        if unsaved.is_empty() || unsaved.iter().all(|path| written_over_since(path)) {
            return None;
        }
        let was_there = |path: &str| opened.is_empty() || opened.contains(path);
        let left_alone: Vec<String> = held.iter().filter(|(path, blob)| nothing_newer.contains(*path) || (!was_there(path) && saved_then.get(*path) == Some(*blob))).map(|(path, _)| path.clone()).collect();
        let changed_since: Vec<(String, Option<SystemTime>)> = replaced
            .iter()
            .filter(|path| !left_alone.contains(path) && !own.contains(**path))
            .filter(|path| match on_disk.get(path.as_str()) {
                None => was_there(path) && saved_then.contains_key(path.as_str()),
                now => !path.ends_with(VIEW_STATE_EXTENSION) && now != saved_then.get(path.as_str()),
            })
            .map(|path| ((*path).clone(), self.modified_seconds(path).map(at)))
            .collect();
        let saved = replaced.iter().filter_map(|path| self.modified_seconds(path)).max().or_else(|| self.commit_time(&mark))?;
        Some(RecoveryOffer { head, autosaved: at(autosaved), saved: at(saved), changed_since, left_alone })
    }

    pub fn is_locked(&self) -> bool {
        self.history.join(".repo.lock").exists()
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.git.succeeds(&["rev-parse", "--verify", "-q", &format!("refs/tags/{tag}")])
    }

    pub fn tag_head(&self, tag: &str) -> bool {
        self.git.run(&["update-ref", &format!("refs/tags/{tag}"), &self.head_hash()]).is_ok()
    }

    pub fn mark_the_files_on_disk_as_saved(&self, title: &str) -> bool {
        self.mark_as_saved(Vec::new(), &[], title)
    }

    pub fn saved_content(&self, path: &str) -> Option<Vec<u8>> {
        let mark = self.latest_marked_ancestor(&self.head_hash())?;
        self.git.output(&["cat-file", "blob", &format!("{mark}:{path}")]).ok().filter(|output| output.status.success()).map(|output| output.stdout)
    }

    fn drop_what_a_save_has_written_since(&self, as_opened: &mut Vec<(String, String)>, edited: &[&str]) {
        let saves: Vec<BTreeMap<String, String>> = ["sch", "pcb"].iter().filter_map(|kind| self.blobs(&format!("refs/tags/Last_Save_{kind}"))).collect();
        let paths: Vec<String> = as_opened.iter().map(|(path, _)| path.clone()).collect();
        let Some(on_disk) = self.blobs_on_disk(paths.iter()) else { return };
        as_opened.retain(|(path, blob)| {
            let saved_since = !edited.contains(&path.as_str()) && on_disk.get(path.as_str()).is_some_and(|now| saves.iter().any(|save| save.get(path) == Some(now)));
            !saved_since && self.git.succeeds(&["cat-file", "-e", blob])
        });
    }

    pub fn mark_as_saved(&self, mut as_opened: Vec<(String, String)>, edited: &[&str], title: &str) -> bool {
        if !self.config.enabled || !is_project_directory(&self.project) || !self.init() {
            return false;
        }
        let Ok(_lock) = HistoryLock::acquire(&self.history) else { return false };
        self.drop_what_a_save_has_written_since(&mut as_opened, edited);
        if self.commit_holding_locked(&collect_project_files(&self.project), &as_opened, title) == SnapshotResult::Error {
            return false;
        }
        self.marked_saves().contains(&self.head_hash()) || self.tag_save_at_head("project")
    }
}
