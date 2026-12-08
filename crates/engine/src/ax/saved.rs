use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use crate::core::{DocId, Engine};

use super::check::{CheckArgs, Checked, Report};

#[derive(Debug, Default)]
struct Held {
    live: Option<Arc<Report>>,
    disk: Option<(String, Arc<Report>)>,
}

#[derive(Debug, Default)]
pub(super) struct Baselines([Mutex<Held>; 2]);

impl Baselines {
    fn held(&self, erc: bool) -> std::sync::MutexGuard<'_, Held> {
        self.0[usize::from(erc)].lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn checked(&self, report: &Report) {
        self.held(report.check == Checked::Erc).live = Some(Arc::new(report.clone()));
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

    fn stamp(&self, per_rule: usize) -> String {
        let one = |file: &PathBuf| {
            let found = std::fs::metadata(file).ok().map(|data| (data.len(), data.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok())));
            format!("{}:{found:?}", file.display())
        };
        std::iter::once(per_rule.to_string()).chain(self.files.iter().map(one)).collect::<Vec<_>>().join("\n")
    }

    pub(super) fn report(&self, baselines: &Baselines, args: &CheckArgs) -> Report {
        let (erc, per_rule) = (args.erc, args.per_rule.unwrap_or(super::DEFAULT_PER_RULE));
        let checked = if erc { Checked::Erc } else { Checked::Drc };
        let Some((path, expected)) = &self.open else { return Report::of_nothing(checked) };
        let stamp = self.stamp(per_rule);
        if let Some((held, report)) = &baselines.held(erc).disk
            && *held == stamp
        {
            return (**report).clone();
        }
        let read = Engine::open(path).map_err(|error| error.to_string()).and_then(|engine| {
            if checked_file(&engine, erc).as_ref() != Some(expected) {
                return Err(format!("{} does not open {}", path.display(), expected.display()));
            }
            let args = CheckArgs { saved: false, ..args.clone() };
            engine.ax().check(&args).map(|job| job.run_aside()).map_err(|error| error.cause)
        });
        match read {
            Ok(report) => {
                baselines.held(erc).disk = Some((stamp, Arc::new(report.clone())));
                report
            }
            Err(why) => Report { unread: Some(why), ..Report::of_nothing(checked) },
        }
    }
}

impl Engine {
    pub fn remember_saved_check(&self) {
        if !self.modified().is_empty() || self.project_modified() || self.drc_rules_modified() {
            return;
        }
        let baselines = &self.ax_cache.0.baselines;
        for erc in [false, true] {
            let Some(report) = baselines.held(erc).live.clone().filter(|report| report.revision == self.revision()) else { continue };
            let per_rule = report.per_rule;
            let stamp = SavedFiles::of(self, erc).stamp(per_rule);
            baselines.held(erc).disk = Some((stamp, report));
        }
    }
}
