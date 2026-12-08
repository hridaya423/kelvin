use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use crate::core::{DocId, Engine};

use super::check::{CheckArgs, Checked, Report};

#[derive(Debug)]
struct Read {
    of: PathBuf,
    per_rule: usize,
    files: Vec<PathBuf>,
    stamp: u64,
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
        SavedFiles { open, files: project.into_iter().chain(design.drc_rules_file()).chain(board).chain(sheets).collect() }
    }

    pub(super) fn report(&self, baselines: &Baselines, args: &CheckArgs) -> Report {
        let (erc, per_rule) = (args.erc, args.per_rule.unwrap_or(super::DEFAULT_PER_RULE));
        let checked = if erc { Checked::Erc } else { Checked::Drc };
        let Some((path, expected)) = &self.open else { return Report::of_nothing(checked) };
        if let Some(read) = &*baselines.held(erc)
            && read.of == *expected
            && read.per_rule == per_rule
            && read.stamp == stamp(&read.files)
        {
            return (*read.report).clone();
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
            if stamp(&self.files) != before || stamp(&files) != held {
                return Err("the files changed while they were read".to_owned());
            }
            Ok(Read { of: expected.clone(), per_rule, files, stamp: held, report: Arc::new(report) })
        });
        match read {
            Ok(read) => {
                let report = (*read.report).clone();
                *baselines.held(erc) = Some(read);
                report
            }
            Err(why) => Report { unread: Some(why), ..Report::of_nothing(checked) },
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
