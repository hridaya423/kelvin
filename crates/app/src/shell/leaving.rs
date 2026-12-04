use std::rc::Rc;

use kelvin_engine::core::{DocId, Engine};
use rune::{AppHandle, Tx};

use super::{State, confirm, plot};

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

pub fn holds(s: &State) -> bool {
    s.saving.is_some() || s.unsaved_work()
}

pub fn asked(s: &mut State, _: &mut Tx) {
    if s.confirm.is_open() {
        return;
    }
    s.manager.shown = false;
    s.before_leaving_the_project(|s| {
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
}

fn library_unsaved(engine: &Engine) -> bool {
    engine.modified().iter().any(|&doc| matches!(doc, DocId::SymbolLib(_)) && !engine.design().file(doc).as_os_str().is_empty())
}

impl State {
    pub(crate) fn unsaved_work(&self) -> bool {
        self.engine.as_ref().is_some_and(|engine| plot::unsaved(engine) || library_unsaved(engine) || engine.drc_rules_modified()) || (self.symbol_editor.schematic_symbol.is_some() && self.symbol_editor.edited)
    }

    pub(crate) fn before_leaving_the_project(&mut self, then: impl FnOnce(&mut State) + 'static) {
        self.finish_saving();
        if self.symbol_editor.schematic_symbol.is_some() && self.symbol_editor.edited {
            return self.can_close_symbol_from_schematic(move |s| s.before_leaving_the_project(then));
        }
        let leave = move |s: &mut State| {
            s.close_autosave(false);
            then(s);
        };
        if !self.unsaved_work() {
            return leave(self);
        }
        let name = self.engine.as_ref().and_then(|engine| engine.project.as_ref()?.path.file_name()).map_or_else(|| self.doc.project.clone(), |name| name.to_string_lossy().into_owned());
        confirm::handle_unsaved_changes(
            self,
            &format!("Save changes to \"{name}\" before closing?"),
            |s| s.save_now() && !s.unsaved_work(),
            leave,
        );
    }
}
