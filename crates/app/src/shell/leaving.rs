use std::rc::Rc;

use kelvin_engine::core::{DocId, Engine};
use rune::{AppHandle, Tx};

use super::{State, bell, confirm, modal_open, plot};

#[derive(Default)]
pub struct Leaving {
    quit: Option<Rc<dyn Fn()>>,
    discarded: bool,
    after_exports: bool,
}

impl Leaving {
    pub(super) fn hand_to(&mut self, next: &mut Leaving) {
        next.quit = self.quit.take();
    }
}

pub fn connect(handle: &AppHandle<State>) {
    let quit = handle.clone();
    handle.update_if(move |s, _| {
        s.leaving.quit = Some(Rc::new(move || quit.quit()));
        false
    });
}

fn a_dialog_is_open(s: &State) -> bool {
    let a_window_of_its_own_in_kicad = s.simulator.as_ref().is_some_and(|simulator| simulator.expanded) || s.assign.is_some() || s.footprint_viewer.is_some() || s.symbol_viewer.is_some() || s.image_converter.is_some();
    s.confirm.is_open() || (modal_open(s) && !a_window_of_its_own_in_kicad)
}

pub fn holds(s: &State) -> bool {
    !s.palette.exports.is_empty() || s.saving.is_some() || a_dialog_is_open(s) || s.unsaved_work() || s.waits_for_the_backup() || super::workspace::holds(s)
}

pub fn asked(s: &mut State, _: &mut Tx) {
    ask(s);
}

pub fn after_the_exports(s: &mut State) {
    if std::mem::take(&mut s.leaving.after_exports) {
        ask(s);
    }
}

fn ask(s: &mut State) {
    if a_dialog_is_open(s) {
        bell::ring();
        s.toast("Close the open dialog first, then quit", "Kelvin is still open.", false);
        return;
    }
    if let Some(running) = s.palette.exports.first() {
        let (title, detail) = ("Kelvin quits when the export is done", format!("{} is still writing {}.", running.title, running.target.display()));
        s.leaving.after_exports = true;
        s.toast(title, detail, false);
        return;
    }
    s.manager.shown = false;
    super::workspace::ask_before_quit(s, |s| {
        s.leaving.discarded = true;
        if let Some(quit) = s.leaving.quit.clone() {
            quit();
        }
    });
}

pub fn left(s: &mut State, _: &mut Tx) {
    super::palette::form_export::finish(s);
    s.finish_saving();
    let keep = s.unsaved_work() && !s.leaving.discarded;
    s.close_autosave(keep);
    crate::project_manager::release(s, keep);
    super::workspace::left(s);
    if let Some(token) = &s.agents.token {
        token.remove();
    }
}

fn library_unsaved(engine: &Engine) -> bool {
    engine.modified().iter().any(|&doc| match doc {
        DocId::SymbolLib(_) => !engine.design().file(doc).as_os_str().is_empty(),
        DocId::Footprint(_) => engine.design().library_footprint(doc).board_origin.is_none(),
        _ => false,
    })
}

impl State {
    pub(crate) fn unsaved_work(&self) -> bool {
        self.engine.as_ref().is_some_and(|engine| plot::unsaved(engine) || library_unsaved(engine) || engine.project_modified() || engine.drc_rules_modified()) || (self.symbol_editor.schematic_symbol.is_some() && self.symbol_editor.edited)
    }

    pub(crate) fn before_leaving_the_project(&mut self, then: impl FnOnce(&mut State) + 'static) {
        self.before_dropping_the_project("closing", |s| s.save_now() && !s.unsaved_work(), then);
    }

    pub(crate) fn before_dropping_the_project(&mut self, doing: &'static str, save: impl FnOnce(&mut State) -> bool + 'static, then: impl FnOnce(&mut State) + 'static) {
        if self.waits_for_the_backup() {
            self.after_the_backup("Backup running", "Kelvin goes on as soon as its backup of the project as it was is ready.", move |s| s.before_dropping_the_project(doing, save, then));
            return;
        }
        self.finish_saving();
        if self.symbol_editor.schematic_symbol.is_some() && self.symbol_editor.edited {
            return self.can_close_symbol_from_schematic(move |s| s.before_dropping_the_project(doing, save, then));
        }
        let leave = move |s: &mut State| {
            s.forget_work_beside_the_frame();
            s.close_autosave(false);
            then(s);
        };
        if !self.unsaved_work() {
            return leave(self);
        }
        let name = self.engine.as_ref().and_then(|engine| engine.project.as_ref()?.path.file_name()).map_or_else(|| self.doc.project.clone(), |name| name.to_string_lossy().into_owned());
        confirm::handle_unsaved_changes(self, &format!("Save changes to \"{name}\" before {doing}?"), save, leave);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::shell::palette::form_export;

    fn counted(s: &mut State) -> Rc<Cell<u32>> {
        let quits = Rc::new(Cell::new(0));
        let counted = quits.clone();
        s.leaving.quit = Some(Rc::new(move || counted.set(counted.get() + 1)));
        quits
    }

    #[test]
    fn a_quit_during_an_export_waits_until_the_export_is_done() {
        let mut s = State::blank();
        let quits = counted(&mut s);
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let task = Box::new(move || {
            let _ = wait.recv();
            Ok(Default::default())
        });
        form_export::beside(&mut s, "Export VRML", "board.wrl".into(), false, Vec::new(), task, None);
        assert!(holds(&s), "a running export holds the quit");
        asked(&mut s, &mut Tx::default());
        form_export::poll(&mut s);
        assert_eq!(quits.get(), 0);
        assert!(s.ui.toasts.iter().any(|toast| toast.title == "Kelvin quits when the export is done" && toast.detail == "Export VRML is still writing board.wrl."));
        release.send(()).unwrap();
        let started = std::time::Instant::now();
        while !s.palette.exports.is_empty() {
            form_export::poll(&mut s);
            assert!(started.elapsed().as_secs() < 30, "the export did not end");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(quits.get(), 1, "Kelvin quits by itself after the export");
    }

    #[test]
    fn a_window_that_closes_without_asking_waits_for_the_files_of_a_running_export() {
        let mut s = State::blank();
        let file = std::env::temp_dir().join(format!("kelvin-leaving-export-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let target = file.clone();
        let task = Box::new(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            std::fs::write(&target, "whole").map_err(|error| error.to_string())?;
            Ok(Default::default())
        });
        form_export::beside(&mut s, "Export VRML", file.clone(), false, Vec::new(), task, None);
        left(&mut s, &mut Tx::default());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "whole");
        assert!(s.palette.exports.is_empty());
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_quit_while_a_dialog_is_open_is_refused_with_the_bell_as_kicad_does() {
        let mut s = State::blank();
        let quits = Rc::new(Cell::new(0));
        let counted = quits.clone();
        s.leaving.quit = Some(Rc::new(move || counted.set(counted.get() + 1)));
        assert!(!holds(&s), "nothing keeps a project without edits and dialogs");
        s.open_preferences();
        assert!(holds(&s), "an open dialog holds the quit");
        let rung = bell::RUNG.get();
        asked(&mut s, &mut Tx::default());
        assert_eq!((quits.get(), bell::RUNG.get() - rung, s.preferences.is_some()), (0, 1, true));
        s.preferences = None;
        confirm::display_error_message(&mut s, "A message", "");
        asked(&mut s, &mut Tx::default());
        assert_eq!((quits.get(), bell::RUNG.get() - rung), (0, 2));
        s.confirm = Default::default();
        asked(&mut s, &mut Tx::default());
        assert_eq!((quits.get(), bell::RUNG.get() - rung), (1, 2));
    }
}
