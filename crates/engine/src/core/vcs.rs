use serde_json::{Value, json};

use crate::vcs::{self, InitResult, Repo, VcsError};

use super::args::{ArgDef, ArgKind, Args};
use super::queries::QueryDef;
use super::{CommandError, Engine};

/// A command on the Git repository of the project. It changes the repository and not the design, so it has no undo
/// and no diff, and a design change that a save has not written is not part of it.
pub struct VcsCommandDef {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgDef],
    pub run: fn(&Engine, &Args) -> Result<Value, CommandError>,
}

const PATHS: ArgDef = ArgDef::new("paths", ArgKind::Texts, "Paths from the root of the repository, with `/` as the separator.");
const MESSAGE: ArgDef = ArgDef::new("message", ArgKind::Text, "The commit message, stored as given.").required();
const AUTHOR_NAME: ArgDef = ArgDef::new("author_name", ArgKind::Text, "The author and committer name. Default: user.name of the Git configuration.");
const AUTHOR_EMAIL: ArgDef = ArgDef::new("author_email", ArgKind::Text, "The author and committer email. Default: user.email of the Git configuration.");

pub static VCS_QUERIES: &[QueryDef] = &[
    QueryDef {
        name: "vcs.repository",
        title: "Repository",
        description: "Returns whether the project is in a Git repository and, if it is, the working directory, the branch, \
                      the upstream branch, the remote, whether the project has changed files, whether the branch has \
                      commits that the upstream branch lacks, the hash of HEAD, the author of the Git configuration, and \
                      the project files in the tree of HEAD.",
        args: &[],
        run: repository,
    },
    QueryDef {
        name: "vcs.status",
        title: "Git status",
        description: "Lists the files of the project with their Git status: current, modified, added (new in the index or \
                      untracked), deleted, conflicted, ahead, or behind, with the libgit2 status bits. Ahead and behind \
                      mark a file that only the local commits or only the upstream commits changed.",
        args: &[ArgDef::new("scope", ArgKind::Text, "`project` lists the project directory; `repository` lists every file.")
            .values(&["project", "repository"])
            .default("\"project\"")],
        run: status,
    },
    QueryDef {
        name: "vcs.log",
        title: "Git log",
        description: "Lists the commits that a revision reaches, newest first, with hash, first line of the message, author, \
                      and author time as seconds and as KiCad prints it (UTC).",
        args: &[
            ArgDef::new("rev", ArgKind::Text, "The branch, tag, or hash to start from.").default("\"HEAD\""),
            ArgDef::new("limit", ArgKind::Integer, "The largest number of commits to list.").default("50"),
        ],
        run: log,
    },
    QueryDef {
        name: "vcs.diff",
        title: "Git diff",
        description: "Returns the changed files with their change letter (A, M, D, T, U) and the patch. With no revision it \
                      compares the working directory with the index; `staged` compares the index with HEAD; `from` and `to` \
                      compare two revisions, and `from` alone compares it with the working directory.",
        args: &[
            ArgDef::new("staged", ArgKind::Json, "true to compare the index with HEAD.").default("false"),
            ArgDef::new("from", ArgKind::Text, "The older revision."),
            ArgDef::new("to", ArgKind::Text, "The newer revision."),
            ArgDef::new("paths", ArgKind::Texts, "Only these paths, from the root of the repository."),
        ],
        run: diff,
    },
    QueryDef {
        name: "vcs.branches",
        title: "Branches",
        description: "Lists the local branches as the branch menu of the project tree does: the current branch first, then \
                      the others from the newest tip to the oldest. A branch with the tip time of an earlier one is left out.",
        args: &[],
        run: branches,
    },
    QueryDef {
        name: "vcs.changes",
        title: "Commit candidates",
        description: "Lists the files that the commit dialog of the project tree offers, with their libgit2 status bits: \
                      changed files of the project without lock, backup, and ignored files. With `amend`, the files of \
                      the last commit join the list.",
        args: &[ArgDef::new("amend", ArgKind::Json, "true for the amend dialog.").default("false")],
        run: changes,
    },
];

pub static VCS_COMMANDS: &[VcsCommandDef] = &[
    VcsCommandDef {
        name: "vcs.init",
        title: "Initialize repository",
        description: "Creates a Git repository in the project directory and seeds its .gitignore with the paths that KiCad \
                      generates. Returns already_exists when the directory is a repository.",
        args: &[],
        run: init,
    },
    VcsCommandDef {
        name: "vcs.add",
        title: "Add to index",
        description: "Stages files, ignored files too. A path that the index holds already is skipped, and a missing file or \
                      a directory fails.",
        args: &[PATHS.required()],
        run: add,
    },
    VcsCommandDef {
        name: "vcs.remove_from_index",
        title: "Remove from index",
        description: "Takes files out of the index and keeps them on disk. A path that the index lacks is skipped.",
        args: &[PATHS.required()],
        run: remove_from_index,
    },
    VcsCommandDef {
        name: "vcs.commit",
        title: "Commit",
        description: "Stages the files, then commits the whole index on HEAD. A file that does not exist on disk fails, as \
                      in KiCad; stage a deletion with vcs.remove_from_index.",
        args: &[PATHS, MESSAGE, AUTHOR_NAME, AUTHOR_EMAIL],
        run: commit,
    },
    VcsCommandDef {
        name: "vcs.amend",
        title: "Amend commit",
        description: "Replaces the last commit. With no files it keeps the tree of the commit and discards the index. With \
                      files its tree is the tree of the parent commit plus these files; a file that does not exist is removed.",
        args: &[PATHS, MESSAGE, AUTHOR_NAME, AUTHOR_EMAIL],
        run: amend,
    },
    VcsCommandDef {
        name: "vcs.branch",
        title: "Create branch",
        description: "Creates a branch at HEAD and stays on the current branch.",
        args: &[ArgDef::new("name", ArgKind::Text, "The new branch name.").required()],
        run: branch,
    },
    VcsCommandDef {
        name: "vcs.switch",
        title: "Switch branch",
        description: "Checks out a branch, tag, or remote branch without overwriting local changes. A remote branch gets a \
                      local branch of the same name.",
        args: &[ArgDef::new("name", ArgKind::Text, "The branch, tag, or remote branch.").required()],
        run: switch,
    },
    VcsCommandDef {
        name: "vcs.revert",
        title: "Revert files",
        description: "Replaces files with their content in HEAD, on disk and in the index. With no path, every tracked file.",
        args: &[PATHS],
        run: revert,
    },
];

pub fn find_vcs_command(name: &str) -> Option<&'static VcsCommandDef> {
    VCS_COMMANDS.iter().find(|def| def.name == name)
}

fn refused(error: impl std::fmt::Display) -> CommandError {
    CommandError::Refused(error.to_string())
}

fn repo(engine: &Engine) -> Result<Repo, CommandError> {
    Repo::discover(&engine.design().dir).map_err(|error| match error {
        VcsError::NotRepository(_) => CommandError::Refused("the project directory is not in a Git repository; vcs.init creates one".to_string()),
        other => refused(other),
    })
}

fn flag(args: &Args, name: &str) -> Result<bool, CommandError> {
    match args.json(name) {
        Value::Bool(value) => Ok(*value),
        other => Err(CommandError::argument(name, format!("expected true or false, found {other}"))),
    }
}

fn file_json(path: &str, status: &str, flags: u32) -> Value {
    json!({ "path": path, "status": status, "flags": flags })
}

fn repository(engine: &Engine, _: &Args) -> Result<Value, CommandError> {
    let Ok(repo) = Repo::discover(&engine.design().dir) else {
        return Ok(json!({ "repository": false, "directory": engine.design().dir.to_string_lossy() }));
    };
    let user = repo.user_config();
    Ok(json!({
        "repository": true,
        "workdir": repo.workdir().to_string_lossy().replace('\\', "/"),
        "project_prefix": repo.prefix(),
        "branch": repo.current_branch_name(),
        "upstream": repo.upstream_shorthand(),
        "remote": repo.remote_name(),
        "has_remote": repo.has_push_and_pull_remote(),
        "has_changes": repo.has_changed_files(),
        "has_local_commits": repo.has_local_commits(),
        "head": repo.current_hash(false),
        "author": { "name": user.name, "email": user.email },
        "projects": repo.project_dirs(),
    }))
}

fn status(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let repo = repo(engine)?;
    let pathspec = if args.text("scope") == "project" { repo.prefix() } else { "" };
    let mut files = repo.file_status(pathspec).map_err(refused)?;
    let different = repo.different_files();
    vcs::update_remote_status(&different.ahead, &different.behind, &mut files);
    let files: Vec<Value> = files.values().map(|file| file_json(&file.path, file.status.name(), file.flags)).collect();
    Ok(json!({ "branch": repo.current_branch_name(), "upstream": repo.upstream_shorthand(), "files": files }))
}

fn log(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let repo = repo(engine)?;
    let limit = args.int("limit").max(0) as usize;
    let commits = repo.log(args.text("rev"), limit).map_err(refused)?;
    let commits: Vec<Value> = commits
        .iter()
        .map(|commit| json!({ "hash": commit.sha, "first_line": commit.first_line, "author": commit.author, "date": commit.date, "date_text": commit.date_text }))
        .collect();
    Ok(json!({ "commits": commits }))
}

fn diff(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let repo = repo(engine)?;
    let (files, patch) = repo.diff(args.opt_text("from"), args.opt_text("to"), flag(args, "staged")?, args.texts("paths")).map_err(refused)?;
    let files: Vec<Value> = files.iter().map(|(path, change)| json!({ "path": path, "change": change })).collect();
    Ok(json!({ "files": files, "patch": patch }))
}

fn branches(engine: &Engine, _: &Args) -> Result<Value, CommandError> {
    let repo = repo(engine)?;
    Ok(json!({ "current": repo.current_branch_name(), "branches": repo.branch_names() }))
}

fn changes(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let repo = repo(engine)?;
    let name = engine.project.as_ref().map_or("", |project| project.name.as_str());
    let files = repo.commit_candidates(name, flag(args, "amend")?).map_err(refused)?;
    let files: Vec<Value> = files.iter().map(|(path, flags)| file_json(path, vcs::convert_status(*flags).name(), *flags)).collect();
    Ok(json!({ "files": files }))
}

fn init(engine: &Engine, _: &Args) -> Result<Value, CommandError> {
    let result = vcs::initialize_repository(&engine.design().dir).map_err(refused)?;
    Ok(json!({ "result": result.name(), "success": result == InitResult::Success }))
}

fn index_change(change: vcs::IndexChange) -> Value {
    json!({ "done": change.done, "skipped": change.skipped, "failed": change.failed })
}

fn add(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    Ok(index_change(repo(engine)?.add_to_index(args.texts("paths"))))
}

fn remove_from_index(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    Ok(index_change(repo(engine)?.remove_from_index(args.texts("paths"))))
}

fn author(repo: &Repo, args: &Args) -> (String, String) {
    let user = repo.user_config();
    let pick = |name: &str, configured: Option<String>| args.opt_text(name).map(str::to_string).or(configured).unwrap_or_default();
    (pick("author_name", user.name), pick("author_email", user.email))
}

fn committed(repo: &Repo) -> Value {
    json!({ "head": repo.current_hash(false), "branch": repo.current_branch_name() })
}

fn commit(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let repo = repo(engine)?;
    let (name, email) = author(&repo, args);
    repo.commit(args.texts("paths"), args.text("message"), &name, &email).map_err(refused)?;
    Ok(committed(&repo))
}

fn amend(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let repo = repo(engine)?;
    let (name, email) = author(&repo, args);
    repo.amend(args.texts("paths"), args.text("message"), &name, &email).map_err(refused)?;
    Ok(committed(&repo))
}

fn branch(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let repo = repo(engine)?;
    repo.create_branch(args.text("name")).map_err(refused)?;
    Ok(json!({ "branch": args.text("name") }))
}

fn switch(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let repo = repo(engine)?;
    repo.switch_to_branch(args.text("name")).map_err(refused)?;
    Ok(json!({ "branch": repo.current_branch_name(), "head": repo.current_hash(false) }))
}

fn revert(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    repo(engine)?.revert(args.texts("paths")).map_err(refused)?;
    Ok(json!({}))
}
