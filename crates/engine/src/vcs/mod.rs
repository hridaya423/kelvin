mod branch;
mod history;
mod index;
mod init;
mod status;
#[cfg(test)]
mod tests;

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

pub use branch::SwitchError;
pub use history::{CommitDetails, DifferentFiles, format_commit_date};
pub use index::{CommitError, IndexChange, UserConfig};
pub use init::{InitResult, initialize_repository, is_repository};
pub use status::{FileStatus, GitStatus, convert_status, flags, update_remote_status};

#[derive(Debug)]
pub enum VcsError {
    Launch(std::io::Error),
    Git { command: String, code: Option<i32>, message: String },
    NotRepository(PathBuf),
    Io { path: PathBuf, error: std::io::Error },
}

impl fmt::Display for VcsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VcsError::Launch(error) => write!(f, "the git program did not start: {error}"),
            VcsError::Git { command, code, message } => match code {
                Some(code) => write!(f, "git {command} failed with exit code {code}: {message}"),
                None => write!(f, "git {command} was stopped: {message}"),
            },
            VcsError::NotRepository(path) => write!(f, "{} is not inside a Git repository", path.display()),
            VcsError::Io { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for VcsError {}

/// The `git` program run in one directory. Every call sets the environment so that git never prompts, never writes
/// the index for a read, and treats a path argument as a literal path, as libgit2 does.
#[derive(Debug, Clone)]
pub struct Git {
    dir: PathBuf,
}

impl Git {
    pub fn new(dir: &Path) -> Git {
        Git { dir: dir.to_path_buf() }
    }

    pub(crate) fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(&self.dir)
            .args(["-c", "core.quotepath=false"])
            .args(args)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_LITERAL_PATHSPECS", "1")
            .env("LC_ALL", "C")
            .stdin(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        command
    }

    /// Runs git and returns its output whatever the exit code is.
    pub(crate) fn output(&self, args: &[&str]) -> Result<Output, VcsError> {
        self.command(args).output().map_err(VcsError::Launch)
    }

    /// Runs git and returns standard output as text. A non-zero exit code is an error that carries standard error.
    pub fn run(&self, args: &[&str]) -> Result<String, VcsError> {
        self.run_with(args, &[], b"")
    }

    /// `run` with more environment variables and text on standard input.
    pub(crate) fn run_with(&self, args: &[&str], env: &[(&str, &str)], input: &[u8]) -> Result<String, VcsError> {
        use std::io::Write;
        let mut child = self.command(args);
        child.envs(env.iter().copied()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = child.spawn().map_err(VcsError::Launch)?;
        let mut stdin = child.stdin.take().expect("standard input is piped");
        let input = input.to_vec();
        let writer = std::thread::spawn(move || stdin.write_all(&input));
        let output = child.wait_with_output().map_err(VcsError::Launch)?;
        let _ = writer.join();
        checked(args, output).map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    pub(crate) fn succeeds(&self, args: &[&str]) -> bool {
        self.output(args).is_ok_and(|output| output.status.success())
    }

    /// Standard output of a command that may fail; `None` when it fails.
    pub(crate) fn try_run(&self, args: &[&str]) -> Option<String> {
        let output = self.output(args).ok().filter(|output| output.status.success())?;
        Some(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    pub(crate) fn head_is_unborn(&self) -> bool {
        !self.succeeds(&["rev-parse", "--verify", "-q", "HEAD"])
    }
}

fn checked(args: &[&str], output: Output) -> Result<Output, VcsError> {
    if output.status.success() {
        return Ok(output);
    }
    let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(VcsError::Git { command: args.first().copied().unwrap_or_default().to_string(), code: output.status.code(), message })
}

/// A repository found from a project directory, as `PROJECT_GIT_UTILS::GetRepositoryForFile` finds it.
#[derive(Debug, Clone)]
pub struct Repo {
    git: Git,
    workdir: PathBuf,
    prefix: String,
}

impl Repo {
    /// Finds the repository that holds `dir`, searching the parent directories.
    pub fn discover(dir: &Path) -> Result<Repo, VcsError> {
        let here = Git::new(dir);
        let top = here.try_run(&["rev-parse", "--show-toplevel"]).ok_or_else(|| VcsError::NotRepository(dir.to_path_buf()))?;
        let prefix = here.try_run(&["rev-parse", "--show-prefix"]).unwrap_or_default().trim_end_matches(['\n', '\r']).to_string();
        let workdir = PathBuf::from(top.trim_end_matches(['\n', '\r']));
        Ok(Repo { git: Git::new(&workdir), workdir, prefix })
    }

    /// The directory that `discover` was given, from the working directory, with a trailing `/`; empty at the root.
    /// It is the pathspec of the project status of the project tree.
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The working directory of the repository (`KIGIT_COMMON::GetGitRootDirectory`).
    pub fn workdir(&self) -> &Path {
        &self.workdir
    }

    pub fn git(&self) -> &Git {
        &self.git
    }

    /// `PROJECT_GIT_UTILS::GetCurrentHash`: the hash of HEAD, `short` for nine characters minus the terminator.
    pub fn current_hash(&self, short: bool) -> String {
        let hash = self.git.try_run(&["rev-parse", "--verify", "-q", "HEAD"]).unwrap_or_default();
        let hash = hash.trim();
        if hash.is_empty() {
            return "no hash".to_string();
        }
        if short { hash[..8.min(hash.len())].to_string() } else { hash.to_string() }
    }
}

/// `PROJECT_GIT_UTILS::IsWithinProjectPath`.
pub fn is_within_project_path(abs_path: &str, project_path: &str) -> bool {
    if project_path.is_empty() {
        return false;
    }
    let mut project = project_path.to_string();
    if !project.ends_with('/') && !project.ends_with('\\') {
        project.push('/');
    }
    abs_path.starts_with(&project)
}
