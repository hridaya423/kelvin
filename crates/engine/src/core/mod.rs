pub mod args;
pub mod commands;
pub mod commit;
pub mod design;
pub mod queries;
pub mod sch_item;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::kiid::Kiid;
use crate::project::{Project, ProjectError};
use crate::sch::{self, LoadError};

pub use args::{ArgDef, ArgKind, Args};
pub use commands::{COMMANDS, CommandDef, find_command};
pub use commit::Commit;
pub use design::{Design, DocId, Item};
pub use queries::{QUERIES, QueryDef, find_query};

use commit::{Picker, diff, put_data_in_previous_state};

/// One command with its arguments as JSON, as every surface sends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub command: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Diff {
    pub added: Vec<ItemChange>,
    pub removed: Vec<ItemChange>,
    pub modified: Vec<ItemChange>,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.modified.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemChange {
    pub document: String,
    pub id: String,
    pub kind: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Applied {
    pub revision: u64,
    pub description: String,
    pub diff: Diff,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CommandError {
    UnknownCommand(String),
    Argument { name: String, reason: String },
    UnknownDocument(String),
    UnknownItem(Kiid),
    AmbiguousItem(Kiid),
    DuplicateItem(Kiid),
    Text(String),
    Refused(String),
}

impl CommandError {
    pub fn argument(name: &str, reason: String) -> CommandError {
        CommandError::Argument { name: name.to_string(), reason }
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::UnknownCommand(name) => write!(f, "no command or query is named {name:?}"),
            CommandError::Argument { name, reason } => write!(f, "argument `{name}`: {reason}"),
            CommandError::UnknownDocument(name) => write!(f, "no document is named {name:?}; summary lists the documents"),
            CommandError::UnknownItem(id) => write!(f, "no item has id {id}"),
            CommandError::AmbiguousItem(id) => write!(f, "more than one item has id {id}"),
            CommandError::DuplicateItem(id) => write!(f, "id {id} is already in use"),
            CommandError::Text(message) => write!(f, "the item text does not parse: {message}"),
            CommandError::Refused(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for CommandError {}

/// A batch failed: no call of it changed the design. `index` counts from 0.
#[derive(Debug, Clone, PartialEq)]
pub struct BatchError {
    pub index: usize,
    pub command: String,
    pub error: CommandError,
}

impl fmt::Display for BatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "calls[{}] ({}): {}", self.index, self.command, self.error)
    }
}

impl std::error::Error for BatchError {}

#[derive(Debug)]
pub enum OpenError {
    Unsupported(PathBuf),
    Io { path: PathBuf, error: std::io::Error },
    Project(ProjectError),
    Schematic(LoadError),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::Unsupported(path) => write!(f, "{}: open takes a .kicad_pro or a .kicad_sch file", path.display()),
            OpenError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            OpenError::Project(error) => error.fmt(f),
            OpenError::Schematic(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for OpenError {}

#[derive(Debug)]
pub struct SaveError {
    pub path: PathBuf,
    pub error: std::io::Error,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.error)
    }
}

impl std::error::Error for SaveError {}

#[derive(Debug)]
struct Entry {
    description: String,
    pickers: Vec<Picker>,
}

/// One open project. Every change goes through `apply_batch`, `undo`, or `redo`.
#[derive(Debug)]
pub struct Engine {
    pub design: Design,
    pub project: Option<Project>,
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    revision: u64,
    modified: BTreeSet<DocId>,
}

impl Engine {
    /// Opens a project file, or a schematic with the project file of the same name beside it, as
    /// `SCH_EDIT_FRAME::OpenProjectFiles` does. A schematic without a project file opens alone, with an empty project
    /// name, as `kicad-cli` opens it.
    pub fn open(path: &Path) -> Result<Engine, OpenError> {
        let path = std::path::absolute(path).map_err(|error| OpenError::Io { path: path.to_path_buf(), error })?;
        let path = sch::hierarchy::normalize(&path);
        let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
        let project_file = match path.extension().and_then(|e| e.to_str()) {
            Some("kicad_pro") => path.clone(),
            Some("kicad_sch") => path.with_extension("kicad_pro"),
            _ => return Err(OpenError::Unsupported(path)),
        };
        let (project, schematic) = if project_file.is_file() {
            let project = Project::open(&project_file).map_err(OpenError::Project)?;
            let json = std::fs::read_to_string(&project_file).map_err(|error| OpenError::Io { path: project_file.clone(), error })?;
            let sheets = sch::project_top_level_sheets(&json, &dir, &project.name);
            let files: Vec<(PathBuf, Kiid)> =
                sheets.iter().map(|sheet| (dir.join(&sheet.file_name), sheet.uuid)).filter(|(file, _)| file.is_file()).collect();
            let schematic =
                if files.is_empty() { None } else { Some(sch::load_top_level_sheets(&files, &project.name).map_err(OpenError::Schematic)?) };
            (Some(project), schematic)
        } else if path.extension().is_some_and(|e| e == "kicad_sch") {
            (None, Some(sch::load_schematic(&path, "").map_err(OpenError::Schematic)?))
        } else {
            return Err(OpenError::Io { path, error: std::io::Error::from(std::io::ErrorKind::NotFound) });
        };
        Ok(Engine {
            design: Design::new(dir, schematic),
            project,
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
            modified: BTreeSet::new(),
        })
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn modified(&self) -> &BTreeSet<DocId> {
        &self.modified
    }

    /// Runs the calls as one transaction and one undo entry. If a call fails, the design is as before.
    pub fn apply_batch(&mut self, calls: &[Call]) -> Result<Applied, BatchError> {
        let pickers = self.run(calls)?;
        let description = describe(calls);
        if pickers.is_empty() {
            return Ok(Applied { revision: self.revision, description, diff: Diff::default() });
        }
        let diff = diff(&self.design, &pickers);
        self.record(&pickers);
        self.undo.push(Entry { description: description.clone(), pickers });
        self.redo.clear();
        Ok(Applied { revision: self.revision, description, diff })
    }

    /// The diff that `apply_batch` would return. The design is unchanged afterwards.
    pub fn preview_batch(&mut self, calls: &[Call]) -> Result<Diff, BatchError> {
        let pickers = self.run(calls)?;
        let diff = diff(&self.design, &pickers);
        put_data_in_previous_state(&mut self.design, pickers);
        Ok(diff)
    }

    pub fn undo(&mut self) -> Option<Applied> {
        let entry = self.undo.pop()?;
        let applied = self.restore(entry, "Undo", false);
        Some(applied)
    }

    pub fn redo(&mut self) -> Option<Applied> {
        let entry = self.redo.pop()?;
        let applied = self.restore(entry, "Redo", true);
        Some(applied)
    }

    /// Writes each document that a change touched since the last save, and returns the files written.
    pub fn save(&mut self) -> Result<Vec<PathBuf>, SaveError> {
        let mut written = Vec::new();
        while let Some(&doc) = self.modified.first() {
            let path = self.design.file(doc).to_path_buf();
            write_replacing(&path, &self.design.render(doc)).map_err(|error| SaveError { path: path.clone(), error })?;
            self.modified.remove(&doc);
            written.push(path);
        }
        Ok(written)
    }

    pub fn query(&self, name: &str, args: &Value) -> Result<Value, CommandError> {
        let def = find_query(name).ok_or_else(|| CommandError::UnknownCommand(name.to_string()))?;
        (def.run)(self, &Args::parse(def.args, args)?)
    }

    fn run(&mut self, calls: &[Call]) -> Result<Vec<Picker>, BatchError> {
        let mut commit = Commit::new(&mut self.design);
        for (index, call) in calls.iter().enumerate() {
            let result = match find_command(&call.command) {
                Some(def) => Args::parse(def.args, &call.args).and_then(|args| (def.run)(&mut commit, &args)),
                None => Err(CommandError::UnknownCommand(call.command.clone())),
            };
            if let Err(error) = result {
                commit.revert();
                return Err(BatchError { index, command: call.command.clone(), error });
            }
        }
        Ok(commit.finish())
    }

    fn restore(&mut self, entry: Entry, verb: &str, redo: bool) -> Applied {
        let pickers = put_data_in_previous_state(&mut self.design, entry.pickers);
        let diff = diff(&self.design, &pickers);
        self.record(&pickers);
        let description = format!("{verb} {}", entry.description);
        let entry = Entry { description: entry.description, pickers };
        if redo { self.undo.push(entry) } else { self.redo.push(entry) }
        Applied { revision: self.revision, description, diff }
    }

    fn record(&mut self, pickers: &[Picker]) {
        self.revision += 1;
        self.modified.extend(pickers.iter().map(Picker::doc));
    }
}

fn describe(calls: &[Call]) -> String {
    let titles: Vec<&str> = calls.iter().map(|call| find_command(&call.command).map_or(call.command.as_str(), |def| def.title)).collect();
    titles.join(", ")
}

/// Writes the file next to itself first, so that a failed write leaves the old file whole.
fn write_replacing(path: &Path, text: &str) -> std::io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".kelvin-save");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}
