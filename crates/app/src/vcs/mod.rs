// Port of KiCad 10.0.8 kicad/project_tree_pane.cpp (the Version Control menu, its handlers and the tree's Git status),
// common/dialogs/git/dialog_git_commit.cpp, dialog_git_switch.cpp and kicad/local_history_pane.cpp: the state of
// Kelvin's version control panel and the Git calls behind it.

mod panel;
pub mod scenes;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use kelvin_engine::core::{VcsProject, vcs_call};
use kelvin_engine::vcs::{flags, git_enabled, integration_disabled, set_integration_disabled};
use rune::TextEdit;
use serde_json::{Value, json};

pub use panel::{branch_pill, view};

use crate::shell::State;

/// What the panel shows below its header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Changes,
    Branches,
    Remote,
}

/// A file that the commit offers (`vcs.changes`), with KiCad's status word and whether KiCad's commit dialog checks
/// it: a file whose change is in the index.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub path: String,
    pub status: &'static str,
    pub staged: bool,
}

/// A snapshot of the local history (`vcs.history`).
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub hash: String,
    pub title: String,
    pub when: String,
    pub files: u64,
}

/// A branch of the switch list (`all` of `vcs.branches`): its name, the first line and the time of its tip, and
/// whether it is a remote branch.
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    pub name: String,
    pub line: String,
    pub when: String,
    pub remote: bool,
}

/// The Git status of a project file, as the project tree marks it. `Current` is `GIT_STATUS_CURRENT`, KiCad's check mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Modified,
    Added,
    Deleted,
    Conflicted,
    Ahead,
    Behind,
    Untracked,
    Current,
}

/// What the panel knows of the repository after its last refresh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub repository: bool,
    pub prefix: String,
    pub branch: String,
    pub upstream: String,
    pub remote_url: String,
    pub has_remote: bool,
    pub has_local_commits: bool,
    pub has_head: bool,
    pub author_name: String,
    pub author_email: String,
    pub changes: Vec<Change>,
    pub branches: Vec<String>,
    pub all_branches: Vec<Branch>,
    pub last_message: String,
    pub snapshots: Vec<Snapshot>,
    pub marks: BTreeMap<String, Mark>,
    /// `m_Git.enableGit` is off: KiCad binds no repository and shows no Version Control menu.
    pub git_off: bool,
    /// `m_GitIntegrationDisabled` of the project's local settings: KiCad binds no repository, and the menu offers
    /// "Enable Git Integration".
    pub integration_disabled: bool,
}

/// The result of a command, shown at the top of the panel until the next command. `force_push` marks a push that
/// the remote rejected as diverged, which KiCad answers with its "Force Push?" question.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub ok: bool,
    pub text: String,
    pub force_push: bool,
}

/// What the shell does after a command: nothing more, read the design again from its files, or clear the commit
/// form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum After {
    Nothing,
    Reload,
    ClearCommit,
}

struct Done {
    outcome: Option<Outcome>,
    info: Result<Info, String>,
    after: After,
}

pub struct Vcs {
    pub open: bool,
    pub section: Section,
    pub info: Option<Info>,
    pub load_error: Option<String>,
    pub busy: Option<String>,
    pub outcome: Option<Outcome>,
    pub message: TextEdit,
    pub author: TextEdit,
    pub amend: bool,
    pub toggled: BTreeMap<String, bool>,
    pub new_branch: TextEdit,
    pub remote_url: TextEdit,
    pub remote_user: TextEdit,
    job: Option<Receiver<Done>>,
}

impl Default for Vcs {
    fn default() -> Vcs {
        Vcs {
            open: false,
            section: Section::Changes,
            info: None,
            load_error: None,
            busy: None,
            outcome: None,
            message: TextEdit::new(""),
            author: TextEdit::new(""),
            amend: false,
            toggled: BTreeMap::new(),
            new_branch: TextEdit::new(""),
            remote_url: TextEdit::new(""),
            remote_user: TextEdit::new(""),
            job: None,
        }
    }
}

impl Info {
    /// Whether the upstream branch holds the last commit, so that an amend rewrites published history: the check of
    /// `onGitAmendCommit`, HEAD equal to the upstream or an ancestor of it.
    pub fn head_published(&self) -> bool {
        self.has_head && !self.upstream.is_empty() && !self.has_local_commits
    }
}

impl Vcs {
    /// Whether the commit takes `change`: the user's choice, or KiCad's default of the files in the index.
    pub fn checked(&self, change: &Change) -> bool {
        self.toggled.get(&change.path).copied().unwrap_or(change.staged)
    }

    pub fn selected(&self) -> Vec<String> {
        self.info.iter().flat_map(|info| &info.changes).filter(|change| self.checked(change)).map(|change| change.path.clone()).collect()
    }

    /// Why the commit button is off, in the words of KiCad's commit dialog, or `None` when a commit can run.
    pub fn commit_block(&self) -> Option<&'static str> {
        if self.message.text.trim().is_empty() {
            Some("Commit message cannot be empty")
        } else if !self.amend && self.selected().is_empty() {
            Some("Select at least one file to commit")
        } else {
            None
        }
    }
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

fn call(project: &VcsProject, name: &str, args: Value) -> Result<Value, String> {
    vcs_call(Some(project), name, &args).map_err(|error| error.to_string())
}

/// The status word of KiCad's commit dialog.
fn status_word(bits: u32) -> &'static str {
    if bits & (flags::INDEX_NEW | flags::WT_NEW) != 0 {
        "New"
    } else if bits & (flags::INDEX_MODIFIED | flags::WT_MODIFIED) != 0 {
        "Modified"
    } else {
        "Deleted"
    }
}

fn mark(status: &str) -> Option<Mark> {
    match status {
        "modified" => Some(Mark::Modified),
        "added" => Some(Mark::Added),
        "deleted" => Some(Mark::Deleted),
        "conflicted" => Some(Mark::Conflicted),
        "ahead" => Some(Mark::Ahead),
        "behind" => Some(Mark::Behind),
        "untracked" => Some(Mark::Untracked),
        "current" => Some(Mark::Current),
        _ => None,
    }
}

/// The time column of `LOCAL_HISTORY_PANE::RefreshHistory`: moments, minutes up to 90, hours up to a day, then the
/// date.
fn when(date: i64, now: i64, date_text: &str) -> String {
    let minutes = (now - date) / 60;
    match minutes {
        ..1 => "Moments ago".to_owned(),
        1..91 => format!("{minutes} minutes ago"),
        _ if minutes / 60 < 24 => format!("{} hours ago", minutes / 60),
        _ => date_text.to_owned(),
    }
}

/// Reads everything the panel shows. A repository with no commit yet has no log; that is not an error.
fn load(project: &VcsProject, amend: bool) -> Result<Info, String> {
    if !git_enabled() {
        return Ok(Info { git_off: true, ..Info::default() });
    }
    if integration_disabled(&project.dir, &project.name) {
        return Ok(Info { integration_disabled: true, ..Info::default() });
    }
    let repo = call(project, "vcs.repository", json!({}))?;
    if repo["repository"] != true {
        return Ok(Info::default());
    }
    let changes = call(project, "vcs.changes", json!({ "amend": amend }))?;
    let changes = changes["files"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|file| {
            let bits = file["flags"].as_u64().unwrap_or(0) as u32;
            Change {
                path: text(file, "path"),
                status: status_word(bits),
                staged: bits & (flags::INDEX_NEW | flags::INDEX_MODIFIED | flags::INDEX_DELETED) != 0,
            }
        })
        .collect();
    let branches = call(project, "vcs.branches", json!({}))?;
    let status = call(project, "vcs.status", json!({}))?;
    let marks = status["files"].as_array().into_iter().flatten().filter_map(|file| Some((text(file, "path"), mark(file["status"].as_str()?)?))).collect();
    let last = call(project, "vcs.log", json!({ "limit": 1 })).ok();
    let history = call(project, "vcs.history", json!({}))?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let snapshots = history["snapshots"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|snapshot| Snapshot {
            hash: text(snapshot, "hash"),
            title: text(snapshot, "summary"),
            when: when(snapshot["date"].as_i64().unwrap_or(0), now, &text(snapshot, "date_text")),
            files: snapshot["files_changed"].as_u64().unwrap_or(0),
        })
        .collect();
    let last_commit = last.as_ref().and_then(|log| log["commits"].get(0));
    Ok(Info {
        repository: true,
        prefix: text(&repo, "project_prefix"),
        branch: text(&repo, "branch"),
        upstream: text(&repo, "upstream"),
        remote_url: text(&repo, "remote_url"),
        has_remote: repo["has_remote"] == true,
        has_local_commits: repo["has_local_commits"] == true,
        has_head: last_commit.is_some(),
        author_name: text(&repo["author"], "name"),
        author_email: text(&repo["author"], "email"),
        changes,
        branches: branches["branches"].as_array().into_iter().flatten().filter_map(|b| b.as_str().map(str::to_owned)).collect(),
        all_branches: branches["all"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|branch| Branch {
                name: text(branch, "name"),
                line: text(branch, "message").lines().next().unwrap_or_default().to_owned(),
                when: when(branch["date"].as_i64().unwrap_or(0), now, &text(branch, "date_text")),
                remote: branch["remote"] == true,
            })
            .collect(),
        last_message: last_commit.map(|commit| text(commit, "message")).unwrap_or_default(),
        snapshots,
        marks,
        git_off: false,
        integration_disabled: false,
    })
}

/// The commands whose success rewrites project files, after which the open design is read again.
const REWRITES: &[&str] = &["vcs.switch", "vcs.pull", "vcs.revert", "vcs.reset_to_upstream", "vcs.rebase", "vcs.history_restore"];

/// The sentence that reports a command's result.
fn report(name: &str, result: &Value) -> Outcome {
    let ok = result.get("success").is_none_or(|success| success == true);
    let message = text(result, "message");
    let text = match (name, ok) {
        ("vcs.push", true) => format!("Pushed to {}.", text(result, "upstream")),
        ("vcs.pull", true) if result["result"] == "up_to_date" => "Already up to date.".to_owned(),
        ("vcs.pull", true) => "Pulled.".to_owned(),
        ("vcs.init", _) if result["result"] == "already_exists" => "The project is already in a Git repository.".to_owned(),
        ("vcs.init", true) => "The project is now in a Git repository.".to_owned(),
        ("vcs.commit" | "vcs.amend", _) => format!("Committed to {}.", text(result, "branch")),
        ("vcs.switch", _) => format!("Switched to {}.", text(result, "branch")),
        ("vcs.branch", _) => format!("Created {}.", text(result, "branch")),
        ("vcs.remote", _) => format!("The default remote is {}.", text(result, "origin")),
        ("vcs.history_restore", _) => "Restored the snapshot. A snapshot before the restore keeps the files it replaced.".to_owned(),
        ("vcs.history_snapshot", _) => "Snapshot taken.".to_owned(),
        (_, false) if !message.is_empty() => message,
        (_, false) => format!("{name} did not succeed: {}.", text(result, "result")),
        _ => "Done.".to_owned(),
    };
    Outcome { ok, text, force_push: false }
}

/// The question of `onGitPushProject` after a push that the remote rejects as not a fast-forward.
fn diverged(upstream: &str) -> Outcome {
    let upstream = if upstream.is_empty() { "the remote" } else { upstream };
    let text = format!(
        "Push rejected: your local branch and {upstream} have diverged. This usually happens after amending or rewriting a commit that was already pushed. Force push to overwrite the remote? Anyone who already pulled the previous version will need to reset their copy."
    );
    Outcome { ok: false, text, force_push: true }
}

impl State {
    fn vcs_project(&self) -> Option<VcsProject> {
        self.engine.as_ref().map(VcsProject::of)
    }

    /// Runs `job` off the interface thread, then reads the repository again. A headless run (`--snap`) runs it at
    /// once, so that a snapshot shows its result.
    fn vcs_spawn(&mut self, busy: Option<String>, job: impl FnOnce(&VcsProject) -> (Option<Outcome>, After) + Send + 'static) {
        let Some(project) = self.vcs_project() else { return };
        let amend = self.vcs.amend;
        let (send, receive) = channel();
        let work = move || {
            let (outcome, after) = job(&project);
            let _ = send.send(Done { outcome, info: load(&project, amend), after });
        };
        self.vcs.busy = busy;
        self.vcs.job = Some(receive);
        if rune::is_headless() {
            work();
            self.vcs_take();
            return;
        }
        let waker = self.waker.clone();
        std::thread::Builder::new()
            .name("kelvin-vcs".into())
            .spawn(move || {
                work();
                if let Some(waker) = waker {
                    waker();
                }
            })
            .expect("the version control thread starts");
    }

    /// Reads the repository again, keeping what the panel shows until the answer comes.
    pub fn vcs_refresh(&mut self) {
        if self.vcs.job.is_none() {
            self.vcs_spawn(None, |_| (None, After::Nothing));
        }
    }

    /// Runs a Git command (`VCS_COMMANDS`) with `busy` as the progress label.
    pub fn vcs_run(&mut self, name: &'static str, args: Value, busy: impl Into<String>) {
        if self.vcs.job.is_some() {
            return;
        }
        self.vcs.outcome = None;
        let forced = args["force"] == true;
        self.vcs_spawn(Some(busy.into()), move |project| match call(project, name, args) {
            Ok(result) => {
                let outcome = match name {
                    "vcs.push" if !forced && result["result"] == "non_fast_forward" => diverged(&text(&result, "upstream")),
                    _ => report(name, &result),
                };
                let after = match (outcome.ok, name) {
                    (true, "vcs.commit" | "vcs.amend") => After::ClearCommit,
                    (true, _) if REWRITES.contains(&name) => After::Reload,
                    _ => After::Nothing,
                };
                (Some(outcome), after)
            }
            Err(error) => (Some(Outcome { ok: false, text: error, force_push: false }), After::Nothing),
        });
    }

    /// Takes the answer of the version control thread. Called from the shell's poll.
    pub fn vcs_take(&mut self) -> bool {
        let Some(job) = &self.vcs.job else { return false };
        let done = match job.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Done { outcome: Some(Outcome { ok: false, text: "The version control thread stopped.".into(), force_push: false }), info: Err(String::new()), after: After::Nothing }
            }
        };
        self.vcs.job = None;
        self.vcs.busy = None;
        if done.after == After::ClearCommit {
            self.vcs.message = TextEdit::new("");
            self.vcs.toggled.clear();
            self.vcs.amend = false;
        }
        if done.outcome.is_some() {
            self.vcs.outcome = done.outcome;
        }
        match done.info {
            Ok(info) => {
                self.vcs.load_error = None;
                if self.vcs.author.text.is_empty() && !info.author_name.is_empty() {
                    self.vcs.author = TextEdit::new(format!("{} <{}>", info.author_name, info.author_email));
                }
                self.vcs.info = Some(info);
            }
            Err(error) if !error.is_empty() => self.vcs.load_error = Some(error),
            Err(_) => {}
        }
        if done.after == After::Reload {
            self.reopen();
        }
        true
    }

    /// Opens the panel on `section`. The remote form starts from the default remote, as KiCad's repository dialog
    /// does.
    pub fn vcs_open_section(&mut self, section: Section) {
        if section == Section::Remote {
            let url = self.vcs.info.as_ref().map(|info| info.remote_url.clone()).unwrap_or_default();
            self.vcs.remote_url = TextEdit::new(url);
        }
        self.vcs.open = true;
        self.vcs.section = section;
    }

    pub fn vcs_toggle(&mut self, section: Section) {
        let same = self.vcs.open && self.vcs.section == section;
        self.vcs.open = !same;
        self.vcs.section = section;
        if self.vcs.open {
            self.vcs_refresh();
        }
    }

    /// Commits the checked files with the message and the author of the panel, or amends the last commit.
    pub fn vcs_commit(&mut self) {
        if self.vcs.commit_block().is_some() {
            return;
        }
        let (name, email) = author_parts(&self.vcs.author.text);
        let command = if self.vcs.amend { "vcs.amend" } else { "vcs.commit" };
        let mut args = json!({ "paths": self.vcs.selected(), "message": self.vcs.message.text });
        for (key, value) in [("author_name", name), ("author_email", email)] {
            if !value.is_empty() {
                args[key] = Value::String(value);
            }
        }
        self.vcs_run(command, args, if self.vcs.amend { "Amending the last commit" } else { "Committing" });
    }

    pub fn vcs_set_amend(&mut self, amend: bool) {
        self.vcs.amend = amend;
        if amend && self.vcs.message.text.is_empty() {
            let last = self.vcs.info.as_ref().map(|info| info.last_message.clone()).unwrap_or_default();
            self.vcs.message = TextEdit::new(last);
        }
        self.vcs.toggled.clear();
        self.vcs_refresh();
    }

    /// `onGitRemoveVCS`: flips the project's `git.integration_disabled`, then reads the repository again. KiCad releases
    /// the repository when the integration goes off and binds it again when it comes on.
    pub fn vcs_toggle_integration(&mut self) {
        let Some(project) = self.vcs_project() else { return };
        let disabled = integration_disabled(&project.dir, &project.name);
        if let Err(error) = set_integration_disabled(&project.dir, &project.name, !disabled) {
            self.vcs.outcome = Some(Outcome { ok: false, text: error, force_push: false });
        }
        self.vcs_refresh();
    }

    /// Switches to `name`, creating the branch first when it does not exist, as KiCad's switch dialog does.
    pub fn vcs_switch(&mut self, name: String) {
        let exists = self.vcs.info.as_ref().is_some_and(|info| info.all_branches.iter().any(|branch| branch.name == name));
        let busy = format!("Switching to {name}");
        if exists {
            self.vcs_run("vcs.switch", json!({ "name": name }), busy);
            return;
        }
        self.vcs.outcome = None;
        self.vcs.new_branch = TextEdit::new("");
        self.vcs_spawn(Some(busy), move |project| {
            let result = call(project, "vcs.branch", json!({ "name": name })).and_then(|_| call(project, "vcs.switch", json!({ "name": name })));
            match result {
                Ok(result) => (Some(report("vcs.switch", &result)), After::Reload),
                Err(error) => (Some(Outcome { ok: false, text: error, force_push: false }), After::Nothing),
            }
        });
    }
}

/// `DIALOG_GIT_COMMIT::GetAuthorName` and `GetAuthorEmail`: the name before `<`, the email between `<` and `>`.
pub fn author_parts(author: &str) -> (String, String) {
    let name = author.find('<').map_or("", |at| author[..at].trim());
    let email = match (author.find('<'), author.find('>')) {
        (Some(start), Some(end)) if start < end => author[start + 1..end].trim(),
        _ => "",
    };
    (name.to_owned(), email.to_owned())
}

/// A row of the Version Control menu of the project tree: KiCad's label and help, and whether it is enabled.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuRow {
    pub label: String,
    pub help: &'static str,
    pub enabled: bool,
    pub action: MenuAction,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuAction {
    Initialize,
    Remote,
    CommitProject,
    Amend,
    Push,
    Pull,
    CommitFile(String),
    SwitchTo(String),
    SwitchOther,
    ToggleIntegration,
}

/// The project tree's Git status mark of `path` and the rows of its Version Control menu, as
/// `PROJECT_TREE_PANE::onRight` builds them: no rows when `enableGit` is off. `path` is relative to the root of the
/// repository, with `/`. KiCad nests the branches in a "Switch to Branch" submenu; the menu here has one level, so the
/// branches stand in the list after Commit File.
pub fn tree_entry(s: &State, path: &Path) -> (Option<Mark>, Vec<MenuRow>) {
    let none = Info::default();
    let info = s.vcs.info.as_ref().unwrap_or(&none);
    if info.git_off {
        return (None, Vec::new());
    }
    let key = path.to_string_lossy().replace('\\', "/");
    let has_repo = info.repository;
    let can_commit = !info.changes.is_empty();
    let can_fetch = has_repo && info.has_remote;
    let (push, pull) = if info.upstream.is_empty() || info.branch.is_empty() {
        ("Push".to_owned(), "Pull".to_owned())
    } else {
        (format!("Push {} to {}", info.branch, info.upstream), format!("Pull from {}", info.upstream))
    };
    let row = |label: &str, help: &'static str, enabled: bool, action: MenuAction| MenuRow { label: label.to_owned(), help, enabled, action };
    let mut rows = vec![
        row("Add Project to Version Control...", "Initialize a new repository", !has_repo, MenuAction::Initialize),
        row("Configure Default Remote...", "Set or change the default remote URL and credentials", has_repo, MenuAction::Remote),
        row("Commit Project...", "Commit changes to the local repository", can_commit, MenuAction::CommitProject),
        row("Amend Last Commit...", "Rewrite the most recent commit on the current branch", has_repo && info.has_head, MenuAction::Amend),
        row(&push, "Push committed local changes to remote repository", can_fetch && info.has_local_commits, MenuAction::Push),
        row(&pull, "Pull changes from remote repository into local", can_fetch, MenuAction::Pull),
        row("Commit File...", "Commit changes to the local repository", can_commit, MenuAction::CommitFile(key.clone())),
    ];
    rows.extend(info.branches.iter().skip(1).take(5).map(|branch| row(branch, "Switch to a different branch", has_repo, MenuAction::SwitchTo(branch.clone()))));
    rows.push(row("Other...", "Switch to a different branch", has_repo, MenuAction::SwitchOther));
    let (toggle, help) = if info.integration_disabled {
        ("Enable Git Integration", "Re-enable Git integration for this project")
    } else {
        ("Disable Git Integration", "Disable Git integration for this project")
    };
    rows.push(row(toggle, help, has_repo || info.integration_disabled, MenuAction::ToggleIntegration));
    (info.marks.get(&key).copied(), rows)
}

/// Runs a row of the Version Control menu: the panel opens on the part that does the job.
pub fn run_menu(s: &mut State, action: MenuAction) {
    match action {
        MenuAction::Initialize => s.vcs_run("vcs.init", json!({}), "Adding the project to version control"),
        MenuAction::Remote => open_on(s, Section::Remote),
        MenuAction::CommitProject => open_on(s, Section::Changes),
        MenuAction::Amend => {
            open_on(s, Section::Changes);
            s.vcs_set_amend(true);
        }
        MenuAction::Push => s.vcs_run("vcs.push", json!({}), "Pushing"),
        MenuAction::Pull => s.vcs_run("vcs.pull", json!({}), "Pulling"),
        MenuAction::CommitFile(path) => {
            open_on(s, Section::Changes);
            let paths: Vec<String> = s.vcs.info.iter().flat_map(|info| &info.changes).map(|change| change.path.clone()).collect();
            s.vcs.toggled = paths.into_iter().map(|p| (p.clone(), p == path)).collect();
        }
        MenuAction::SwitchTo(branch) => s.vcs_switch(branch),
        MenuAction::SwitchOther => open_on(s, Section::Branches),
        MenuAction::ToggleIntegration => s.vcs_toggle_integration(),
    }
}

fn open_on(s: &mut State, section: Section) {
    s.vcs_open_section(section);
    s.vcs_refresh();
}

#[cfg(test)]
mod tests {
    use super::{author_parts, when};

    #[test]
    fn a_snapshot_time_reads_as_the_local_history_pane_writes_it() {
        assert_eq!(when(1_000, 1_030, "d"), "Moments ago");
        assert_eq!(when(0, 60, "d"), "1 minutes ago");
        assert_eq!(when(0, 90 * 60 + 59, "d"), "90 minutes ago");
        assert_eq!(when(0, 91 * 60, "d"), "1 hours ago");
        assert_eq!(when(0, 24 * 3600 - 1, "d"), "23 hours ago");
        assert_eq!(when(0, 24 * 3600, "2026-11-19"), "2026-11-19");
    }

    #[test]
    fn the_author_field_splits_as_kicad_reads_it() {
        assert_eq!(author_parts("Ada Lovelace <ada@example.com>"), ("Ada Lovelace".into(), "ada@example.com".into()));
        assert_eq!(author_parts("Ada"), (String::new(), String::new()));
        assert_eq!(author_parts("Ada >x< y"), ("Ada >x".into(), String::new()));
    }
}
