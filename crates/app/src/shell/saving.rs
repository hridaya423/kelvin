use std::path::PathBuf;
use std::thread::JoinHandle;

use kelvin_engine::core::{DocId, Editor, Engine, LaterWrites};

use super::{BoardChange, State, View, layers_panel, words};

pub(super) type Deferred = Box<dyn FnOnce(&mut State)>;

pub(super) struct Saving {
    files: Vec<PathBuf>,
    documents: Vec<DocId>,
    writing: Option<JoinHandle<Result<(), String>>>,
}

impl Drop for Saving {
    fn drop(&mut self) {
        if let Some(writing) = self.writing.take() {
            let _ = writing.join();
        }
    }
}

impl State {
    pub(super) fn start_first_save_backup(&mut self) {
        self.after_backup = None;
        if rune::is_headless() {
            return;
        }
        if let (Some(waker), Some(engine)) = (self.waker.clone(), self.engine.as_mut()) {
            engine.start_first_save_backup(move || waker());
        }
    }

    pub(super) fn waits_for_the_backup(&self) -> bool {
        self.waker.is_some() && self.engine.as_ref().is_some_and(Engine::first_save_backup_running)
    }

    pub(super) fn after_the_backup(&mut self, title: &str, detail: &str, then: impl FnOnce(&mut State) + 'static) {
        self.after_backup = Some(Box::new(then));
        self.toast(title, detail, false);
    }

    fn save_after_the_backup(&mut self, then: impl FnOnce(&mut State) + 'static) -> bool {
        if !self.waits_for_the_backup() {
            return false;
        }
        self.after_the_backup("Saving", "Kelvin saves as soon as its backup of the project as it was is ready.", then);
        true
    }

    pub(super) fn poll_backup(&mut self) -> bool {
        if self.engine.as_ref().is_some_and(Engine::first_save_backup_running) {
            return false;
        }
        let Some(then) = self.after_backup.take() else { return false };
        then(self);
        true
    }

    pub(crate) fn save(&mut self) -> bool {
        if self.save_after_the_backup(|s| {
            s.save();
        }) {
            return true;
        }
        self.save_without_waiting(super::project_less_save::editor(self))
    }

    fn save_without_waiting(&mut self, editor: Editor) -> bool {
        self.finish_saving();
        if super::workspace::shared::holds_back_save(self) {
            return false;
        }
        let Some(engine) = self.engine.as_mut() else { return false };
        let saved = engine.save_board_later(editor).map_err(|error| error.to_string());
        let local = layers_panel::save_local(engine, &self.appearance, &self.doc.layers, i32::from(self.doc.active_layer.0));
        let saved = saved.and_then(|(files, board)| match local {
            Ok(local) => Ok((files.into_iter().chain(local).collect::<Vec<_>>(), board)),
            Err(error) => {
                board.iter().flat_map(LaterWrites::documents).for_each(|doc| engine.mark_unsaved(doc));
                Err(error)
            }
        });
        match saved {
            Ok((files, None)) if files.is_empty() => {
                self.toast("Nothing to save", "No document changed since the last save.", false);
                true
            }
            Ok((files, None)) => {
                self.saved(&files);
                true
            }
            Ok((files, Some(writes))) => {
                let waker = self.waker.clone();
                let documents = writes.documents();
                let mut journal = self.save_journal(&files, writes.files());
                let writing = std::thread::Builder::new().name("kelvin-save".into()).spawn(move || {
                    let written = writes
                        .write_noting(|file, text| {
                            if let Some(journal) = journal.as_mut() {
                                journal.note(file, text);
                            }
                        })
                        .map_err(|error| error.to_string());
                    if let Some(waker) = waker {
                        waker();
                    }
                    written
                });
                match writing {
                    Ok(writing) => self.saving = Some(Saving { files, documents, writing: Some(writing) }),
                    Err(error) => self.save_failed(&documents, error.to_string()),
                }
                if self.waker.is_some() && self.first_frame {
                    return true;
                }
                self.finish_saving();
                self.engine.as_ref().is_some_and(|engine| !engine.modified().contains(&DocId::Board))
            }
            Err(error) => {
                self.toast_save_failed(&error.to_string());
                false
            }
        }
    }

    pub(crate) fn save_now(&mut self) -> bool {
        self.save_now_from(Editor::Board)
    }

    pub(crate) fn save_now_from(&mut self, editor: Editor) -> bool {
        let saved = self.save_without_waiting(editor);
        self.finish_saving();
        saved && self.engine.as_ref().is_some_and(|engine| !engine.modified().contains(&DocId::Board))
    }

    fn saved(&mut self, files: &[PathBuf]) {
        let names: Vec<String> = files.iter().filter_map(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
        self.toast("Saved", names.join(", "), false);
        self.doc.dirty = self.engine.as_ref().is_some_and(|engine| !engine.modified().is_empty() || engine.drc_rules_modified());
        self.autosave_saved(files);
        super::workspace::shared::written(self, files);
        self.vcs_refresh();
        crate::project_manager::saved(self);
    }

    fn save_failed(&mut self, documents: &[DocId], error: String) {
        if let Some(engine) = self.engine.as_mut() {
            for &doc in documents {
                engine.mark_unsaved(doc);
            }
        }
        self.toast_save_failed(&error);
    }

    pub(super) fn take_saved(&mut self) -> bool {
        let finished = self.saving.as_ref().and_then(|saving| saving.writing.as_ref()).is_some_and(JoinHandle::is_finished);
        if self.saving.is_none() || !(finished || rune::is_headless()) {
            return false;
        }
        self.finish_saving();
        true
    }

    pub(crate) fn finish_saving(&mut self) {
        let Some(mut saving) = self.saving.take() else { return };
        let Some(writing) = saving.writing.take() else { return };
        let started = std::time::Instant::now();
        let written = writing.join().unwrap_or_else(|_| Err("The save stopped before it finished.".into()));
        if rune::is_headless() {
            eprintln!("kelvin: headless save wait {:.3} ms at {:.3} ms", started.elapsed().as_secs_f64() * 1000.0, self.ui.now * 1000.0);
        }
        match written {
            Ok(_) => self.saved(&saving.files),
            Err(error) => self.save_failed(&saving.documents, error),
        }
    }

    pub(super) fn save_all(&mut self) {
        if self.save_after_the_backup(State::save_all) {
            return;
        }
        if !matches!(self.ui.view, View::Symbol | View::Footprint) {
            super::project_less_save::save(self);
            return;
        }
        if self.ui.view == View::Symbol && !self.commit_symbol_field() {
            return;
        }
        let symbols = self.ui.view == View::Symbol;
        let Some(engine) = self.engine.as_mut() else { return };
        let copy = engine.design().library(kelvin_engine::core::design::SCHEMATIC_COPY);
        let docs: Vec<DocId> = engine.modified().iter().copied().filter(|doc| Some(*doc) != copy).filter(|doc| if symbols { matches!(doc, DocId::SymbolLib(_)) } else { matches!(doc, DocId::Footprint(_)) }).collect();
        let mut written = Vec::new();
        for doc in docs {
            if !symbols && engine.design().library_footprint(doc).board_origin.is_some() {
                continue;
            }
            match if symbols { engine.save_library(doc) } else { engine.save_footprint(doc) } {
                Ok(files) => written.extend(files),
                Err(error) => return self.toast("Not saved", words::save_failure(&error.to_string(), false), false),
            }
        }
        if written.is_empty() {
            return self.toast("Nothing to save", "No library changed since the last save.", false);
        }
        let names: Vec<String> = written.iter().filter_map(|file| file.file_name()).map(|name| name.to_string_lossy().into_owned()).collect();
        self.toast("Saved", names.join(", "), false);
        self.autosave_saved(&written);
        self.refresh(BoardChange::None);
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::*;

    fn pic_path() -> &'static str {
        crate::test_ref::demo("pic_programmer")
    }
    const SCHEMATIC: &str = "pic_programmer.kicad_sch";

    fn copied(name: &str) -> PathBuf {
        let source = Path::new(pic_path());
        let directory = std::env::temp_dir().join(format!("kelvin-saving-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|entry| entry.path().is_file()) {
            std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
        }
        directory
    }

    fn retitle(s: &mut State, title: &str) {
        let call = kelvin_engine::core::Call { command: "schematic.set_page_settings".into(), args: serde_json::json!({ "title": title }) };
        s.engine.as_mut().unwrap().apply_batch(&[call]).unwrap();
    }

    #[test]
    fn a_quit_without_edits_waits_for_a_running_backup_in_a_live_window() {
        let directory = copied("leaves");
        let lock = directory.join(".history").join(".repo.lock");
        std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
        std::fs::write(&lock, "").unwrap();
        let mut s = State::blank();
        s.open_for_test(&directory.join("pic_programmer.kicad_pro"));
        s.waker = Some(Arc::new(|| {}));
        s.start_first_save_backup();
        assert!(crate::shell::leaving::holds(&s) && !s.unsaved_work());
        let left = std::rc::Rc::new(std::cell::Cell::new(false));
        let seen = left.clone();
        let asked = Instant::now();
        s.before_leaving_the_project(move |_| seen.set(true));
        assert!(asked.elapsed() < Duration::from_secs(2) && !left.get(), "the interface does not wait for the backup");
        std::fs::remove_file(&lock).unwrap();
        while !s.poll_backup() {
            assert!(asked.elapsed() < Duration::from_secs(20), "the backup did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(left.get() && !crate::shell::leaving::holds(&s));
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_save_that_finds_the_backup_still_running_says_so_and_saves_when_it_is_ready() {
        let directory = copied("waits");
        let before = std::fs::read_to_string(directory.join(SCHEMATIC)).unwrap();
        let lock = directory.join(".history").join(".repo.lock");
        std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
        std::fs::write(&lock, "").unwrap();
        let mut s = State::blank();
        s.open_for_test(&directory.join("pic_programmer.kicad_pro"));
        s.waker = Some(Arc::new(|| {}));
        s.start_first_save_backup();
        retitle(&mut s, "Saved after the backup");
        let asked = Instant::now();
        assert!(s.save());
        assert!(asked.elapsed() < Duration::from_secs(2), "the interface does not wait for the backup");
        assert!(!s.poll_backup() && s.saving.is_none());
        assert_eq!(std::fs::read_to_string(directory.join(SCHEMATIC)).unwrap(), before, "nothing is written before the backup holds the files");
        assert!(s.ui.toasts.iter().any(|toast| toast.detail.starts_with("Kelvin saves as soon as its backup")));
        std::fs::remove_file(&lock).unwrap();
        while !s.poll_backup() {
            assert!(asked.elapsed() < Duration::from_secs(20), "the backup did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        s.finish_saving();
        assert!(std::fs::read_to_string(directory.join(SCHEMATIC)).unwrap().contains("Saved after the backup"));
        let held = std::process::Command::new("git").arg("-C").arg(directory.join(".history")).args(["show", &format!("Save_before-kelvin_1:{SCHEMATIC}")]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&held.stdout), before);
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn save_local_error_keeps_board_modified() {
        let directory = copied("local-fails");
        let local = directory.join("pic_programmer.kicad_prl");
        let _ = std::fs::remove_file(&local);
        let board = directory.join("pic_programmer.kicad_pcb");
        let before = std::fs::read(&board).unwrap();
        let mut s = State::blank();
        s.open_for_test(&directory.join("pic_programmer.kicad_pro"));
        let engine = s.engine.as_mut().unwrap();
        let footprint = engine.design().pcb().footprints[0].uuid.to_string();
        let call = kelvin_engine::core::Call { command: "item.move".into(), args: serde_json::json!({ "ids": [footprint], "dx": 1_270_000 }) };
        engine.apply_batch(&[call]).unwrap();
        engine.backup_before_first_save().unwrap();
        std::fs::create_dir(&local).unwrap();

        assert!(!s.save_without_waiting(Editor::Board));
        assert_eq!(std::fs::read(&board).unwrap(), before, "the board was not written");
        assert!(s.engine.as_ref().unwrap().modified().contains(&DocId::Board));

        std::fs::remove_dir(&local).unwrap();
        assert!(s.save_now());
        assert_ne!(std::fs::read(&board).unwrap(), before);
        let _ = std::fs::remove_dir_all(&directory);
    }
}
