use std::collections::BTreeMap;
use std::path::Path;

use super::keymap::{Action, Area};
use super::{State, View, open};
use super::palette::menu::{Pick, Row};
use crate::project_manager::Files;
use crate::project_manager::files::{TreePick, context_menu, mark, pick, press};
use crate::vcs::{Change, Info, Mark, MenuAction};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_editor_actions_need_a_project_and_close_project_returns_to_the_start_screen() {
    let mut s = State::blank();
    s.manager.shown = true;
    assert_eq!(s.area(), Area::Manager);
    s.run(Action::EditPcb);
    assert!(s.manager.shown);
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("Create (or open) a project to edit a pcb."));
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    s.install(open::open(path, s.look(), None).unwrap());
    s.manager.files = Some(Files::load(path));
    s.manager.shown = true;
    s.run(Action::EditSchematic);
    assert!(!s.manager.shown && s.ui.view == View::Schematic);
    assert_eq!(s.area(), Area::Schematic);
    s.manager.shown = true;
    s.run(Action::EditPcb);
    assert!(!s.manager.shown && s.ui.view == View::Board);
    s.run(Action::CloseProject);
    assert!(s.engine.is_none() && s.manager.files.is_none() && s.manager.shown);
    assert_eq!(s.area(), Area::Manager);
}

#[test]
fn calculator_tools_opens_the_calculator_over_the_manager_without_a_project_and_keeps_it_open() {
    let mut s = State::blank();
    s.manager.shown = true;
    s.run(Action::ManagerCalculator);
    assert!(s.calculator.is_some() && s.manager.shown, "the calculator opens over the manager");
    s.run(Action::ManagerCalculator);
    assert!(s.calculator.is_some(), "a second press shows the open calculator, as ShowPlayer does");
    let names: Vec<&str> = s.keymap.binds.iter().filter(|b| b.scope.applies(Area::Manager) && b.name == "Calculator Tools").map(|b| b.id).collect();
    assert_eq!(names, ["kicad.Control.showCalculator", "common.Control.showCalculatorTools"]);
}

fn labels(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Row::Item { label, disabled, .. } => format!("{label}{}", if disabled.is_some() { " (off)" } else { "" }),
            Row::Separator => "-".into(),
            Row::Submenu { title, .. } => format!("{title} >"),
        })
        .collect()
}

#[test]
fn the_project_tree_marks_files_from_the_repository_root_and_its_menu_runs_kicads_version_control_rows() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.manager.files = Some(Files::load(path));
    s.manager.shown = true;
    let dir = path.parent().unwrap();
    let (sch, libs, pcb) = (dir.join("pic_programmer.kicad_sch"), dir.join("libs"), dir.join("pic_programmer.kicad_pcb"));
    s.vcs.info = Some(Info {
        repository: true,
        prefix: "boards/pic/".into(),
        branch: "main".into(),
        has_head: true,
        changes: vec![Change { path: "boards/pic/pic_programmer.kicad_sch".into(), status: "Modified", staged: false }],
        branches: vec!["main".into(), "rev-b".into()],
        marks: BTreeMap::from([("boards/pic/pic_programmer.kicad_sch".to_owned(), Mark::Modified)]),
        ..Info::default()
    });
    assert_eq!(mark(&s, path, &sch), Some(Mark::Modified), "the mark is keyed by the path from the repository root");
    assert_eq!(mark(&s, path, &pcb), None);

    context_menu(&mut s, &libs, [10.0, 10.0]);
    let menu = s.palette.menu.as_ref().expect("a folder has a menu");
    assert_eq!(labels(&menu.rows), ["New Directory...", "Open Directory in File Explorer", "Version Control >"]);

    context_menu(&mut s, &sch, [10.0, 10.0]);
    let menu = s.palette.menu.as_ref().expect("a file has a menu");
    assert_eq!(labels(&menu.rows), ["Edit in a Text Editor", "Version Control >"]);
    let Row::Submenu { rows, .. } = &menu.rows[1] else { panic!("the Version Control submenu") };
    assert_eq!(
        labels(rows),
        [
            "Add Project to Version Control... (off)",
            "Configure Default Remote...",
            "Commit Project...",
            "Amend Last Commit...",
            "Push (off)",
            "Pull (off)",
            "-",
            "Commit File...",
            "-",
            "Switch to Branch >",
            "-",
            "Disable Git Integration",
        ]
    );
    let Row::Submenu { rows: branches, .. } = &rows[9] else { panic!("the nested Switch to Branch submenu") };
    assert_eq!(labels(branches), ["rev-b", "Other..."]);
    let Row::Item { pick: Pick::Tree(choice), .. } = rows[7].clone() else { panic!("Commit file runs a tree pick") };
    assert_eq!(choice, TreePick::Vcs(MenuAction::CommitFile("boards/pic/pic_programmer.kicad_sch".into())));
    pick(&mut s, &choice);
    assert!(!s.manager.shown && s.vcs.open, "the commit form shows in the editor's version control panel");
    assert_eq!(s.vcs.toggled.get("boards/pic/pic_programmer.kicad_sch"), Some(&true));
}

#[test]
fn a_file_that_git_reports_unchanged_shows_the_check_mark() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.manager.files = Some(Files::load(path));
    let sch = path.parent().unwrap().join("pic_programmer.kicad_sch");
    s.vcs.info = Some(Info {
        repository: true,
        prefix: "boards/pic/".into(),
        marks: BTreeMap::from([("boards/pic/pic_programmer.kicad_sch".to_owned(), Mark::Current)]),
        ..Info::default()
    });
    assert_eq!(mark(&s, path, &sch), Some(Mark::Current));
}

#[test]
fn the_version_control_menu_follows_the_git_settings() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.manager.files = Some(Files::load(path));
    s.manager.shown = true;
    let sch = path.parent().unwrap().join("pic_programmer.kicad_sch");

    s.vcs.info = Some(Info { git_off: true, ..Info::default() });
    context_menu(&mut s, &sch, [10.0, 10.0]);
    assert_eq!(labels(&s.palette.menu.as_ref().expect("a file has the text editor row").rows), ["Edit in a Text Editor"], "enableGit off: a file has no Version Control row");

    s.vcs.info = Some(Info { integration_disabled: true, ..Info::default() });
    context_menu(&mut s, &sch, [10.0, 10.0]);
    let menu = s.palette.menu.as_ref().expect("a file has a menu");
    let Row::Submenu { rows, .. } = &menu.rows[1] else { panic!("the Version Control submenu") };
    assert_eq!(
        labels(rows),
        [
            "Add Project to Version Control...",
            "Configure Default Remote... (off)",
            "Commit Project... (off)",
            "Amend Last Commit... (off)",
            "Push (off)",
            "Pull (off)",
            "-",
            "Commit File... (off)",
            "-",
            "Switch to Branch >",
            "-",
            "Enable Git Integration",
        ],
        "with the integration disabled KiCad has no repository, and only the switch is on besides the first row"
    );
}

#[test]
fn the_tree_of_a_project_given_by_a_relative_path_lists_its_folder() {
    let files = Files::load(Path::new("relative.kicad_pro"));
    assert!(files.project.is_absolute(), "the tree needs the folder of the project, which a bare file name does not give");
}

#[test]
fn the_tree_follows_the_folder_of_the_project_once_a_second_and_ignores_the_history_folder() {
    let directory = std::env::temp_dir().join(format!("kelvin-tree-watch-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(directory.join(".history")).unwrap();
    std::fs::write(directory.join("demo.kicad_pro"), "{}").unwrap();
    std::fs::write(directory.join("a.txt"), "a").unwrap();
    let mut files = Files::load(&directory.join("demo.kicad_pro"));
    let names = |files: &Files| -> Vec<String> { files.rows.iter().map(|row| row.item.path.file_name().unwrap().to_string_lossy().into_owned()).collect() };
    assert!(!names(&files).contains(&"b.txt".to_owned()));
    assert_eq!(files.watcher_info().is_some(), cfg!(windows), "only KiCad on Windows names the watcher");
    assert!(!files.changed(10.0), "nothing changed");
    std::fs::write(directory.join("b.txt"), "b").unwrap();
    assert!(!files.changed(10.5), "the folder is looked at once a second");
    assert!(files.changed(11.0), "a new file changes the tree");
    assert!(names(&files).contains(&"b.txt".to_owned()));
    std::fs::write(directory.join(".history").join("backup.zip"), "z").unwrap();
    assert!(!files.changed(12.5), "a change below .history is no change of the tree");
    std::fs::remove_file(directory.join("a.txt")).unwrap();
    assert!(files.changed(14.0), "a deleted file changes the tree");
    assert!(!names(&files).contains(&"a.txt".to_owned()));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn several_rows_of_the_tree_are_selected_and_the_menu_takes_the_rows_that_kicad_allows_for_the_selection() {
    let directory = std::env::temp_dir().join(format!("kelvin-tree-select-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(directory.join("out")).unwrap();
    std::fs::write(directory.join("demo.kicad_pro"), "{}").unwrap();
    for name in ["a.txt", "b.txt", "c.txt", "plot.pdf", "run.kicad_jobset"] {
        std::fs::write(directory.join(name), "a").unwrap();
    }
    let mut s = State::blank();
    s.vcs.info = Some(Info { git_off: true, ..Info::default() });
    s.manager.files = Some(Files::load(&directory.join("demo.kicad_pro")));
    let delete = if cfg!(target_os = "windows") { "Delete" } else { "Move to Trash" };
    let none = rune::Mods::default();
    let ctrl = rune::Mods { cmd: true, ctrl: true, ..none };
    let shift = rune::Mods { shift: true, ..none };
    let path = |name: &str| directory.join(name);
    let selected = |s: &State| -> Vec<String> { s.manager.files.as_ref().unwrap().selected.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect() };
    let labels_of = |s: &State| labels(&s.palette.menu.as_ref().expect("the selection has a menu").rows);

    press(&mut s, &path("a.txt"), none);
    press(&mut s, &path("c.txt"), shift);
    assert_eq!(selected(&s), ["a.txt", "b.txt", "c.txt"], "Shift selects the rows from the first click to this one");
    press(&mut s, &path("b.txt"), ctrl);
    assert_eq!(selected(&s), ["a.txt", "c.txt"], "Ctrl takes a selected row out");
    context_menu(&mut s, &path("c.txt"), [10.0, 10.0]);
    assert_eq!(labels_of(&s), ["Edit in a Text Editor", "-", delete], "two files: no Rename, the files are edited and deleted together");
    context_menu(&mut s, &path("b.txt"), [10.0, 10.0]);
    assert_eq!(selected(&s), ["b.txt"], "a right click on a row outside the selection selects that row");
    assert_eq!(labels_of(&s), ["Edit in a Text Editor", "Rename File...", "-", delete]);

    press(&mut s, &path("a.txt"), none);
    press(&mut s, &path("plot.pdf"), ctrl);
    context_menu(&mut s, &path("plot.pdf"), [10.0, 10.0]);
    assert_eq!(labels_of(&s), [delete], "a pdf in the selection takes the text editor row away, as in KiCad");
    press(&mut s, &path("out"), none);
    press(&mut s, &path("a.txt"), ctrl);
    context_menu(&mut s, &path("a.txt"), [10.0, 10.0]);
    assert_eq!(labels_of(&s), [delete], "KiCad lets the last row of the selection decide Delete, and a file row ends the directory rows");
    press(&mut s, &path("run.kicad_jobset"), none);
    context_menu(&mut s, &path("run.kicad_jobset"), [10.0, 10.0]);
    assert_eq!(labels_of(&s), ["Run Jobs", "Rename File...", "-", delete], "a jobset file has Run Jobs and no text editor row");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_project_tree_menu_offers_the_rows_that_kicad_allows_for_each_kind_and_renames_and_creates_in_the_folder() {
    let directory = std::env::temp_dir().join(format!("kelvin-tree-ops-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(directory.join("out")).unwrap();
    std::fs::write(directory.join("demo.kicad_pro"), "{}").unwrap();
    std::fs::write(directory.join("notes.txt"), "a").unwrap();
    std::fs::write(directory.join("plot.pdf"), "a").unwrap();
    let project = directory.join("demo.kicad_pro");
    let mut s = State::blank();
    s.vcs.info = Some(Info { git_off: true, ..Info::default() });
    s.manager.files = Some(Files::load(&project));
    let delete = if cfg!(target_os = "windows") { "Delete" } else { "Move to Trash" };
    let words = |s: &mut State, name: &str| {
        context_menu(s, &directory.join(name), [10.0, 10.0]);
        labels(&s.palette.menu.as_ref().expect("the row has a menu").rows)
    };
    assert_eq!(words(&mut s, "notes.txt"), ["Edit in a Text Editor", "Rename File...", "-", delete]);
    assert_eq!(words(&mut s, "plot.pdf"), ["Rename File...", "-", delete], "a pdf has no text editor row");
    assert_eq!(words(&mut s, "out"), ["New Directory...", "Open Directory in File Explorer"], "a folder is not renamed or deleted");

    pick(&mut s, &TreePick::Rename(directory.join("notes.txt")));
    s.manager.entry = rune::TextEdit::new("readme.txt");
    crate::project_manager::tree_ops::commit_name(&mut s);
    assert!(s.manager.prompt.is_none() && directory.join("readme.txt").exists() && !directory.join("notes.txt").exists());

    pick(&mut s, &TreePick::Rename(directory.join("readme.txt")));
    s.manager.entry = rune::TextEdit::new("readme.md");
    crate::project_manager::tree_ops::commit_name(&mut s);
    assert!(s.manager.prompt.is_some() && s.manager.entry_error.as_deref().is_some_and(|e| e.starts_with("Changing file extension")), "a new extension is asked once");
    crate::project_manager::tree_ops::commit_name(&mut s);
    assert!(s.manager.prompt.is_none() && directory.join("readme.md").exists());

    pick(&mut s, &TreePick::NewDirectory(directory.join("out")));
    s.manager.entry = rune::TextEdit::new("svg");
    crate::project_manager::tree_ops::commit_name(&mut s);
    assert!(directory.join("out").join("svg").is_dir());
    pick(&mut s, &TreePick::NewDirectory(directory.join("out")));
    s.manager.entry = rune::TextEdit::new("svg");
    crate::project_manager::tree_ops::commit_name(&mut s);
    assert!(s.manager.entry_error.is_some() && s.manager.prompt.is_some(), "a directory that exists keeps the question open");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn run_jobs_runs_the_jobset_of_the_tree_and_names_the_result_or_the_failure() {
    let directory = std::env::temp_dir().join(format!("kelvin-run-jobs-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("demo.kicad_pro"), "{}").unwrap();
    let write = |command: &str| {
        let job = serde_json::json!({ "id": "say", "type": "special_execute", "description": "", "settings": { "command": command, "ignore_exit_code": false, "record_output": true } });
        let jobset = serde_json::json!({ "jobs": [job], "meta": { "version": 1 }, "outputs": [{ "id": "dest", "type": "folder", "description": "", "only": [], "settings": { "output_path": "out/" } }] });
        std::fs::write(directory.join("run.kicad_jobset"), jobset.to_string()).unwrap();
    };
    let mut s = State::blank();
    s.manager.files = Some(Files::load(&directory.join("demo.kicad_pro")));
    write("echo hello jobset");
    pick(&mut s, &TreePick::RunJobs(directory.join("run.kicad_jobset")));
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("1 jobs succeeded, 0 job failed"));
    assert!(directory.join("out/say.log").is_file(), "the destination holds the output of the job");
    write("exit 3");
    pick(&mut s, &TreePick::RunJobs(directory.join("run.kicad_jobset")));
    let Some(crate::project_manager::Prompt::Failed { title, message }) = &s.manager.prompt else { panic!("a failed run shows its report") };
    assert_eq!(title, "Run Jobs: run.kicad_jobset");
    assert!(message.starts_with("0 jobs succeeded, 1 job failed"), "{message}");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_test_run_cannot_resolve_or_write_the_users_kicad_settings() {
    let _ = State::blank();
    assert!(kelvin_engine::project::user_settings_protected());
    if std::env::var_os("KICAD_CONFIG_HOME").is_none_or(|home| home.is_empty()) {
        assert_eq!(kelvin_engine::project::user_settings_dir(), None);
        assert!(!kelvin_engine::project::history::ManagerSettings::load().push_project(Path::new(PIC)), "a protected run writes no file history");
        let history = kelvin_engine::settings::settings_manager::calculate_user_settings_path(kelvin_engine::settings::settings_manager::Platform::current(), &|name| std::env::var(name).ok(), true, true);
        assert!(history.starts_with(std::env::temp_dir()), "the settings path of a protected run is a scratch folder: {history:?}");
    }
}

fn git(dir: &Path, args: &[&str]) {
    let status = std::process::Command::new("git").current_dir(dir).args(["-c", "user.name=t", "-c", "user.email=t@example.com"]).args(args).status().expect("git runs");
    assert!(status.success(), "git {args:?}");
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-clone-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_clone_pane_blocks_what_the_git_repository_dialog_blocks() {
    let mut s = State::blank();
    s.run(Action::CloneProject);
    assert!(s.manager.shown && s.manager.pane == crate::project_manager::Pane::Clone);
    let f = &mut s.manager.cloning;
    assert_eq!(f.block("projects", true), Some("Enter the address of the repository"));
    f.url = rune::TextEdit::new("https://git.example.com/studio/pic-programmer.git");
    assert_eq!(f.connection(), 0);
    f.password = rune::TextEdit::new("secret");
    assert_eq!(f.block("projects", true), Some("Enter the user name that the password belongs to"));
    f.user = rune::TextEdit::new("jlee");
    assert_eq!(f.block("projects", true), Some("Enter a name for the project folder"));
    f.name = rune::TextEdit::new("pic-programmer");
    assert_eq!(f.block("projects", true), None);
    assert_eq!(f.block(" ", true), Some("Choose the folder to clone into"));
    f.kind = Some(1);
    f.key = rune::TextEdit::new("no-such-key");
    assert_eq!(f.block("projects", true), Some("The key file cannot be read"));
}

#[test]
fn cloning_a_local_repository_opens_its_first_project_and_a_failed_clone_leaves_the_pane_with_the_error() {
    let source = scratch("source");
    let project = source.join("boards").join("amp");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("amp.kicad_pro"), "{}").unwrap();
    git(&source, &["init", "-q"]);
    git(&source, &["add", "-A"]);
    git(&source, &["commit", "-q", "-m", "first"]);
    let place = scratch("place");
    let mut s = State::blank();
    s.run(Action::CloneProject);
    s.manager.folder = rune::TextEdit::new(place.display().to_string());
    s.manager.cloning.url = rune::TextEdit::new(source.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"));
    s.manager.cloning.kind = Some(2);
    s.manager.cloning.name = rune::TextEdit::new("amp-clone");
    crate::project_manager::repository::start(&mut s);
    assert_eq!(s.manager.cloning.error, None);
    assert_eq!(s.manager.project(), Some(place.join("amp-clone").join("boards").join("amp").join("amp.kicad_pro").as_path()));
    assert!(place.join("amp-clone").join("boards").join("amp").join("amp.kicad_pro").is_file());

    let mut s = State::blank();
    s.run(Action::CloneProject);
    s.manager.folder = rune::TextEdit::new(place.display().to_string());
    s.manager.cloning.url = rune::TextEdit::new(source.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"));
    s.manager.cloning.kind = Some(2);
    s.manager.cloning.name = rune::TextEdit::new("amp-clone");
    crate::project_manager::repository::start(&mut s);
    assert_eq!(s.manager.cloning.error.as_deref(), Some("The selected folder is not empty. Choose an empty folder."));
    assert!(s.manager.project().is_none());

    s.manager.cloning.name = rune::TextEdit::new("missing-source");
    s.manager.cloning.url = rune::TextEdit::new(place.join("no-such-repository").to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"));
    crate::project_manager::repository::start(&mut s);
    assert!(s.manager.cloning.error.is_some() && s.manager.project().is_none());
    let _ = std::fs::remove_dir_all(&source);
    let _ = std::fs::remove_dir_all(&place);
}

#[cfg(windows)]
#[test]
fn a_password_that_the_credential_store_refuses_is_reported_and_the_field_does_not_claim_it_is_kept() {
    let place = scratch("refused");
    let mut s = State::blank();
    s.run(Action::CloneProject);
    s.manager.folder = rune::TextEdit::new(place.display().to_string());
    s.manager.cloning.url = rune::TextEdit::new("https://localhost:1/none.git");
    s.manager.cloning.user = rune::TextEdit::new("jlee");
    s.manager.cloning.password = rune::TextEdit::new("x".repeat(3000));
    s.manager.cloning.name = rune::TextEdit::new("none");
    crate::project_manager::repository::start(&mut s);
    assert_eq!(s.manager.cloning.error.as_deref(), Some("The credential store of the system did not keep the password."));
    assert!(s.manager.project().is_none());
    assert!(!crate::project_manager::repository::PASSWORD_HINT.starts_with("Kept"));
    let _ = std::fs::remove_dir_all(&place);
}

#[test]
fn a_run_keeps_the_result_and_the_messages_of_each_job_for_the_log_of_its_destination() {
    let directory = std::env::temp_dir().join(format!("kelvin-run-log-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("demo.kicad_pro"), "{}").unwrap();
    let write = |command: &str| {
        let job = serde_json::json!({ "id": "say", "type": "special_execute", "description": "", "settings": { "command": command, "ignore_exit_code": false, "record_output": true } });
        let jobset = serde_json::json!({ "jobs": [job], "meta": { "version": 1 }, "outputs": [{ "id": "dest", "type": "folder", "description": "", "only": [], "settings": { "output_path": "out/" } }] });
        std::fs::write(directory.join("run.kicad_jobset"), jobset.to_string()).unwrap();
    };
    let mut s = State::blank();
    s.manager.files = Some(Files::load(&directory.join("demo.kicad_pro")));
    let path = directory.join("run.kicad_jobset");
    write("echo hello jobset");
    pick(&mut s, &TreePick::RunJobs(path.clone()));
    let [(logged, destination)] = s.manager.run_logs.as_slice() else { panic!("one destination ran") };
    assert_eq!((logged, destination.id.as_str(), destination.jobs.len()), (&path, "dest", 1));
    assert!(destination.jobs[0].success && destination.jobs[0].id == "say");
    write("exit 3");
    pick(&mut s, &TreePick::RunJobs(path.clone()));
    let [(_, destination)] = s.manager.run_logs.as_slice() else { panic!("the run replaces the log of its destination") };
    assert!(!destination.jobs[0].success, "the failed job is marked");
    crate::project_manager::jobset::open(&mut s, &path);
    crate::project_manager::jobset::toggle_log(&mut s, "dest");
    let editor = s.manager.editor.as_ref().expect("the jobset is open");
    assert!(editor.log.is_some());
    let _ = std::fs::remove_dir_all(&directory);
}
