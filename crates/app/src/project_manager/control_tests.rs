use std::path::{Path, PathBuf};

use kelvin_engine::jobs::jobset::Jobset;
use kelvin_engine::project::backup::{AutoBackup, BackupFormat, BackupLocation};

use super::{Ask, Pane, jobset, open, open_directory};
use crate::shell::keymap::{Action, Scope};
use crate::shell::State;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("kelvin-control-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn row_of(s: &State, action: Action) -> (&'static str, Scope) {
    let binding = s.keymap.binding(action);
    (binding.id, binding.scope)
}

#[test]
fn kicad_control_newjobs_asks_for_a_file_and_replaces_an_existing_one_with_an_empty_jobset_that_opens() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::NewJobset), ("kicad.Control.newJobs", Scope::Everywhere));
    s.run(Action::NewJobset);
    assert_eq!(s.manager.ask, Some(Ask::NewJobset));

    let scratch = Scratch::new("newjobs");
    let path = scratch.file("release.kicad_jobset", "not a jobset");
    jobset::create(&mut s, &path);
    let written = std::fs::read_to_string(&path).unwrap();
    let parsed = Jobset::parse(&written).expect("the file is a jobset now");
    assert!(parsed.jobs.is_empty() && parsed.destinations.is_empty());
    let editor = s.manager.editor.as_ref().expect("the new jobset is open");
    assert!(editor.path == path && s.manager.pane == Pane::Jobset && !editor.dirty());
}

#[test]
fn kicad_control_openproject_and_opendemoproject_ask_with_the_right_start_folder() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::OpenProject), ("kicad.Control.openProject", Scope::Everywhere));
    assert_eq!(row_of(&s, Action::OpenDemoProject), ("kicad.Control.openDemoProject", Scope::Everywhere));
    s.run(Action::OpenProject);
    assert_eq!(s.manager.ask, Some(Ask::OpenProject));
    s.run(Action::OpenDemoProject);
    assert_eq!(s.manager.ask, Some(Ask::OpenDemo));

    let project = Path::new("C:/work/board/board.kicad_pro");
    let stock = Scratch::new("stock");
    let folder = Some(PathBuf::from("C:/work/board"));
    assert_eq!(open_directory(Ask::OpenProject, Some(project), Some(stock.0.clone())), folder, "the dialog starts in the folder of the open project");
    assert_eq!(open_directory(Ask::OpenDemo, Some(project), Some(stock.0.clone())), folder, "an install without demos starts the demo dialog in the folder of the open project");
    stock.file("demos/pic_programmer/pic_programmer.kicad_pro", "{}");
    assert_eq!(open_directory(Ask::OpenProject, Some(project), Some(stock.0.clone())), folder);
    assert_eq!(open_directory(Ask::OpenDemo, Some(project), Some(stock.0.clone())), Some(stock.0.join("demos")), "the demo dialog starts in the demos folder of the stock data");
}

#[test]
fn kicad_control_archiveproject_needs_an_open_project_and_unarchiveproject_does_not() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::ArchiveProject), ("kicad.Control.archiveProject", Scope::Everywhere));
    assert_eq!(row_of(&s, Action::UnarchiveProject), ("kicad.Control.unarchiveProject", Scope::Everywhere));
    s.run(Action::ArchiveProject);
    assert_eq!(s.manager.ask, None, "no project, no archive dialog");
    s.run(Action::UnarchiveProject);
    assert_eq!(s.manager.ask, Some(Ask::Unarchive));

    let scratch = Scratch::new("archive");
    let project = scratch.file("board.kicad_pro", "{}");
    scratch.file("board.kicad_pcb", "(kicad_pcb)");
    let mut s = State::blank();
    open(&mut s, &project, false);
    s.run(Action::ArchiveProject);
    assert_eq!(s.manager.ask, Some(Ask::Archive));

    let zip = scratch.0.join("board.zip");
    let made = kelvin_engine::core::project_op("project.archive", &serde_json::json!({ "project": project, "output": zip }));
    assert!(made.is_ok() && zip.is_file(), "{made:?}");
    let target = scratch.0.join("restored");
    std::fs::create_dir_all(&target).unwrap();
    let restored = kelvin_engine::core::project_op("project.unarchive", &serde_json::json!({ "archive": zip, "dest": target }));
    assert!(restored.is_ok(), "{restored:?}");
    assert!(target.join("board.kicad_pro").is_file() && target.join("board.kicad_pcb").is_file());
}

#[test]
fn a_project_backup_that_fails_in_the_background_reaches_the_user() {
    let dir = std::env::temp_dir().join(format!("kelvin-app-backup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let project = dir.join("demo.kicad_pro");
    std::fs::write(&project, "{}").unwrap();
    std::fs::write(dir.join("demo-backups"), "not a folder").unwrap();
    let settings = AutoBackup { enabled: true, format: BackupFormat::Zip, location: BackupLocation::ProjectDir, limit_total_files: 0, limit_daily_files: 0, min_interval: 0, limit_total_size: 0 };
    let mut s = State::blank();
    let failures = s.manager.backup_failures.0.clone();
    std::thread::spawn(move || super::back_up(&project, &settings, &failures)).join().unwrap();
    assert!(super::report_backup_failures(&mut s));
    let toast = s.ui.toasts.last().expect("a toast");
    assert!(toast.title == "Project backup failed" && toast.detail.contains("demo-backups"), "{}: {}", toast.title, toast.detail);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn kicad_control_openjobset_with_a_broken_file_opens_no_editor_and_reports_why() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::OpenJobset), ("kicad.Control.openJobset", Scope::Everywhere));
    s.run(Action::OpenJobset);
    assert_eq!(s.manager.ask, Some(Ask::OpenJobset));

    let scratch = Scratch::new("openjobset");
    let broken = scratch.file("broken.kicad_jobset", "[1, 2");
    jobset::open(&mut s, &broken);
    assert!(s.manager.editor.is_none(), "a file that does not parse opens no editor");
    assert!(s.ui.toasts.last().is_some_and(|toast| toast.detail.starts_with("Cannot open broken.kicad_jobset")));
}
