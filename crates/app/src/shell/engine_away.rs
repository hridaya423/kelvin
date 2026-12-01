use std::sync::Arc;
use std::sync::mpsc::{SendError, Sender, channel};
use std::thread::JoinHandle;

use kelvin_engine::core::{Applied, BatchError, Call, Diff, Engine};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_render::Scene;
use serde_json::json;

use super::model::{ComponentEntry, Document, NetClassCache};
use super::pcb::{Carry, Pcb};
use super::{BOARD, BoardChange, State, View, board_change, board_only, built_document, carry_over, drop_later, tools};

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

impl Returned {
    fn refreshed(&self) -> Option<&Diff> {
        match self {
            Returned::Call(_, Ok(applied)) if !applied.diff.is_empty() => Some(&applied.diff),
            Returned::History(_, Some(applied)) => Some(&applied.diff),
            _ => None,
        }
    }
}

pub(crate) struct Away {
    running: JoinHandle<(Engine, Returned, f64, Option<Back>)>,
    since: std::time::Instant,
    hid: bool,
    shown: Option<Sender<Shown>>,
}

pub(super) struct Shown {
    board: Option<(Option<Box<Pcb>>, Scene)>,
    hid: bool,
    paths: Vec<String>,
    doc_board: Option<Arc<Board>>,
    components: Vec<ComponentEntry>,
    classes: Option<NetClassCache>,
}

pub(crate) struct Prepared {
    pub(super) document: Option<(Document, Option<Arc<Board>>)>,
    pub(super) carried: Option<Carried>,
}

pub(super) struct Carried {
    pub(super) change: BoardChange,
    pub(super) board: Arc<Board>,
    pub(super) carry: Option<Carry>,
}

pub(super) struct Back {
    board: Option<(Option<Box<Pcb>>, Scene)>,
    classes: Option<NetClassCache>,
    prepared: Prepared,
}

impl Shown {
    fn prepare(self, engine: &Engine, returned: &Returned) -> Back {
        let Shown { mut board, hid, paths, doc_board, components, mut classes } = self;
        if hid && let Some((Some(pcb), scene)) = board.as_mut() {
            pcb.hide(scene, &[]);
        }
        let mut prepared = Prepared { document: None, carried: None };
        if let Some(diff) = returned.refreshed().filter(|diff| board_only(engine, diff)) {
            let change = &board_change(engine, diff);
            let snapshot = engine.design().board_snapshot();
            std::thread::scope(|scope| {
                let carrying = match (snapshot, board.as_mut()) {
                    (Some(snapshot), Some((pcb, scene))) if *change != BoardChange::None => Some(scope.spawn(move || {
                        let (kept, carry) = carry_over(pcb.take(), scene, &snapshot, change);
                        *pcb = kept;
                        Carried { change: change.clone(), board: snapshot, carry }
                    })),
                    _ => None,
                };
                prepared.document = Some(built_document(engine, &paths, doc_board.as_deref(), components, &mut classes));
                prepared.carried = carrying.map(|carrying| carrying.join().expect("the carry of the shown board ends"));
            });
        }
        Back { board, classes, prepared }
    }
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
        let (hand, shown) = channel::<Shown>();
        let running = std::thread::Builder::new()
            .name("kelvin-engine-command".into())
            .stack_size(COMMAND_STACK)
            .spawn(move || {
                let started = std::time::Instant::now();
                let returned = command(&mut engine);
                let ran_ms = started.elapsed().as_secs_f64() * 1000.0;
                let back = shown.recv().ok().map(|shown| shown.prepare(&engine, &returned));
                if let Some(wake) = wake {
                    wake();
                }
                (engine, returned, ran_ms, back)
            })
            .expect("the engine command thread starts");
        self.away = Some(Away { running, since: std::time::Instant::now(), hid, shown: Some(hand) });
        if let Some(wake) = &self.waker {
            wake();
        }
    }

    pub(crate) fn hand_shown_board_over(&mut self) {
        let Some(away) = self.away.as_mut() else { return };
        let Some(hand) = away.shown.take() else { return };
        let hid = away.hid;
        let carries = self.waker.is_some() && self.first_frame && !tools::any_active(self) && self.rebuilding.is_none() && self.board_waiting.is_none() && self.pcb.is_some();
        let board = carries.then(|| {
            let canvas = &mut self.canvases[BOARD];
            let drawn = canvas.scene.clone();
            (self.pcb.take(), std::mem::replace(&mut canvas.scene, drawn))
        });
        let shown = Shown { board, hid: hid && carries, paths: self.sheet_paths(), doc_board: self.doc_board.clone(), components: self.doc.components.clone(), classes: self.net_classes.take() };
        if let Err(SendError(shown)) = hand.send(shown) {
            self.net_classes = shown.classes;
            if let Some((pcb, scene)) = shown.board {
                self.pcb = pcb;
                self.canvases[BOARD].scene = scene;
            }
            return;
        }
        if let Some(away) = self.away.as_mut().filter(|_| carries) {
            away.hid = false;
        }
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
        self.hand_shown_board_over();
        let Some(Away { running, since, hid, .. }) = self.away.take() else { return false };
        let waited = std::time::Instant::now();
        let (engine, returned, ran_ms, back) = running.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        if rune::is_headless() {
            eprintln!("kelvin: headless engine wait {:.3} ms at {:.3} ms", waited.elapsed().as_secs_f64() * 1000.0, self.ui.now * 1000.0);
        }
        eprintln!("kelvin: engine command {ran_ms:.1} ms, back after {:.1} ms", since.elapsed().as_secs_f64() * 1000.0);
        self.engine = Some(engine);
        if let Some(Back { board, classes, prepared }) = back {
            self.net_classes = classes;
            if let Some((pcb, scene)) = board {
                self.pcb = pcb;
                drop_later(std::mem::replace(&mut self.canvases[BOARD].scene, scene));
            }
            self.returned = Some(Box::new(prepared));
        }
        if hid && let Some(pcb) = self.pcb.as_mut() {
            pcb.hide(&mut self.canvases[BOARD].scene, &[]);
        }
        self.defer_refresh = true;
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
        self.defer_refresh = false;
        if let Some(wake) = &self.waker {
            wake();
        }
        true
    }
}
