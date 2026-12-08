use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use serde::Deserialize;

use crate::core::rule_state::RuleState;
use crate::core::{DocId, Editor, Engine};
use crate::library::manager::LibraryManager;

use super::check::{CheckArgs, Checked, Report};

#[derive(Debug)]
struct Read {
    of: PathBuf,
    per_rule: usize,
    files: Vec<PathBuf>,
    stamp: u64,
    rules: RuleState,
    report: Arc<Report>,
}

type Held = Option<Read>;

#[derive(Debug, Default)]
pub(super) struct Baselines([Mutex<Held>; 2]);

impl Baselines {
    fn held(&self, erc: bool) -> std::sync::MutexGuard<'_, Held> {
        self.0[usize::from(erc)].lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(super) struct SavedFiles {
    open: Option<(PathBuf, PathBuf)>,
    files: Vec<PathBuf>,
    project: Option<PathBuf>,
}

struct Live {
    rules: RuleState,
    libraries: LibraryManager,
    revision: u64,
    design: Option<String>,
}

pub(super) struct SavedCheck {
    files: SavedFiles,
    live: Live,
    args: CheckArgs,
}

impl SavedCheck {
    pub(super) fn of(engine: &Engine, args: &CheckArgs) -> SavedCheck {
        let live = Live { rules: RuleState::of(engine), libraries: engine.design().library_manager.share(), revision: engine.revision(), design: identity(engine) };
        SavedCheck { files: SavedFiles::of(engine, args.erc), live, args: args.clone() }
    }

    pub(super) fn report(self, baselines: &Baselines) -> Report {
        let SavedCheck { files, live, args } = self;
        let (mut report, rules) = files.read(baselines, &args);
        if let Some(rules) = rules {
            report.rules_changed = live.rules.changed_from(&rules, &live.libraries);
        }
        report.revision = live.revision;
        report.project = live.design;
        report
    }
}

pub(super) fn identity(engine: &Engine) -> Option<String> {
    let design = engine.design();
    let path = engine.project.as_ref().map(|project| project.path.clone()).or_else(|| checked_file(engine, false)).or_else(|| checked_file(engine, true));
    path.map(|path| path.to_string_lossy().into_owned()).or_else(|| Some(design.dir.to_string_lossy().into_owned()))
}

fn checked_file(engine: &Engine, erc: bool) -> Option<PathBuf> {
    let design = engine.design();
    if erc {
        design.schematic.as_ref().filter(|schematic| !schematic.screens.is_empty()).map(|_| design.file(DocId::Screen(0)).to_path_buf())
    } else {
        design.board.as_ref().map(|(path, _)| path.clone())
    }
}

impl SavedFiles {
    pub(super) fn of(engine: &Engine, erc: bool) -> SavedFiles {
        let design = engine.design();
        let board = design.board.as_ref().map(|(path, _)| path.clone());
        let sheets: Vec<PathBuf> = design.schematic.iter().flat_map(|schematic| 0..schematic.screens.len()).map(|index| design.file(DocId::Screen(index)).to_path_buf()).collect();
        let project = engine.project.as_ref().map(|project| project.path.clone());
        let open = checked_file(engine, erc).filter(|file| file.is_file()).map(|file| (project.clone().filter(|project| project.is_file()).unwrap_or_else(|| file.clone()), file));
        SavedFiles { open, project: project.clone(), files: project.into_iter().chain(design.drc_rules_file()).chain(board).chain(sheets).collect() }
    }

    fn read(&self, baselines: &Baselines, args: &CheckArgs) -> (Report, Option<RuleState>) {
        let (erc, per_rule) = (args.erc, args.per_rule.unwrap_or(super::DEFAULT_PER_RULE));
        let checked = if erc { Checked::Erc } else { Checked::Drc };
        let unread = |why: String| (Report { unread: Some(why), ..Report::of_nothing(checked) }, None);
        let Some((path, expected)) = &self.open else {
            return match self.project.as_ref().filter(|project| project.is_file()) {
                Some(project) => unread(format!("{} is there and the file to check beside it is not, so its rules cannot be compared", project.display())),
                None => (Report::of_nothing(checked), None),
            };
        };
        if let Some(read) = &*baselines.held(erc)
            && read.of == *expected
            && read.per_rule == per_rule
            && read.stamp == stamp(&read.files)
        {
            return ((*read.report).clone(), Some(read.rules.clone()));
        }
        let before = stamp(&self.files);
        let read = Engine::open(path).map_err(|error| error.to_string()).and_then(|engine| {
            if checked_file(&engine, erc).as_ref() != Some(expected) {
                return Err(format!("{} does not open {}", path.display(), expected.display()));
            }
            let files = SavedFiles::of(&engine, erc).files;
            let held = stamp(&files);
            let args = CheckArgs { saved: false, ..args.clone() };
            let report = engine.ax().check(&args).map_err(|error| error.cause)?.run_aside();
            let rules = RuleState::of(&engine);
            if stamp(&self.files) != before || stamp(&files) != held {
                return Err("the files changed while they were read".to_owned());
            }
            Ok(Read { of: expected.clone(), per_rule, files, stamp: held, rules, report: Arc::new(report) })
        });
        match read {
            Ok(read) => {
                let found = ((*read.report).clone(), Some(read.rules.clone()));
                *baselines.held(erc) = Some(read);
                found
            }
            Err(why) => unread(why),
        }
    }
}

fn stamp(files: &[PathBuf]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for file in files {
        (file, std::fs::read(file).ok()).hash(&mut hasher);
    }
    hasher.finish()
}

type Written = Option<(u64, SystemTime)>;

#[derive(Debug, Default)]
pub(super) struct Seen(Mutex<BTreeMap<PathBuf, Written>>);

fn on_disk(file: &Path) -> Written {
    std::fs::metadata(file).ok().and_then(|data| Some((data.len(), data.modified().ok()?)))
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveArgs {
    #[serde(default)]
    pub checked: Option<CheckedSave>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckedSave {
    #[serde(default)]
    pub clean: bool,
    #[serde(default)]
    pub revision: Option<u64>,
    #[serde(default)]
    pub project: Option<String>,
}

impl Engine {
    pub(crate) fn note_disk(&self, files: &[PathBuf]) {
        let mut seen = self.ax_cache.0.seen.0.lock().unwrap_or_else(PoisonError::into_inner);
        for file in files {
            seen.insert(file.clone(), on_disk(file));
        }
    }

    pub(crate) fn forget_disk<'a>(&self, files: impl Iterator<Item = &'a Path>) {
        let mut seen = self.ax_cache.0.seen.0.lock().unwrap_or_else(PoisonError::into_inner);
        for file in files {
            seen.remove(file);
        }
    }

    pub(crate) fn note_design_files(&self) {
        let files = SavedFiles::of(self, false).files;
        self.note_disk(&files);
    }

    fn about_to_write(&self) -> Vec<PathBuf> {
        let design = self.design();
        let mut files: Vec<PathBuf> = self.modified().iter().map(|&doc| design.file(doc).to_path_buf()).collect();
        if self.writes_every_sheet(Editor::Board) && let Some(schematic) = &design.schematic {
            files.extend((0..schematic.screens.len()).map(|index| design.file(DocId::Screen(index)).to_path_buf()));
        }
        if self.project_modified() || !self.modified().is_empty() {
            files.extend(self.project.as_ref().map(|project| project.path.clone()));
        }
        if self.drc_rules_modified() {
            files.extend(design.drc_rules_file());
        }
        files
    }

    pub fn checked_save_holds(&self, checked: &CheckedSave) -> Result<(), String> {
        let dirty = !self.modified().is_empty() || self.project_modified() || self.drc_rules_modified();
        if checked.clean {
            return if dirty { Err("the design changed after it was found to hold no unsaved change".to_owned()) } else { Ok(()) };
        }
        if checked.project != identity(self) {
            return Err("another project is open than the one that was checked".to_owned());
        }
        if checked.revision != Some(self.revision()) {
            return Err("the design changed after it was checked".to_owned());
        }
        if self.modified().iter().any(|doc| !matches!(doc, DocId::Board | DocId::Screen(_))) {
            return Err("the save would write a file that no check covers".to_owned());
        }
        let seen = self.ax_cache.0.seen.0.lock().unwrap_or_else(PoisonError::into_inner);
        match self.about_to_write().into_iter().find(|file| seen.get(file).is_some_and(|known| *known != on_disk(file))) {
            Some(file) => Err(format!("{} was written on disk after Kelvin read it, and a save would lose that", file.display())),
            None => Ok(()),
        }
    }
}
