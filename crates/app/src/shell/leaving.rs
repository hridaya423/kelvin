use std::rc::Rc;

use kelvin_engine::core::{DocId, Engine};
use rune::{AppHandle, Tx};

use super::{State, bell, confirm, modal_open, plot};

#[derive(Default)]
pub struct Leaving {
    quit: Option<Rc<dyn Fn()>>,
    discarded: bool,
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
    s.saving.is_some() || a_dialog_is_open(s) || s.unsaved_work() || s.waits_for_the_backup() || super::workspace::holds(s)
}

pub fn asked(s: &mut State, _: &mut Tx) {
    if a_dialog_is_open(s) {
        bell::ring();
        s.toast("Kelvin is still open", "Close the open dialog first, then quit.", false);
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
        self.engine.as_ref().is_some_and(|engine| plot::unsaved(engine) || library_unsaved(engine) || engine.drc_rules_modified()) || (self.symbol_editor.schematic_symbol.is_some() && self.symbol_editor.edited)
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
