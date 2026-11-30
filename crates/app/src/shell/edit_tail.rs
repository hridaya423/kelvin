use kelvin_engine::core::Diff;
use kelvin_engine::geom::V2;
use kelvin_render::Handle;

use super::{State, View};
use super::keymap::Action;
use super::tools::edit_keys::{self, Edit};

pub(crate) struct EditTail {
    diff: Diff,
    restore: Option<Restore>,
}

pub(crate) struct Restore {
    pub canvas: usize,
    pub handles: Vec<Handle>,
    pub by: V2,
}

pub(crate) fn defers(action: Action) -> bool {
    match action {
        Action::Undo | Action::Redo | Action::Delete => true,
        Action::BoardEdit(edit) => matches!(edit, Edit::RotateCcw | Edit::RotateCw | Edit::Flip | Edit::ToggleLock),
        Action::Command(id) => edit_keys::of_id(id).is_some_and(|edit| matches!(edit, Edit::RotateCcw | Edit::RotateCw | Edit::Flip | Edit::ToggleLock)),
        _ => false,
    }
}

impl State {
    pub(crate) fn finish_edit(&mut self) -> bool {
        let Some(tail) = self.edit_tail.take() else { return false };
        self.restore_moved(tail.restore);
        self.refresh_after(&tail.diff);
        true
    }

    pub(crate) fn restore_moved(&mut self, restore: Option<Restore>) {
        if let Some(restore) = restore {
            self.canvases[restore.canvas].scene.translate_all(&restore.handles, -restore.by);
        }
    }

    pub(crate) fn refresh_later(&mut self, diff: Diff) {
        let restore = self.edit_restore.take();
        if std::mem::take(&mut self.defer_refresh) && self.waker.is_some() && self.first_frame && self.ui.view == View::Board {
            self.edit_tail = Some(EditTail { diff, restore });
            if let Some(wake) = &self.waker {
                wake();
            }
            return;
        }
        self.restore_moved(restore);
        self.refresh_after(&diff);
    }

    pub(crate) fn edit_tail_pending(&self) -> bool {
        self.edit_tail.is_some()
    }

    pub(crate) fn run_deferred(&mut self, action: Action) {
        self.defer_refresh = defers(action);
        self.run(action);
        self.defer_refresh = false;
    }
}
