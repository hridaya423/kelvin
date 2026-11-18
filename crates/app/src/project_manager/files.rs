// Port of KiCad 10.0.8 kicad/project_tree_pane.cpp and kicad/project_tree_item.cpp.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use kelvin_engine::project::tree::{FileKind, TreeItem, in_git_repository, list_dir, project_tree};

use crate::shell::keymap::Action;
use crate::shell::{State, View};

pub struct Row {
    pub item: TreeItem,
    pub depth: usize,
    pub open: bool,
}

pub struct Files {
    pub project: PathBuf,
    pub root: String,
    pub exists: bool,
    show_all_schematics: bool,
    open: HashSet<PathBuf>,
    pub rows: Vec<Row>,
}

impl Files {
    pub fn load(project: &Path) -> Files {
        let mut files = Files {
            project: project.to_path_buf(),
            root: String::new(),
            exists: false,
            show_all_schematics: in_git_repository(project),
            open: HashSet::new(),
            rows: Vec::new(),
        };
        files.refresh();
        files
    }

    /// `PROJECT_TREE_PANE::ReCreateTreePrj`, keeping the folders that are open.
    pub fn refresh(&mut self) {
        let tree = project_tree(&self.project, self.show_all_schematics);
        self.root = tree.root;
        self.exists = tree.exists;
        self.open.retain(|dir| dir.is_dir());
        self.rows.clear();
        self.push(tree.items, 0);
    }

    fn push(&mut self, items: Vec<TreeItem>, depth: usize) {
        for item in items {
            let open = item.kind == FileKind::Directory && self.open.contains(&item.path);
            let children = open.then(|| list_dir(&item.path, &self.project, self.show_all_schematics));
            self.rows.push(Row { item, depth, open });
            if let Some(children) = children {
                self.push(children, depth + 1);
            }
        }
    }

    pub fn toggle(&mut self, dir: &Path) {
        if !self.open.remove(dir) {
            self.open.insert(dir.to_path_buf());
        }
        self.refresh();
    }
}

/// `wxLaunchDefaultApplication`: the system's application for the file or folder.
pub fn launch(path: &Path) {
    if rune::is_headless() {
        return;
    }
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(path).spawn();
}

/// `PROJECT_TREE_ITEM::Activate`. The project's own schematic and board show in this window; the editors that Kelvin
/// has no port of yet hand the file to the system.
pub fn activate(s: &mut State, path: &Path) {
    let Some(files) = s.manager.files.as_ref() else { return };
    let Some(row) = files.rows.iter().find(|r| r.item.path == path) else { return };
    let path = row.item.path.clone();
    let kind = row.item.kind;
    let own = ["kicad_sch", "sch", "kicad_pcb", "brd"].iter().any(|ext| path == files.project.with_extension(ext));
    match kind {
        FileKind::Directory => {
            if let Some(files) = s.manager.files.as_mut() {
                files.toggle(&path);
            }
        }
        FileKind::JsonProject | FileKind::LegacyProject => super::open(s, &path, false),
        FileKind::SexprSchematic | FileKind::LegacySchematic if own => show(s, View::Schematic),
        FileKind::SexprPcb | FileKind::LegacyPcb if own => show(s, View::Board),
        FileKind::SexprSchematic | FileKind::SexprPcb => super::open(s, &path, false),
        _ => launch(&path),
    }
}

fn show(s: &mut State, view: View) {
    s.manager.shown = false;
    s.run(match view {
        View::Board => Action::ViewBoard,
        View::Schematic => Action::ViewSchematic,
    });
}
