use std::collections::HashSet;
use std::thread::JoinHandle;

use kelvin_engine::core::{Applied, BatchError, Call, Engine};
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_render::Handle;
use serde_json::json;

use super::keymap::Action;
use super::{BOARD, State, View, edit_tail};

const COMMAND_STACK: usize = 8 << 20;

pub(crate) struct EngineCommand {
    pub(crate) sent: Vec<Call>,
    pub(crate) append_undo: bool,
    pub(crate) free_pads: bool,
    pub(crate) autoplace: (bool, bool),
    pub(crate) fills: bool,
}

impl EngineCommand {
    pub(crate) fn run(&self, engine: &mut Engine) -> Result<Applied, BatchError> {
        engine.set_free_pads(self.free_pads);
        engine.set_autoplace_options(self.autoplace.0, self.autoplace.1);
        let mut applied = if self.append_undo { engine.apply_appending(&self.sent) } else { engine.apply_batch(&self.sent) };
        if self.fills
            && !engine.dirty_zones().is_empty()
            && applied.as_ref().is_ok_and(|applied| !applied.diff.is_empty())
            && let Ok(fill) = engine.apply_appending(&[Call { command: "zone.fill_dirty".into(), args: json!({}) }])
            && let Ok(applied) = &mut applied
        {
            applied.diff.modified.extend(fill.diff.modified);
            applied.diff.added.extend(fill.diff.added);
            applied.diff.removed.extend(fill.diff.removed);
        }
        applied
    }
}

pub(super) enum Returned {
    Call(Vec<Call>, Result<Applied, BatchError>),
    History(bool, Option<Applied>),
    PutBack(Option<Applied>, Vec<Call>, Result<Applied, BatchError>),
}

pub(crate) enum Preview {
    None,
    Hidden,
    Moved { canvas: usize, handles: Vec<Handle>, by: V2 },
}

pub(crate) type Then = Box<dyn FnOnce(&mut State)>;

pub(crate) struct Away {
    running: JoinHandle<(Engine, Returned, f64)>,
    since: std::time::Instant,
    preview: Preview,
    then: Option<Then>,
}

pub fn holds(s: &State) -> bool {
    s.away.is_some()
}

pub fn holds_input(s: &State) -> bool {
    s.next_step.is_some()
}

impl State {
    pub(crate) fn may_go_away(&self) -> bool {
        self.waker.is_some() && self.first_frame && matches!(self.ui.view, View::Board | View::Schematic) && self.engine.is_some() && self.away.is_none()
    }

    fn may_send_away(&mut self) -> bool {
        let away = self.defer_refresh && self.may_go_away();
        if away {
            self.defer_refresh = false;
        }
        away
    }

    pub(crate) fn run_soon(&mut self, action: Action) {
        if edit_tail::defers(action) && self.may_go_away() {
            return self.next_frame(move |s| s.run_deferred(action));
        }
        self.run(action);
    }

    pub(crate) fn send_soon(&mut self, call: Call, then: impl FnOnce(&mut State) + 'static) {
        if self.may_go_away() {
            return self.next_frame(move |s| s.engine_send(call, Preview::None, then));
        }
        self.engine_call(call);
        then(self);
    }

    fn next_frame(&mut self, step: impl FnOnce(&mut State) + 'static) {
        self.next_step = Some(Box::new(step));
        if let Some(wake) = &self.waker {
            wake();
        }
    }

    pub(super) fn run_queued(&mut self) -> bool {
        let Some(step) = self.next_step.take() else { return false };
        step(self);
        self.away.is_some()
    }

    pub(crate) fn engine_send(&mut self, call: Call, preview: Preview, then: impl FnOnce(&mut State) + 'static) {
        if !self.may_go_away() {
            self.undo_preview(preview);
            self.engine_call(call);
            return then(self);
        }
        let calls = vec![call];
        match self.engine_command(&calls, false) {
            Ok(command) => self.send_away(preview, Some(Box::new(then)), move |engine| {
                let applied = command.run(engine);
                Returned::Call(calls, applied)
            }),
            Err(error) => {
                self.undo_preview(preview);
                self.toast("Not done", error, false);
                then(self);
            }
        }
    }

    pub(crate) fn engine_send_after_undo(&mut self, call: Call, then: impl FnOnce(&mut State) + 'static) {
        let command = if self.may_go_away() && self.history_ready().is_ok() { self.engine_command(std::slice::from_ref(&call), false).ok() } else { None };
        let Some(command) = command else {
            let _ = self.history_apply(false);
            self.set_selection(HashSet::new());
            self.engine_call(call);
            return then(self);
        };
        let calls = vec![call];
        self.send_away(Preview::None, Some(Box::new(then)), move |engine| {
            let undone = engine.undo();
            let applied = command.run(engine);
            Returned::PutBack(undone, calls, applied)
        });
    }

    fn undo_preview(&mut self, preview: Preview) {
        match preview {
            Preview::None => {}
            Preview::Hidden => {
                if let Some(pcb) = self.pcb.as_mut() {
                    pcb.hide(&mut self.canvases[BOARD].scene, &[]);
                }
            }
            Preview::Moved { canvas, handles, by } => self.canvases[canvas].scene.translate_all(&handles, -by),
        }
    }

    pub(super) fn send_away(&mut self, preview: Preview, then: Option<Then>, command: impl FnOnce(&mut Engine) -> Returned + Send + 'static) {
        let Some(mut engine) = self.engine.take() else { return };
        let wake = self.waker.clone();
        let running = std::thread::Builder::new()
            .name("kelvin-engine-command".into())
            .stack_size(COMMAND_STACK)
            .spawn(move || {
                let started = std::time::Instant::now();
                let returned = command(&mut engine);
                let ran_ms = started.elapsed().as_secs_f64() * 1000.0;
                if let Some(wake) = wake {
                    wake();
                }
                (engine, returned, ran_ms)
            })
            .expect("the engine command thread starts");
        self.away = Some(Away { running, since: std::time::Instant::now(), preview, then });
    }

    pub(crate) fn send_call_away(&mut self, call: &Call) -> bool {
        if !self.may_send_away() {
            return false;
        }
        let calls = vec![call.clone()];
        match self.engine_command(&calls, false) {
            Ok(command) => {
                let preview = if self.hide_deleted(call) { Preview::Hidden } else { Preview::None };
                self.send_away(preview, None, move |engine| {
                    let applied = command.run(engine);
                    Returned::Call(calls, applied)
                });
            }
            Err(error) => self.toast("Not done", error, false),
        }
        true
    }

    pub(crate) fn send_history_away(&mut self, redo: bool) -> bool {
        if !self.may_send_away() {
            return false;
        }
        match self.history_ready() {
            Ok(()) => self.send_away(Preview::None, None, move |engine| Returned::History(redo, if redo { engine.redo() } else { engine.undo() })),
            Err(reason) => self.history_toast(redo, Err(reason)),
        }
        true
    }

    fn hide_deleted(&mut self, call: &Call) -> bool {
        let Some(pcb) = self.pcb.as_mut().filter(|_| call.command == "item.delete" && self.tools.active.is_none() && self.ui.view == View::Board) else { return false };
        let ids: Vec<Kiid> = call.args["ids"].as_array().into_iter().flatten().filter_map(|id| Kiid::parse(id.as_str()?)).collect();
        pcb.hide(&mut self.canvases[BOARD].scene, &ids);
        true
    }

    pub(crate) fn engine_running(&self) -> bool {
        self.away.as_ref().is_some_and(|away| !rune::is_headless() && !away.running.is_finished())
    }

    pub(crate) fn take_engine_back(&mut self) -> bool {
        let Some(Away { running, since, preview, then }) = self.away.take() else { return false };
        let waited = std::time::Instant::now();
        let (engine, returned, ran_ms) = running.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        if rune::is_headless() {
            eprintln!("kelvin: headless engine wait {:.3} ms at {:.3} ms", waited.elapsed().as_secs_f64() * 1000.0, self.ui.now * 1000.0);
        }
        eprintln!("kelvin: engine command {ran_ms:.1} ms, back after {:.1} ms", since.elapsed().as_secs_f64() * 1000.0);
        self.engine = Some(engine);
        self.undo_preview(preview);
        match returned {
            Returned::Call(calls, applied) => {
                let applied = self.engine_applied(&calls, applied);
                self.toast_applied(applied);
            }
            Returned::History(redo, applied) => {
                let applied = self.history_applied(applied);
                self.history_toast(redo, applied);
            }
            Returned::PutBack(undone, calls, applied) => {
                let _ = self.history_applied(undone);
                self.set_selection(HashSet::new());
                let applied = self.engine_applied(&calls, applied);
                self.toast_applied(applied);
            }
        }
        if let Some(then) = then {
            then(self);
        }
        if let Some(wake) = &self.waker {
            wake();
        }
        true
    }
}
