// Port of the remote functions of KiCad 10.0.8 common/git/libgit_backend.cpp (`Clone`, `Push`, `PerformFetch`,
// `PerformPull` with its merge, fast-forward, and rebase paths, `ResetToUpstream`, `RebaseOntoUpstream`,
// `SetupRemote`) and of `KIGIT::IsPrivateKeyEncrypted` of common/git/kicad_git_common.cpp.
//
// KiCad runs libgit2 with its own credential callbacks. Here the `git` program runs, and the credential helper of
// the system answers: an SSH agent, the SSH configuration, or `credential.helper`. A command never prompts.

use std::path::Path;
use std::time::Duration;

use super::history::CommitDetails;
use super::{Git, Repo, VcsError};

/// `PullResult`. The variants from `Success` on are the ones that KiCad treats as success.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullResult {
    Conflict,
    DirtyWorkdir,
    MergeFailed,
    Error,
    Success,
    UpToDate,
    FastForward,
}

impl PullResult {
    pub fn name(self) -> &'static str {
        match self {
            PullResult::Conflict => "conflict",
            PullResult::DirtyWorkdir => "dirty_workdir",
            PullResult::MergeFailed => "merge_failed",
            PullResult::Error => "error",
            PullResult::Success => "success",
            PullResult::UpToDate => "up_to_date",
            PullResult::FastForward => "fast_forward",
        }
    }

    pub fn is_success(self) -> bool {
        matches!(self, PullResult::Success | PullResult::UpToDate | PullResult::FastForward)
    }
}

/// The result of a pull or a rebase with KiCad's message when it did not succeed. After a fast-forward `fetched` holds
/// the branch name and every commit of the branch, newest first, as `GIT_PULL_HANDLER::GetFetchResults` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullOutcome {
    pub result: PullResult,
    pub message: String,
    pub fetched: Vec<(String, Vec<CommitDetails>)>,
}

impl PullOutcome {
    fn new(result: PullResult) -> PullOutcome {
        PullOutcome { result, message: String::new(), fetched: Vec::new() }
    }

    fn failed(result: PullResult, message: impl Into<String>) -> PullOutcome {
        PullOutcome { result, message: message.into(), fetched: Vec::new() }
    }
}

/// `PushResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushResult {
    Success,
    NonFastForward,
    Error,
}

impl PushResult {
    pub fn name(self) -> &'static str {
        match self {
            PushResult::Success => "success",
            PushResult::NonFastForward => "non_fast_forward",
            PushResult::Error => "error",
        }
    }
}

/// `KIGIT_COMMON::GIT_CONN_TYPE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnType {
    Https,
    Ssh,
    Local,
}

impl ConnType {
    pub fn from_name(name: &str) -> Option<ConnType> {
        match name {
            "https" => Some(ConnType::Https),
            "ssh" => Some(ConnType::Ssh),
            "local" => Some(ConnType::Local),
            _ => None,
        }
    }
}

/// `KIGIT_COMMON::GetConnType`.
pub fn conn_type(remote: &str) -> ConnType {
    if remote.starts_with("https://") || remote.starts_with("http://") {
        ConnType::Https
    } else if remote.starts_with("ssh://") || remote.starts_with("git@") || remote.starts_with("git+ssh://") || remote.ends_with(".git") {
        ConnType::Ssh
    } else {
        ConnType::Local
    }
}

/// The address that `LIBGIT_BACKEND::SetupRemote` stores for a remote. KiCad also writes the password into an HTTPS
/// address; `password` is not an argument here, because the system credential helper keeps secrets.
pub fn remote_url(url: &str, username: &str, conn_type: ConnType) -> String {
    match conn_type {
        ConnType::Ssh => {
            let prefix = if !url.contains('@') && !username.is_empty() { format!("{username}@") } else { String::new() };
            if let Some(rest) = url.strip_prefix("ssh://") {
                format!("ssh://{prefix}{rest}")
            } else if url.contains(':') {
                format!("{prefix}{url}")
            } else {
                format!("ssh://{prefix}{url}")
            }
        }
        ConnType::Https => {
            let scheme = if url.starts_with("https") { "https://" } else { "http://" };
            let bare = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or(url);
            let user = if username.is_empty() { String::new() } else { format!("{username}@") };
            format!("{scheme}{user}{bare}")
        }
        ConnType::Local => url.to_string(),
    }
}

/// `KIGIT::IsPrivateKeyEncrypted`: whether the text of a private key file needs a passphrase.
pub fn is_private_key_encrypted(key_text: &str) -> bool {
    let lines: Vec<&str> = key_text.split('\n').collect();
    if lines.is_empty() || !lines[0].contains("PRIVATE KEY") {
        return false;
    }
    if lines[0].contains("ENCRYPTED") {
        return true;
    }
    for line in &lines[1..] {
        if line.trim().is_empty() {
            break;
        }
        if line.starts_with("Proc-Type:") && line.contains("ENCRYPTED") {
            return true;
        }
    }
    if !lines[0].contains("OPENSSH PRIVATE KEY") {
        return false;
    }
    let body: String = lines[1..].iter().take_while(|line| !line.starts_with("-----")).copied().collect();
    let Some(raw) = base64_decode(&body) else { return false };
    const MAGIC: &[u8] = b"openssh-key-v1\0";
    if raw.len() < MAGIC.len() + 4 || &raw[..MAGIC.len()] != MAGIC {
        return false;
    }
    let at = MAGIC.len();
    let name_length = u32::from_be_bytes([raw[at], raw[at + 1], raw[at + 2], raw[at + 3]]) as usize;
    if name_length == 0 || raw.len() < at + 4 + name_length {
        return false;
    }
    &raw[at + 4..at + 4 + name_length] != b"none"
}

/// Standard base64 with whitespace skipped, as `wxBase64Decode` with `SkipWS`.
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut bits, mut count) = (0u32, 0);
    for byte in text.bytes().filter(|byte| !byte.is_ascii_whitespace()) {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(out)
}

fn text_of(error: &VcsError) -> String {
    match error {
        VcsError::Git { message, .. } => message.clone(),
        other => other.to_string(),
    }
}

/// The environment of a command that talks to a remote: SSH never asks a question and gives up on a silent server
/// after ten seconds, as the connect timeout of KiCad does; HTTP gives up after thirty seconds without data.
const NETWORK_ENV: [(&str, &str); 1] = [("GIT_SSH_COMMAND", "ssh -o BatchMode=yes -o ConnectTimeout=10")];
const NETWORK_CONFIG: [&str; 4] = ["-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=30"];

fn network(git: &Git, args: &[&str], limit: Duration) -> Result<String, VcsError> {
    let login = super::secrets::address_of(git, args).and_then(|url| super::secrets::login_arguments(&url));
    let mut full: Vec<&str> = NETWORK_CONFIG.to_vec();
    if let Some((config, _)) = &login {
        full.extend(config.iter().map(String::as_str));
    }
    full.extend(args);
    let mut env: Vec<(&str, &str)> = if std::env::var_os("GIT_SSH_COMMAND").is_some() { Vec::new() } else { NETWORK_ENV.to_vec() };
    if let Some((_, variables)) = &login {
        env.extend(variables.iter().map(|(name, value)| (name.as_str(), value.as_str())));
    }
    git.run_with(&full, &env, b"", Some(limit))
}

/// `GIT_CLONE_HANDLER::PerformClone`: creates the directory, then clones into it.
pub fn clone_repository(url: &str, path: &Path, limit: Duration) -> Result<(), String> {
    let path = &std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    std::fs::create_dir_all(path).map_err(|_| format!("Could not create directory '{}'", path.display()))?;
    let target = path.to_string_lossy();
    network(&Git::new(path), &["clone", "--", url, &target], limit).map(drop).map_err(|error| format!("Could not clone repository '{url}' : {}", text_of(&error)))
}

impl Repo {
    fn is_dirty(&self) -> bool {
        self.git().output(&["diff", "--quiet"]).is_ok_and(|output| output.status.code() == Some(1))
    }

    fn default_signature(&self) -> bool {
        let user = self.user_config();
        user.name.as_deref().is_some_and(|name| !name.is_empty()) && user.email.as_deref().is_some_and(|email| !email.is_empty())
    }

    /// `LIBGIT_BACKEND::SetupRemote`: points `origin` at `url`, creating it with the default fetch refspec when the
    /// repository lacks it. An empty address changes nothing.
    pub fn setup_remote(&self, url: &str) -> Result<(), String> {
        if url.is_empty() {
            return Ok(());
        }
        let exists = self.git().succeeds(&["remote", "get-url", "origin"]);
        let args = if exists { ["remote", "set-url", "origin", url] } else { ["remote", "add", "origin", url] };
        self.git().run(&args).map(drop).map_err(|error| format!("Failed to set up remote: {}", text_of(&error)))
    }

    fn remote_exists(&self, name: &str) -> bool {
        self.git().succeeds(&["remote", "get-url", name])
    }

    /// `LIBGIT_BACKEND::PerformFetch`.
    pub fn fetch(&self, limit: Duration) -> Result<(), String> {
        let remote = self.remote_name_or_default();
        if !self.remote_exists(&remote) {
            return Err(format!("Could not lookup remote '{remote}'"));
        }
        network(self.git(), &["fetch", &remote], limit).map(drop).map_err(|error| format!("Could not fetch data from remote '{remote}': {}", text_of(&error)))
    }

    /// The commit that the last fetch marked for merging, as `fetchhead_foreach_cb` finds it; the last marked entry
    /// wins.
    fn fetch_head_merge(&self) -> Option<String> {
        let path = self.git().try_run(&["rev-parse", "--git-path", "FETCH_HEAD"])?;
        let text = std::fs::read_to_string(self.workdir().join(path.trim())).ok()?;
        text.lines().filter(|line| !line.contains("\tnot-for-merge\t")).filter_map(|line| line.split('\t').next()).last().map(str::to_string)
    }

    /// `LIBGIT_BACKEND::PerformPull`: fetches, then fast-forwards, merges, or rebases (when `pull.rebase` is true)
    /// the commit of the upstream branch into the current branch. Without a marked merge commit it falls back to the
    /// remote-tracking branch of the current branch and makes it the upstream.
    pub fn pull(&self, limit: Duration) -> PullOutcome {
        if let Err(message) = self.fetch(limit) {
            return PullOutcome::failed(PullResult::Error, message);
        }
        let mut target = self.fetch_head_merge();
        if target.is_none()
            && let Some(branch) = self.git().try_run(&["symbolic-ref", "-q", "--short", "HEAD"])
        {
            let branch = branch.trim();
            let remote = self.remote_name_or_default();
            if let Some(oid) = self.git().try_run(&["rev-parse", "--verify", "-q", &format!("refs/remotes/{remote}/{branch}")]) {
                let _ = self.git().run(&["branch", &format!("--set-upstream-to={remote}/{branch}"), branch]);
                target = Some(oid.trim().to_string());
            }
        }
        let Some(target) = target else {
            return PullOutcome::failed(PullResult::Error, "Nothing to pull: the remote has no branch matching the current local branch.");
        };
        if self.git().head_is_unborn() {
            return PullOutcome::failed(PullResult::MergeFailed, "Invalid HEAD.  Cannot merge.");
        }
        if self.git().succeeds(&["merge-base", "--is-ancestor", &target, "HEAD"]) {
            return PullOutcome::new(PullResult::UpToDate);
        }
        if self.git().succeeds(&["merge-base", "--is-ancestor", "HEAD", &target]) {
            return self.fast_forward();
        }
        let rebase = self.git().try_run(&["config", "--type=bool", "--get", "pull.rebase"]).is_some_and(|value| value.trim() == "true");
        if rebase { self.handle_rebase(&target) } else { self.handle_merge(&target) }
    }

    /// `LIBGIT_BACKEND::handleFastForward`: moves the branch to the remote-tracking branch of its remote.
    fn fast_forward(&self) -> PullOutcome {
        let Some(branch) = self.git().try_run(&["symbolic-ref", "-q", "HEAD"]) else {
            return PullOutcome::failed(PullResult::Error, "Could not get repository head");
        };
        let branch = branch.trim().to_string();
        let short = branch.strip_prefix("refs/heads/").unwrap_or(&branch).to_string();
        let tracking = format!("refs/remotes/{}/{short}", self.remote_name());
        let Some(oid) = self.git().try_run(&["rev-parse", "--verify", "-q", &tracking]) else {
            return PullOutcome::failed(PullResult::Error, format!("Could not get reference OID for reference '{tracking}'"));
        };
        if self.git().run(&["merge", "--ff-only", "--quiet", oid.trim()]).is_err() {
            return PullOutcome::failed(PullResult::Error, "Failed to perform checkout operation.");
        }
        let commits = self.log(&branch, 1_000_000).unwrap_or_default();
        PullOutcome { result: PullResult::FastForward, message: String::new(), fetched: vec![(branch, commits)] }
    }

    /// `LIBGIT_BACKEND::handleMerge`: a merge commit with the default signature. A conflict restores the state before
    /// the pull.
    fn handle_merge(&self, target: &str) -> PullOutcome {
        if self.is_dirty() {
            return PullOutcome::failed(PullResult::DirtyWorkdir, "Cannot merge: you have unstaged changes. Please commit or stash them before pulling.");
        }
        if !self.default_signature() {
            return PullOutcome::failed(PullResult::MergeFailed, "Could not create a commit signature.  Set user.name and user.email in your git configuration.");
        }
        let branch = self.current_branch_name();
        let message = format!("Merge remote-tracking branch into {branch}");
        let merged = self.git().run(&["-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "merge", "--no-ff", "--no-edit", "-m", &message, target]);
        match merged {
            Ok(_) => PullOutcome::new(PullResult::Success),
            Err(error) => {
                if self.git().succeeds(&["rev-parse", "--verify", "-q", "MERGE_HEAD"]) {
                    let _ = self.git().run(&["reset", "--hard", "HEAD"]);
                    let _ = self.git().run(&["merge", "--abort"]);
                    PullOutcome::new(PullResult::Conflict)
                } else {
                    PullOutcome::failed(PullResult::MergeFailed, format!("Merge failed: {}", text_of(&error)))
                }
            }
        }
    }

    /// `rebaseOnto`: replays the local commits on `onto` with the default signature as the committer.
    fn rebase_onto(&self, onto: &str) -> PullOutcome {
        if !self.default_signature() {
            return PullOutcome::failed(PullResult::Error, "Could not create a commit signature.  Set user.name and user.email in your git configuration.");
        }
        let rebased = self.git().run_with(
            &["-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "rebase", onto],
            &[("GIT_EDITOR", "true"), ("GIT_SEQUENCE_EDITOR", "true")],
            b"",
            None,
        );
        match rebased {
            Ok(_) => PullOutcome::new(PullResult::Success),
            Err(error) => {
                let unmerged = self.git().try_run(&["diff", "--name-only", "--diff-filter=U"]).is_some_and(|names| !names.trim().is_empty());
                let _ = self.git().run(&["rebase", "--abort"]);
                if unmerged {
                    PullOutcome::failed(PullResult::Conflict, "The rebase ran into conflicts.  This is best resolved from a git command line.")
                } else {
                    PullOutcome::failed(PullResult::Error, format!("Rebase failed: {}", text_of(&error)))
                }
            }
        }
    }

    fn handle_rebase(&self, onto: &str) -> PullOutcome {
        if self.is_dirty() {
            return PullOutcome::failed(PullResult::DirtyWorkdir, "Cannot pull with rebase: you have unstaged changes. Please commit or stash them before pulling.");
        }
        self.rebase_onto(onto)
    }

    /// `lookup_upstream_ref`: `refs/remotes/<remote>/<branch>` of the current branch.
    fn upstream_ref(&self) -> Option<String> {
        let branch = self.git().try_run(&["symbolic-ref", "-q", "--short", "HEAD"])?;
        let name = format!("refs/remotes/{}/{}", self.remote_name_or_default(), branch.trim());
        self.git().succeeds(&["rev-parse", "--verify", "-q", &name]).then_some(name)
    }

    /// `LIBGIT_BACKEND::ResetToUpstream`: the branch, the index, and the files become the remote-tracking branch.
    pub fn reset_to_upstream(&self) -> Result<(), String> {
        let Some(upstream) = self.upstream_ref() else { return Err("Could not find the matching remote branch.".to_string()) };
        self.git().run(&["reset", "--hard", &upstream]).map(drop).map_err(|error| format!("Could not reset to the remote branch: {}", text_of(&error)))
    }

    /// `LIBGIT_BACKEND::RebaseOntoUpstream`.
    pub fn rebase_onto_upstream(&self) -> PullOutcome {
        if self.is_dirty() {
            return PullOutcome::failed(PullResult::DirtyWorkdir, "Cannot rebase: you have unstaged changes.  Please commit or stash them first.");
        }
        match self.upstream_ref() {
            Some(upstream) => self.rebase_onto(&upstream),
            None => PullOutcome::failed(PullResult::Error, "Could not find the matching remote branch."),
        }
    }

    /// `LIBGIT_BACKEND::Push`: pushes the current branch to its remote, with a leading `+` when `force` is set. The
    /// first push of a branch makes the remote branch its upstream.
    pub fn push(&self, force: bool, limit: Duration) -> (PushResult, String) {
        let remote = self.remote_name_or_default();
        if !self.remote_exists(&remote) {
            return (PushResult::Error, format!("Could not lookup remote '{remote}'"));
        }
        if self.git().head_is_unborn() {
            return (PushResult::Error, "Could not get repository head".to_string());
        }
        let head = self.git().try_run(&["symbolic-ref", "-q", "HEAD"]).map_or_else(|| "HEAD".to_string(), |name| name.trim().to_string());
        let refspec = format!("{}{head}", if force { "+" } else { "" });
        if let Err(error) = network(self.git(), &["push", &remote, &refspec], limit) {
            let message = text_of(&error);
            let lower = message.to_lowercase();
            let result = if lower.contains("non-fast-forward") || lower.contains("fetch first") || lower.contains("non-fastforwardable") || lower.contains("would not be") {
                PushResult::NonFastForward
            } else {
                PushResult::Error
            };
            return (result, format!("Could not push to remote: {message}"));
        }
        if let Some(branch) = head.strip_prefix("refs/heads/")
            && self.git().try_run(&["rev-parse", "--verify", "-q", "@{upstream}"]).is_none()
        {
            let _ = self.git().run(&["branch", &format!("--set-upstream-to={remote}/{branch}"), branch]);
        }
        (PushResult::Success, String::new())
    }
}
