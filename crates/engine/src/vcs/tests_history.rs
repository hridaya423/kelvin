use std::path::{Path, PathBuf};
use std::process::Command;

use super::tests::{Temp, write};
use super::*;

fn project(temp: &Temp) -> PathBuf {
    let dir = temp.path().join("board");
    write(&dir, "board.kicad_pro", "{}\n");
    write(&dir, "board.kicad_sch", "(kicad_sch)\n");
    write(&dir, "notes.txt", "not a KiCad file\n");
    write(&dir, "sym-lib-table", "(sym_lib_table)\n");
    dir
}

pub(super) fn history_git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git").arg("--git-dir").arg(dir.join(".history").join(".git")).arg("--work-tree").arg(dir).args(args).output().unwrap();
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn snapshot_of(dir: &Path, title: &str) -> bool {
    LocalHistory::new(dir).commit_full_project_snapshot(title)
}

#[test]
fn a_directory_without_a_project_file_gets_no_history() {
    let temp = Temp::new();
    write(temp.path(), "board.kicad_sch", "(kicad_sch)\n");
    let history = LocalHistory::new(temp.path());
    assert!(!history.init());
    assert!(!history.commit_full_project_snapshot("x"));
    assert!(!history.history_exists());
}

#[test]
fn the_first_snapshot_creates_the_history_and_commits_the_kicad_files() {
    let temp = Temp::new();
    let dir = project(&temp);
    assert!(snapshot_of(&dir, "Manual"));
    assert!(dir.join(".history").join(".gitignore").is_file());
    assert!(dir.join(".history").join("README.txt").is_file());
    assert_eq!(history_git(&dir, &["ls-tree", "-r", "--name-only", "HEAD"]).lines().collect::<Vec<_>>(), ["board.kicad_pro", "board.kicad_sch", "sym-lib-table"]);
    assert_eq!(history_git(&dir, &["log", "-1", "--format=%an|%ae"]).trim(), "KiCad|noreply@kicad.org");
    let history = LocalHistory::new(&dir);
    let snapshots = history.snapshots();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].hash, history.head_hash());
    assert_eq!((snapshots[0].summary.as_str(), snapshots[0].files_changed), ("Manual", 3));
    assert_eq!(snapshots[0].changed_files, ["board.kicad_pro 1/0/0", "board.kicad_sch 1/0/0", "sym-lib-table 1/0/0"]);
    assert_eq!(snapshots[0].hash, history_git(&dir, &["rev-parse", "HEAD"]).trim());
}

#[test]
fn a_snapshot_without_a_change_is_not_committed_and_a_change_counts_its_lines() {
    let temp = Temp::new();
    let dir = project(&temp);
    assert!(snapshot_of(&dir, "first"));
    assert!(!snapshot_of(&dir, "again"));
    write(&dir, "board.kicad_sch", "(kicad_sch changed)\n");
    write(&dir, "board.kicad_pcb", "(kicad_pcb)\n(more)\n");
    assert!(snapshot_of(&dir, "second"));
    let snapshots = LocalHistory::new(&dir).snapshots();
    assert_eq!(snapshots.len(), 2);
    assert_eq!((snapshots[0].summary.as_str(), snapshots[0].files_changed), ("second", 2));
    assert_eq!(snapshots[0].changed_files, ["board.kicad_pcb 2/0/0", "board.kicad_sch 0/0/1"]);
    assert_eq!(history_git(&dir, &["rev-list", "--count", "HEAD"]).trim(), "2");
}

#[test]
fn files_in_a_nested_project_and_in_a_backup_directory_stay_out() {
    let temp = Temp::new();
    let dir = project(&temp);
    write(&dir, "nested/nested.kicad_pro", "{}\n");
    write(&dir, "nested/nested.kicad_sch", "(kicad_sch)\n");
    write(&dir, "board-backups/old.kicad_sch", "(kicad_sch)\n");
    write(&dir, "parts/part.kicad_mod", "(footprint)\n");
    write(&dir, "parts/fp-info-cache", "cache\n");
    assert!(snapshot_of(&dir, "all"));
    let files = history_git(&dir, &["ls-tree", "-r", "--name-only", "HEAD"]);
    assert_eq!(files.lines().collect::<Vec<_>>(), ["board.kicad_pro", "board.kicad_sch", "parts/part.kicad_mod", "sym-lib-table"]);
}

#[test]
fn a_fresh_lock_blocks_a_snapshot() {
    let temp = Temp::new();
    let dir = project(&temp);
    assert!(snapshot_of(&dir, "first"));
    write(&dir, "board.kicad_sch", "(kicad_sch changed)\n");
    write(&dir, ".history/.repo.lock", "");
    assert!(!snapshot_of(&dir, "blocked"));
    std::fs::remove_file(dir.join(".history").join(".repo.lock")).unwrap();
    assert!(snapshot_of(&dir, "free"));
    assert!(!dir.join(".history").join(".repo.lock").exists());
}

#[test]
fn closing_a_project_snapshots_what_is_newer_than_the_last_save_tags_it_and_leaves_a_tagged_head_alone() {
    let temp = Temp::new();
    let dir = project(&temp);
    let history = LocalHistory::new(&dir);
    history.close_project(0);
    assert!(!history.history_exists(), "a project with no history gets none from a close");
    assert!(snapshot_of(&dir, "Autosave"));
    let before = history.head_hash();
    assert!(history.head_newer_than_last_save());
    write(&dir, "board.kicad_sch", "(kicad_sch edited after the autosave)
");
    history.close_project(0);
    assert_ne!(history.head_hash(), before, "the Close snapshot commits what changed since the autosave");
    assert!(history_git(&dir, &["log", "-1", "--format=%s"]).starts_with("Close"));
    assert_eq!(history_git(&dir, &["rev-parse", "Last_Save_project"]).trim(), history.head_hash());
    assert!(!history.head_newer_than_last_save());
    let tagged = history.head_hash();
    history.close_project(0);
    assert_eq!(history.head_hash(), tagged, "a second close changes nothing");
}

#[test]
fn saves_are_tagged_and_a_duplicate_of_the_last_save_takes_its_tree() {
    let temp = Temp::new();
    let dir = project(&temp);
    let history = LocalHistory::new(&dir);
    assert!(!history.tag_save("sch"));
    assert!(snapshot_of(&dir, "saved"));
    assert!(history.head_newer_than_last_save());
    assert!(history.tag_save("sch"));
    assert!(history.tag_save("sch"));
    let saved = history.head_hash();
    for tag in ["Save_sch_1", "Save_sch_2", "Last_Save_sch"] {
        assert_eq!(history_git(&dir, &["rev-parse", tag]).trim(), saved, "{tag}");
    }
    assert!(!history.head_newer_than_last_save());
    write(&dir, "board.kicad_sch", "(kicad_sch unsaved)\n");
    assert!(snapshot_of(&dir, "unsaved"));
    assert!(history.commit_duplicate_of_last_save("sch", ""));
    let tree = |rev: &str| history_git(&dir, &["rev-parse", &format!("{rev}^{{tree}}")]).trim().to_string();
    assert_eq!(tree("HEAD"), tree(&saved));
    assert_eq!(history_git(&dir, &["log", "-1", "--format=%s"]).trim(), "Discard unsaved sch");
    assert_eq!(history_git(&dir, &["rev-parse", "Last_Save_sch"]).trim(), history.head_hash());
    assert!(!history.commit_duplicate_of_last_save("pcb", ""));
}

#[test]
fn a_restore_overlays_the_snapshot_and_keeps_what_it_replaces() {
    let temp = Temp::new();
    let dir = project(&temp);
    assert!(snapshot_of(&dir, "v1"));
    let first = LocalHistory::new(&dir).head_hash();
    write(&dir, "board.kicad_sch", "(kicad_sch v2)\n");
    write(&dir, "later.kicad_pcb", "(kicad_pcb)\n");
    assert!(snapshot_of(&dir, "v2"));
    write(&dir, "board.kicad_sch", "(kicad_sch v3 unsaved)\n");
    let history = LocalHistory::new(&dir);
    history.restore_commit(&first).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("board.kicad_sch")).unwrap(), "(kicad_sch)\n");
    assert!(dir.join("later.kicad_pcb").is_file());
    let backups: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.path()).filter(|path| path.file_name().unwrap().to_string_lossy().starts_with("_restore_backup_")).collect();
    assert_eq!(backups.len(), 1);
    assert_eq!(std::fs::read_to_string(backups[0].join("board.kicad_sch")).unwrap(), "(kicad_sch v3 unsaved)\n");
    assert!(!dir.join("_restore_temp").exists());
    assert!(!dir.join(".history").join(".repo.lock").exists());
    let summaries: Vec<String> = history.snapshots().into_iter().map(|snapshot| snapshot.summary).collect();
    assert_eq!(summaries, [format!("Restored from {first}"), "Pre-restore backup".to_string(), "v2".to_string(), "v1".to_string()]);
    assert_eq!(history_git(&dir, &["rev-parse", "Last_Save_project"]).trim(), history.head_hash());
}

#[test]
fn a_restore_refuses_a_lock_file_and_an_unknown_commit() {
    let temp = Temp::new();
    let dir = project(&temp);
    assert!(snapshot_of(&dir, "v1"));
    let history = LocalHistory::new(&dir);
    let unknown = history.restore_commit("0123456789abcdef0123456789abcdef01234567").unwrap_err();
    assert_eq!(unknown, "Commit not found 0123456789abcdef0123456789abcdef01234567");
    write(&dir, "~board.kicad_sch.lck", "{}\n");
    let locked = history.restore_commit(&history.head_hash()).unwrap_err();
    assert!(locked.starts_with("Cannot restore - the following files are open by another user:"), "{locked}");
    assert!(locked.contains("~board.kicad_sch.lck"));
    std::fs::remove_file(dir.join("~board.kicad_sch.lck")).unwrap();
    let own = crate::project::lockfile::Lockfile::new(&dir.join("board.kicad_sch"));
    assert!(own.locked());
    history.restore_commit(&history.head_hash()).expect("the lock of this user does not stop the restore");
}

#[test]
fn a_restore_whose_rollback_fails_keeps_the_originals_and_names_their_folder() {
    let temp = Temp::new();
    let dir = project(&temp);
    assert!(snapshot_of(&dir, "v1"));
    let history = LocalHistory::new(&dir);
    let first = history.head_hash();
    write(&dir, "board.kicad_sch", "(kicad_sch unsaved)\n");
    std::fs::remove_file(dir.join("sym-lib-table")).unwrap();
    std::fs::create_dir(dir.join("sym-lib-table")).unwrap();
    write(&dir, "_restore_discard", "a file where the rollback needs a folder\n");
    let error = history.restore_commit(&first).unwrap_err();
    let backup = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.path()).find(|path| path.file_name().unwrap().to_string_lossy().starts_with("_restore_backup_")).expect("the only copy of the replaced files stays");
    assert_eq!(std::fs::read_to_string(backup.join("board.kicad_sch")).unwrap(), "(kicad_sch unsaved)\n");
    assert!(error.contains("rollback failed") && error.contains(&backup.display().to_string()), "{error}");
}
