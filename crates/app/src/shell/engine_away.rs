use std::thread::JoinHandle;

use kelvin_engine::core::{Applied, BatchError, Call, Engine};
use kelvin_engine::kiid::Kiid;
use serde_json::json;

use super::{BOARD, State, View};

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
}

pub(crate) struct Away {
    running: JoinHandle<(Engine, Returned, f64)>,
    since: std::time::Instant,
    hid: bool,
}

pub fn holds(s: &State) -> bool {
    s.away.is_some()
}

impl State {
    fn may_send_away(&mut self) -> bool {
        let away = self.defer_refresh && self.waker.is_some() && self.first_frame && self.ui.view == View::Board && self.engine.is_some() && self.away.is_none();
        if away {
            self.defer_refresh = false;
        }
        away
    }

    pub(super) fn send_away(&mut self, hid: bool, command: impl FnOnce(&mut Engine) -> Returned + Send + 'static) {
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
        self.away = Some(Away { running, since: std::time::Instant::now(), hid });
    }

    pub(crate) fn send_call_away(&mut self, call: &Call) -> bool {
        if !self.may_send_away() {
            return false;
        }
        let calls = vec![call.clone()];
        match self.engine_command(&calls, false) {
            Ok(command) => {
                let hid = self.hide_deleted(call);
                self.send_away(hid, move |engine| {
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
            Ok(()) => self.send_away(false, move |engine| Returned::History(redo, if redo { engine.redo() } else { engine.undo() })),
            Err(reason) => self.history_toast(redo, Err(reason)),
        }
        true
    }

    fn hide_deleted(&mut self, call: &Call) -> bool {
        let Some(pcb) = self.pcb.as_mut().filter(|_| call.command == "item.delete" && self.tools.active.is_none()) else { return false };
        let ids: Vec<Kiid> = call.args["ids"].as_array().into_iter().flatten().filter_map(|id| Kiid::parse(id.as_str()?)).collect();
        pcb.hide(&mut self.canvases[BOARD].scene, &ids);
        true
    }

    pub(crate) fn engine_running(&self) -> bool {
        self.away.as_ref().is_some_and(|away| !rune::is_headless() && !away.running.is_finished())
    }

    pub(crate) fn take_engine_back(&mut self) -> bool {
        let Some(Away { running, since, hid }) = self.away.take() else { return false };
        let waited = std::time::Instant::now();
        let (engine, returned, ran_ms) = running.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        if rune::is_headless() {
            eprintln!("kelvin: headless engine wait {:.3} ms at {:.3} ms", waited.elapsed().as_secs_f64() * 1000.0, self.ui.now * 1000.0);
        }
        eprintln!("kelvin: engine command {ran_ms:.1} ms, back after {:.1} ms", since.elapsed().as_secs_f64() * 1000.0);
        self.engine = Some(engine);
        if hid && let Some(pcb) = self.pcb.as_mut() {
            pcb.hide(&mut self.canvases[BOARD].scene, &[]);
        }
        match returned {
            Returned::Call(calls, applied) => {
                let applied = self.engine_applied(&calls, applied);
                self.toast_applied(applied);
            }
            Returned::History(redo, applied) => {
                let applied = self.history_applied(applied);
                self.history_toast(redo, applied);
            }
        }
        if let Some(wake) = &self.waker {
            wake();
        }
        true
    }
}
