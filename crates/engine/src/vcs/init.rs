// Port of KiCad 10.0.8 common/git/git_init_handler.cpp and `LIBGIT_BACKEND::InitializeRepository`.

use std::collections::BTreeSet;
use std::path::Path;

use super::{Git, VcsError};

/// `InitResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitResult {
    Success,
    AlreadyExists,
}

impl InitResult {
    pub fn name(self) -> &'static str {
        match self {
            InitResult::Success => "success",
            InitResult::AlreadyExists => "already_exists",
        }
    }
}

const KICAD_GITIGNORE_ENTRIES: [&str; 6] = [".history/", "*-backups/", "_autosave-*", "fp-info-cache", "~*.lck", "*.kicad_prl"];

/// `LIBGIT_BACKEND::IsRepository`: `path` itself is a working directory with a `.git`, or a Git directory. A directory
/// inside a repository does not count.
pub fn is_repository(path: &Path) -> bool {
    path.join(".git").exists() || (path.join("HEAD").is_file() && path.join("objects").is_dir())
}

/// `ensureProjectGitignore`: appends the KiCad-generated paths that the `.gitignore` of the project does not list.
fn ensure_project_gitignore(project_path: &Path) {
    let file = project_path.join(".gitignore");
    let existed = file.is_file();
    let contents = if existed {
        match std::fs::read_to_string(&file) {
            Ok(contents) => contents,
            Err(_) => return,
        }
    } else {
        String::new()
    };
    let existing: BTreeSet<&str> = contents.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
    let missing: String = KICAD_GITIGNORE_ENTRIES.iter().filter(|entry| !existing.contains(**entry)).map(|entry| format!("{entry}\n")).collect();
    if missing.is_empty() {
        return;
    }
    let mut added = String::new();
    if !existed {
        added.push_str("# KiCad-generated files and directories.\n");
    } else if !contents.is_empty() && !contents.ends_with('\n') {
        added.push('\n');
    }
    added.push_str(&missing);
    let _ = std::fs::write(&file, contents + &added);
}

/// `GIT_INIT_HANDLER::InitializeRepository`: creates the directory and the repository, then seeds the `.gitignore`.
pub fn initialize_repository(path: &Path) -> Result<InitResult, VcsError> {
    if is_repository(path) {
        return Ok(InitResult::AlreadyExists);
    }
    std::fs::create_dir_all(path).map_err(|error| VcsError::Io { path: path.to_path_buf(), error })?;
    Git::new(path).run(&["init", "--quiet"])?;
    ensure_project_gitignore(path);
    Ok(InitResult::Success)
}

/// `LIBGIT_BACKEND::RemoveVCS`: deletes the `.git` directory of the project when `remove_git_directory` is set, and
/// does nothing otherwise. The files of the project stay.
pub fn remove_vcs(project: &Path, remove_git_directory: bool) -> Result<(), String> {
    let git_directory = project.join(".git");
    if remove_git_directory && git_directory.is_dir() {
        std::fs::remove_dir_all(&git_directory).map_err(|error| format!("{}: {error}", git_directory.display()))?;
    }
    Ok(())
}
