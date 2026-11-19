use std::collections::BTreeMap;
use std::path::Path;

use super::keymap::{Action, Area};
use super::{State, View, open};
use super::palette::menu::{Pick, Row};
use crate::project_manager::Files;
use crate::project_manager::files::{TreePick, context_menu, mark, pick};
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
            "rev-b",
            "Other...",
            "-",
            "Disable Git Integration",
        ]
    );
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
            "Other... (off)",
            "-",
            "Enable Git Integration",
        ],
        "with the integration disabled KiCad has no repository, and only the switch is on besides the first row"
    );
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
