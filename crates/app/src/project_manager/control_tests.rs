use std::path::{Path, PathBuf};

use kelvin_engine::action::find_action;
use kelvin_engine::jobs::jobset::Jobset;
use kelvin_engine::project::backup::{AutoBackup, BackupFormat, BackupLocation};

use super::files::{Files, activate};
use super::tree_ops::edit_with;
use super::{Ask, Pane, Prompt, browse_directory, jobset, open, open_directory};
use crate::shell::keymap::{Action, Scope};
use crate::shell::{State, View};

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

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
fn kicad_control_openjobset_asks_for_a_file_and_opens_it_or_reports_why_it_cannot() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::OpenJobset), ("kicad.Control.openJobset", Scope::Everywhere));
    s.run(Action::OpenJobset);
    assert_eq!(s.manager.ask, Some(Ask::OpenJobset));

    let scratch = Scratch::new("openjobset");
    let broken = scratch.file("broken.kicad_jobset", "[1, 2");
    jobset::open(&mut s, &broken);
    assert!(s.manager.editor.is_none(), "a file that does not parse opens no editor");
    assert!(s.ui.toasts.last().is_some_and(|toast| toast.detail.starts_with("Cannot open broken.kicad_jobset")));

    let good = scratch.file("good.kicad_jobset", &Jobset::new(Vec::new(), Vec::new()).to_text());
    jobset::open(&mut s, &good);
    assert!(s.manager.editor.as_ref().is_some_and(|editor| editor.path == good) && s.manager.pane == Pane::Jobset);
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
fn kicad_control_loadproject_opens_the_named_project_and_a_missing_one_is_reported() {
    assert!(find_action("kicad.Control.loadProject").is_some());
    let scratch = Scratch::new("load");
    let project = scratch.file("board.kicad_pro", "{}");
    let mut s = State::blank();
    s.manager.shown = true;
    open(&mut s, &project, false);
    assert_eq!(s.manager.project(), Some(project.as_path()));
    assert!(!s.manager.shown, "the manager gives way to the project");
    open(&mut s, &project, false);
    assert_eq!(s.manager.project(), Some(project.as_path()), "loading the open project again keeps it");

    let mut s = State::blank();
    open(&mut s, &scratch.0.join("gone.kicad_pro"), false);
    assert!(s.manager.project().is_none());
    assert!(matches!(&s.manager.prompt, Some(Prompt::Missing { file }) if file.ends_with("gone.kicad_pro")));
}

#[test]
fn kicad_control_openprojectdirectory_browses_the_folder_of_the_project() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::BrowseProject), ("kicad.Control.OpenProjectDirectory", Scope::Everywhere));
    let project = Path::new("C:/work/board/board.kicad_pro");
    assert_eq!(browse_directory(Some(project)), Some(PathBuf::from("C:/work/board")));
    s.run(Action::BrowseProject);
}

#[test]
fn kicad_control_editsymbols_and_editfootprints_need_a_project_and_show_their_editor_once() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::ManagerSymbolEditor), ("kicad.Control.editSymbols", Scope::Manager));
    assert_eq!(row_of(&s, Action::ManagerFootprintEditor), ("kicad.Control.editFootprints", Scope::Manager));
    assert_eq!(s.keymap.caps(Action::ManagerSymbolEditor).last().map(String::as_str), Some("L"));
    assert_eq!(s.keymap.caps(Action::ManagerFootprintEditor).last().map(String::as_str), Some("F"));
    s.manager.shown = true;
    s.run(Action::ManagerSymbolEditor);
    assert_eq!(s.ui.toasts.last().map(|toast| toast.detail.as_str()), Some("Create (or open) a project to edit a symbol."));
    s.run(Action::ManagerFootprintEditor);
    assert_eq!(s.ui.toasts.last().map(|toast| toast.detail.as_str()), Some("Create (or open) a project to edit a footprint."));
    assert!(s.manager.shown && s.ui.view != View::Symbol && s.ui.view != View::Footprint);

    let path = Path::new(pic_path());
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.manager.files = Some(Files::load(path));
    s.manager.shown = true;
    s.run(Action::ManagerSymbolEditor);
    assert!(!s.manager.shown && s.ui.view == View::Symbol);
    s.manager.shown = true;
    s.run(Action::ManagerSymbolEditor);
    assert!(!s.manager.shown && s.ui.view == View::Symbol, "a second request does not toggle the editor away");
    s.manager.shown = true;
    s.run(Action::ManagerFootprintEditor);
    assert!(!s.manager.shown && s.ui.view == View::Footprint);
    s.manager.shown = true;
    s.run(Action::ManagerFootprintEditor);
    assert!(!s.manager.shown && s.ui.view == View::Footprint);
}

#[test]
fn kicad_control_opentexteditor_launches_the_editor_alone_and_asks_for_one_when_none_is_set() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::OpenTextEditor), ("kicad.Control.openTextEditor", Scope::Manager));
    edit_with(&mut s, None, &[]);
    assert!(matches!(&s.manager.prompt, Some(Prompt::ChooseEditor { files }) if files.is_empty()), "no editor: the choice dialog, with no file to open after it");
    s.manager.prompt = None;
    edit_with(&mut s, Some("an-editor-that-the-test-never-starts".to_owned()), &[]);
    assert!(s.manager.prompt.is_none(), "a set editor starts without a question");
    s.run(Action::OpenTextEditor);
}

fn tree_with_foreign_files(scratch: &Scratch) -> (PathBuf, PathBuf, PathBuf) {
    scratch.file(".git/HEAD", "");
    let project = scratch.file("main.kicad_pro", "{}");
    scratch.file("main.kicad_sch", "");
    let schematic = scratch.file("other/other.kicad_sch", "");
    let board = scratch.file("other/other.kicad_pcb", "");
    (project, schematic, board)
}

fn tree_state(project: &Path) -> State {
    let mut s = State::blank();
    let mut files = Files::load(project);
    files.toggle(&project.parent().unwrap().join("other"));
    s.manager.files = Some(files);
    s
}

#[test]
fn kicad_control_editothersch_opens_a_schematic_that_is_not_the_one_of_the_project() {
    assert!(find_action("kicad.Control.editOtherSch").is_some());
    let scratch = Scratch::new("othersch");
    let (project, schematic, _) = tree_with_foreign_files(&scratch);
    let mut s = tree_state(&project);
    let shown = s.manager.files.as_ref().unwrap().rows.iter().any(|row| row.item.path.ends_with("other.kicad_sch"));
    assert!(shown, "the tree lists the schematic of the folder");
    activate(&mut s, &schematic);
    assert_eq!(s.manager.project(), Some(schematic.as_path()));
}

#[test]
fn kicad_control_editotherpcb_opens_a_board_that_is_not_the_one_of_the_project() {
    assert!(find_action("kicad.Control.editOtherPCB").is_some());
    let scratch = Scratch::new("otherpcb");
    let (project, _, board) = tree_with_foreign_files(&scratch);
    let mut s = tree_state(&project);
    let shown = s.manager.files.as_ref().unwrap().rows.iter().any(|row| row.item.path.ends_with("other.kicad_pcb"));
    assert!(shown, "the tree lists the board of the folder");
    activate(&mut s, &board);
    assert_eq!(s.manager.project(), Some(board.as_path()));
}

#[test]
fn kicad_control_newproject_shows_the_manager_on_the_new_project_pane() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::NewProject), ("kicad.Control.newProject", Scope::Everywhere));
    s.manager.shown = false;
    s.manager.pane = Pane::Files;
    s.run(Action::NewProject);
    assert!(s.manager.shown && s.manager.pane == Pane::New);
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
fn kicad_control_editdrawingsheet_starts_a_second_kelvin_on_the_chosen_sheet_file_or_says_that_none_is_set() {
    let scratch = Scratch::new("edit-drawing-sheet");
    let project = scratch.file("board.kicad_pro", "{}");
    let sheet = scratch.file("own.kicad_wks", "(kicad_wks (version 20231118) (generator \"pl_editor\"))");
    scratch.file("other.txt", "");
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::EditDrawingSheet), ("kicad.Control.editDrawingSheet", Scope::Manager));
    assert_eq!(s.keymap.caps(Action::EditDrawingSheet).last().map(String::as_str), Some("Y"));
    let (_, arguments) = super::files::drawing_sheet_editor_command(None).expect("the program of the app is known");
    assert_eq!(arguments, [std::ffi::OsString::from(super::files::NEW_DRAWING_SHEET_FLAG)], "no sheet: the new process starts the editor with an empty unnamed sheet");
    s.run(Action::EditDrawingSheet);

    let mut files = Files::load(&project);
    files.selected = vec![scratch.0.join("other.txt"), sheet.clone()];
    s.manager.files = Some(files);
    assert_eq!(super::files::drawing_sheet_to_edit(&s), Some(sheet.clone()), "the selected sheet file is the one to edit");
    let (program, arguments) = super::files::drawing_sheet_editor_command(Some(&sheet)).expect("the program of the app is known");
    assert_eq!(program, std::env::current_exe().unwrap());
    assert_eq!(arguments, [sheet.as_os_str()], "the new process gets the path of the sheet, which opens it in the editor");
    s.run(Action::EditDrawingSheet);
}

#[test]
fn the_new_project_form_names_only_what_is_missing_and_creates_nothing_until_it_is_complete() {
    let mut s = State::blank();
    s.manager.name = rune::TextEdit::new("");
    s.manager.folder = rune::TextEdit::new("C:/projects");
    assert_eq!(super::new::missing(&s), Some("Enter a project name."));
    s.manager.folder = rune::TextEdit::new("");
    assert_eq!(super::new::missing(&s), Some("Enter a project name and choose a folder."));
    s.manager.name = rune::TextEdit::new("amp");
    assert_eq!(super::new::missing(&s), Some("Choose a folder."));
    s.manager.folder = rune::TextEdit::new("C:/projects");
    assert_eq!(super::new::missing(&s), None);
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
