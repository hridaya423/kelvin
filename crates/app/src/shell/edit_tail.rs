use kelvin_engine::core::Diff;

use super::{State, View};
use super::keymap::Action;
use super::tools::edit_keys::{self, Edit};

pub(crate) struct EditTail {
    diff: Diff,
}

pub(crate) fn defers(action: Action) -> bool {
    match action {
        Action::Undo | Action::Redo | Action::Delete | Action::Rotate | Action::RotateCw | Action::MirrorH | Action::MirrorV => true,
        Action::BoardEdit(edit) => matches!(edit, Edit::RotateCcw | Edit::RotateCw | Edit::Flip | Edit::ToggleLock),
        Action::Command(id) => edit_keys::of_id(id).is_some_and(|edit| matches!(edit, Edit::RotateCcw | Edit::RotateCw | Edit::Flip | Edit::ToggleLock)),
        _ => false,
    }
}

impl State {
    pub(crate) fn finish_edit(&mut self) -> bool {
        let Some(tail) = self.edit_tail.take() else { return false };
        self.refresh_after(&tail.diff);
        true
    }

    pub(crate) fn refresh_later(&mut self, diff: Diff) {
        if std::mem::take(&mut self.defer_refresh) && self.waker.is_some() && self.first_frame && self.ui.view == View::Board {
            self.edit_tail = Some(EditTail { diff });
            if let Some(wake) = &self.waker {
                wake();
            }
            return;
        }
        self.refresh_after(&diff);
    }

    pub(crate) fn edit_tail_pending(&self) -> bool {
        self.edit_tail.is_some()
    }

    pub(crate) fn run_deferred(&mut self, action: Action) {
        self.defer_refresh = defers(action);
        let flying: Vec<bool> = self.canvases.iter().map(|canvas| canvas.flying()).collect();
        self.run(action);
        self.defer_refresh = false;
        for (canvas, was) in self.canvases.iter_mut().zip(flying) {
            if !was {
                canvas.land();
            }
        }
    }
}
