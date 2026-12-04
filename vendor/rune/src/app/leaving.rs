use super::App;
use crate::el::Tx;

pub(crate) struct CloseGuard<S> {
    pub(crate) holds: fn(&S) -> bool,
    pub(crate) asked: fn(&mut S, &mut Tx),
}

impl<S> Clone for CloseGuard<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for CloseGuard<S> {}

impl<S: 'static> App<S> {
    /// Runs whenever the window closes (close button, `Tx::close_window`, `AppHandle::close`,
    /// macOS Quit from the menu, Cmd-Q or the Dock), before it goes: flush drafts, stop previews.
    /// Its `Tx::quit` quits.
    pub fn on_close(mut self, f: fn(&mut S, &mut Tx)) -> Self {
        self.on_close = Some(f);
        self
    }

    /// While `holds` returns true, the close button and the system's quit (macOS ⌘Q, the Dock,
    /// logout and shutdown) don't close this window: `asked` runs instead, so the app can ask the
    /// user about unsaved work, and ends later with `Tx::quit` or `AppHandle::quit`. `Tx::quit`,
    /// `Tx::close_window` and a Windows session end are not held. Native windows only.
    pub fn guard_close(mut self, holds: fn(&S) -> bool, asked: fn(&mut S, &mut Tx)) -> Self {
        self.guard_close = Some(CloseGuard { holds, asked });
        self
    }

    /// Runs once in every open window when the app starts to quit, before any window closes
    /// for it: `Tx::quit` or `AppHandle::quit` from any window, the last window closing (in the
    /// windows still open), macOS Quit (⌘Q, the Dock, logout, restart and shutdown), and a
    /// Windows logoff or shutdown (`WM_QUERYENDSESSION`, or `WM_ENDSESSION` when no query came
    /// first), as Electron's `before-quit` and `session-end` do between them. Save what must
    /// survive the quit here, synchronously: a Windows session may end the process once the
    /// hooks returned. From then on [`crate::quitting`] holds, so an `on_close` that follows
    /// (macOS, the end of a Windows session) can tell the app ending from its window closing
    /// alone. A Windows shutdown another app refuses clears it, and a later quit runs this again.
    /// What it asks of its `Tx` beyond state is moot once the loop ends. Native windows only.
    pub fn on_quit(mut self, f: fn(&mut S, &mut Tx)) -> Self {
        self.on_quit = Some(f);
        self
    }
}
