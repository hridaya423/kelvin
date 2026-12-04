// Port of KiCad 10.0.8 common/eda_base_frame.cpp (the auto-save timer, doAutoSave, buildRecoveredFileName and CheckForAutosaveFiles) and common/dialogs/dialog_autosave_recovery.cpp.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::SystemTime;

use kelvin_engine::core::{DocId, Engine};
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::write_board;
use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::common_settings::new_common_settings;
use kelvin_engine::vcs::{HistoryConfig, HistoryFileData, HistoryManager, LocalHistory};

use rune::Waker;

use crate::shell::State;
use crate::shell::confirm::{Dialog, Icon, Reply, show};
use crate::shell::open;

const RECOVERED_EXTENSIONS: [&str; 2] = ["kicad_sch", "kicad_pcb"];

#[derive(Default)]
pub struct Autosave {
    due: Option<f64>,
    done_at_revision: Option<u64>,
    writing: Option<JoinHandle<bool>>,
}

impl Autosave {
    fn finish(&mut self) {
        if let Some(writing) = self.writing.take() {
            let _ = writing.join();
        }
    }

    fn writing(&mut self) -> bool {
        if self.writing.as_ref().is_some_and(JoinHandle::is_finished) {
            self.finish();
        }
        self.writing.is_some()
    }
}

impl Drop for Autosave {
    fn drop(&mut self) {
        self.finish();
    }
}

fn interval_seconds() -> i32 {
    let mut common = new_common_settings();
    let _ = common.load_from_file(user_settings_dir().as_deref());
    common.values.system_local_history_debounce
}

enum Content {
    Text(String),
    Board(Arc<Board>),
}

struct Snapshot {
    dir: PathBuf,
    files: Vec<(String, PathBuf, Content)>,
}

fn snapshot(engine: &Engine) -> Snapshot {
    let design = engine.design();
    let files = engine
        .modified()
        .iter()
        .filter(|doc| matches!(doc, DocId::Screen(_) | DocId::Board))
        .filter_map(|&doc| {
            let file = design.file(doc).to_path_buf();
            let relative = file.strip_prefix(&design.dir).ok()?.to_string_lossy().replace('\\', "/");
            let content = match doc {
                DocId::Board => Content::Board(design.board_snapshot()?),
                _ => Content::Text(design.render(doc)),
            };
            Some((relative, file, content))
        })
        .collect();
    Snapshot { dir: design.dir.clone(), files }
}

fn write(snapshot: Snapshot, config: &HistoryConfig) -> bool {
    if snapshot.files.is_empty() {
        return false;
    }
    let files: Vec<HistoryFileData> = snapshot
        .files
        .into_iter()
        .map(|(relative_path, source, content)| {
            let text = match content {
                Content::Text(text) => text,
                Content::Board(board) => write_board(&board),
            };
            HistoryFileData { relative_path, content: text.into_bytes(), source_path: Some(source), prettify: None }
        })
        .collect();
    let config = config.clone();
    let mut manager = HistoryManager::new(LocalHistory::with_config(&snapshot.dir, config.clone()));
    manager.register_saver(1, Box::new(move |_, data| data.extend(files.clone())), Default::default());
    if config.enabled { manager.run_registered_savers_and_commit("Autosave", "") } else { manager.run_registered_savers_as_autosave_files() }
}

pub fn run_autosave(engine: &Engine, config: &HistoryConfig) -> bool {
    write(snapshot(engine), config)
}

fn stamp(time: Option<SystemTime>) -> String {
    let Some(time) = time else { return "(missing)".to_owned() };
    let seconds = time.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = civil_from_days(days as i64);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 { month_prime + 3 } else { month_prime - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

pub fn recovered_file_name(source: &Path, stamp: &str) -> PathBuf {
    let name = source.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let extension = source.extension().map(|extension| format!(".{}", extension.to_string_lossy())).unwrap_or_default();
    let candidate = |suffix: String| source.with_file_name(format!("{name}.recovered.{stamp}{suffix}{extension}"));
    let mut recovered = candidate(String::new());
    let mut sequence = 1;
    while recovered.exists() {
        recovered = candidate(format!(".{sequence}"));
        sequence += 1;
    }
    recovered
}

fn file_stamp(path: &Path) -> String {
    stamp(modified(path)).replace(['-', ':'], "").replace(' ', "_")
}

pub fn restore(stale: &[(PathBuf, PathBuf)]) -> Vec<String> {
    let mut failures = Vec::new();
    for (autosave, source) in stale {
        match kelvin_engine::atomic_file::copy(autosave, source) {
            Ok(_) => {
                let _ = std::fs::remove_file(autosave);
            }
            Err(_) => failures.push(format!("Failed to recover auto-saved file '{}'.", source.display())),
        }
    }
    failures
}

pub fn keep_current(stale: &[(PathBuf, PathBuf)]) {
    for (autosave, _) in stale {
        let _ = std::fs::remove_file(autosave);
    }
}

pub fn keep_both(stale: &[(PathBuf, PathBuf)]) -> Vec<String> {
    let mut failures = Vec::new();
    for (autosave, source) in stale {
        let target = recovered_file_name(source, &file_stamp(autosave));
        match kelvin_engine::atomic_file::copy(autosave, &target) {
            Ok(_) => {
                let _ = std::fs::remove_file(autosave);
            }
            Err(_) => failures.push(format!("Failed to write recovered file '{}'.", target.display())),
        }
    }
    failures
}

fn rows(stale: &[(PathBuf, PathBuf)]) -> Vec<String> {
    stale.iter().map(|(autosave, source)| format!("{}   saved {}   copy {}", source.file_name().unwrap_or_default().to_string_lossy(), stamp(modified(source)), stamp(modified(autosave)))).collect()
}

impl State {
    pub fn autosave_tick(&mut self, now: f64) -> bool {
        if self.autosave.writing() {
            return false;
        }
        let Some(engine) = self.engine.as_ref() else { return false };
        let revision = engine.revision();
        if engine.modified().is_empty() || self.autosave.done_at_revision == Some(revision) {
            self.autosave.due = None;
            return false;
        }
        match self.autosave.due {
            None => {
                let interval = interval_seconds();
                self.autosave.due = (interval > 0).then(|| now + f64::from(interval));
                false
            }
            Some(due) if now >= due => {
                self.autosave.due = None;
                self.autosave.done_at_revision = Some(revision);
                let snapshot = snapshot(engine);
                self.autosave.writing = std::thread::Builder::new().name("autosave".into()).spawn(move || write(snapshot, &HistoryConfig::load())).ok();
                false
            }
            Some(_) => false,
        }
    }

    pub fn autosave_saved(&mut self) {
        self.autosave.finish();
        let Some(engine) = self.engine.as_ref() else { return };
        let sources: Vec<PathBuf> = engine.design().schematic.iter().flat_map(|_| (0..engine.design().schematic().screens.len()).map(DocId::Screen)).chain(engine.design().board.iter().map(|_| DocId::Board)).map(|doc| engine.design().file(doc).to_path_buf()).collect();
        let manager = HistoryManager::new(LocalHistory::with_config(&engine.design().dir, HistoryConfig::load()));
        manager.remove_autosave_files_of(&sources);
        self.autosave.due = None;
    }

    pub fn open_project(&mut self, path: PathBuf, waker: Waker) {
        self.finish_saving();
        let directory = if path.is_dir() { path.clone() } else { path.parent().map(Path::to_path_buf).unwrap_or_default() };
        self.check_autosave(&directory, move |s, cancelled| {
            if !cancelled {
                s.opening = open::spawn(path, s.look(), waker);
            }
        });
    }

    pub fn check_autosave(&mut self, directory: &Path, then: impl FnOnce(&mut State, bool) + 'static) {
        let manager = HistoryManager::new(LocalHistory::with_config(directory, HistoryConfig::load()));
        let stale = manager.find_stale_autosave_files(&RECOVERED_EXTENSIONS);
        if stale.is_empty() {
            then(self, false);
            return;
        }
        let rows = rows(&stale);
        let dialog = Dialog::new("Auto-Save Recovery", "The editor found auto-saved copies that are newer than the saved files.", move |s, answer| {
            let stale: Vec<(PathBuf, PathBuf)> = answer.marked.iter().map(|&index| stale[index].clone()).collect();
            let failures = match answer.reply {
                Reply::Yes => restore(&stale),
                Reply::No => {
                    keep_current(&stale);
                    Vec::new()
                }
                Reply::Ok => keep_both(&stale),
                Reply::Cancel => Vec::new(),
            };
            if let Some(failure) = failures.first() {
                s.toast("Auto-Save Recovery", failure, false);
            }
            then(s, answer.reply == Reply::Cancel);
        })
        .icon(Icon::Question)
        .buttons(&[(Reply::Yes, "Restore Auto-saved"), (Reply::No, "Keep Current"), (Reply::Ok, "Keep Both"), (Reply::Cancel, "Cancel Open")], Some(Reply::Yes))
        .checklist(rows)
        .cancel_means_cancel(true);
        show(self, dialog);
    }
}

pub mod scenes {
    use super::*;

    pub fn recovery(s: &mut State) {
        let Some(directory) = s.engine.as_ref().map(|engine| engine.design().dir.clone()) else { return };
        let source = directory.join("pic_programmer.kicad_sch");
        let autosave = directory.join("_autosave-pic_programmer.kicad_sch");
        let Ok(mut text) = std::fs::read_to_string(&source) else { return };
        text.push_str(" ");
        if std::fs::write(&autosave, text).is_ok() {
            s.check_autosave(&directory, |_, _| {});
            let _ = std::fs::remove_file(&autosave);
        }
    }

    pub fn recovery_none_checked(s: &mut State) {
        recovery(s);
        crate::shell::confirm::mark_rows(s, None, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    use crate::shell::confirm::{Reply, answer};
    use crate::shell::{View, open};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kelvin-autosave-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_time_reads_as_year_month_day_and_the_recovered_name_counts_up_when_it_exists() {
        assert_eq!(stamp(Some(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000))), "2023-11-14 22:13:20");
        assert_eq!(stamp(None), "(missing)");
        let dir = scratch("names");
        let source = dir.join("board.kicad_pcb");
        let first = recovered_file_name(&source, "2023-11-14_221320");
        assert_eq!(first.file_name().unwrap().to_string_lossy(), "board.recovered.2023-11-14_221320.kicad_pcb");
        std::fs::write(&first, "x").unwrap();
        assert_eq!(recovered_file_name(&source, "2023-11-14_221320").file_name().unwrap().to_string_lossy(), "board.recovered.2023-11-14_221320.1.kicad_pcb");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_copies_the_autosave_over_the_file_keep_current_drops_it_and_keep_both_writes_a_recovered_copy() {
        let dir = scratch("choices");
        let (source, autosave) = (dir.join("a.kicad_sch"), dir.join("_autosave-a.kicad_sch"));
        let pair = vec![(autosave.clone(), source.clone())];
        std::fs::write(&source, "old").unwrap();
        std::fs::write(&autosave, "new").unwrap();
        assert!(restore(&pair).is_empty());
        assert_eq!((std::fs::read_to_string(&source).unwrap(), autosave.exists()), ("new".to_owned(), false));
        std::fs::write(&autosave, "newer").unwrap();
        keep_current(&pair);
        assert_eq!((std::fs::read_to_string(&source).unwrap(), autosave.exists()), ("new".to_owned(), false));
        std::fs::write(&autosave, "newest").unwrap();
        assert!(keep_both(&pair).is_empty());
        let recovered: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.contains(".recovered.")).collect();
        assert_eq!(recovered.len(), 1);
        assert_eq!(std::fs::read_to_string(dir.join(&recovered[0])).unwrap(), "newest");
        assert_eq!((std::fs::read_to_string(&source).unwrap(), autosave.exists()), ("new".to_owned(), false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

    fn opened(directory: &Path) -> State {
        let mut s = State::blank();
        s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s
    }

    #[test]
    fn an_edit_is_written_as_an_autosave_file_and_the_next_open_offers_it_and_restore_brings_it_back() {
        let Some(source) = Path::new(PIC).parent().filter(|source| source.is_dir()) else { return };
        let directory = scratch("recovery");
        for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|entry| entry.path().is_file()) {
            std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
        }
        let mut s = opened(&directory);
        let call = kelvin_engine::core::Call { command: "schematic.set_page_settings".into(), args: serde_json::json!({ "title": "Edited before the crash" }) };
        s.engine.as_mut().unwrap().apply_batch(&[call]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let config = HistoryConfig::from_settings(true, 1, 0, directory.join("settings"));
        assert!(run_autosave(s.engine.as_ref().unwrap(), &config));
        let autosave = directory.join("_autosave-pic_programmer.kicad_sch");
        assert!(autosave.is_file(), "the autosave file stands beside the schematic");
        drop(s);

        let mut s = State::blank();
        let ended = Rc::new(Cell::new(None));
        let seen = ended.clone();
        s.check_autosave(&directory, move |_, cancelled| seen.set(Some(cancelled)));
        assert!(s.confirm.is_open() && ended.get().is_none(), "the dialog comes before the editor loads the file");
        answer(&mut s, Reply::Yes);
        assert!(!autosave.exists());
        assert!(std::fs::read_to_string(directory.join("pic_programmer.kicad_sch")).unwrap().contains("Edited before the crash"));
        assert_eq!(ended.get(), Some(false), "the open goes on after the restore");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_file_that_is_unchecked_in_the_recovery_list_keeps_its_autosave_copy() {
        let Some(source) = Path::new(PIC).parent().filter(|source| source.is_dir()) else { return };
        let directory = scratch("unchecked");
        for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|entry| entry.path().is_file()) {
            std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
        }
        let autosave = directory.join("_autosave-pic_programmer.kicad_sch");
        let mut text = std::fs::read_to_string(directory.join("pic_programmer.kicad_sch")).unwrap();
        text.push(' ');
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(&autosave, text).unwrap();
        let mut s = State::blank();
        s.check_autosave(&directory, |_, _| {});
        assert!(s.confirm.is_open());
        crate::shell::confirm::mark_rows(&mut s, Some(0), false);
        answer(&mut s, Reply::No);
        assert!(s.confirm.is_open(), "with no row checked the three actions do nothing");
        answer(&mut s, Reply::Cancel);
        assert!(autosave.exists(), "the unchecked file is left alone by the choices");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn cancel_open_ends_the_open_and_a_directory_without_autosave_files_opens_at_once() {
        let directory = scratch("cancel");
        let source = directory.join("a.kicad_sch");
        let autosave = directory.join("_autosave-a.kicad_sch");
        std::fs::write(&source, "old").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(&autosave, "new").unwrap();
        let mut s = State::blank();
        let ended = Rc::new(Cell::new(None));
        let seen = ended.clone();
        s.check_autosave(&directory, move |_, cancelled| seen.set(Some(cancelled)));
        answer(&mut s, Reply::Cancel);
        assert_eq!((ended.get(), autosave.exists(), std::fs::read_to_string(&source).unwrap()), (Some(true), true, "old".to_owned()));
        std::fs::remove_file(&autosave).unwrap();
        let seen = ended.clone();
        s.check_autosave(&directory, move |_, cancelled| seen.set(Some(cancelled)));
        assert!(!s.confirm.is_open());
        assert_eq!(ended.get(), Some(false));
        let _ = std::fs::remove_dir_all(&directory);
    }
}
