use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SendError, Sender, channel};
use std::thread::JoinHandle;

use kelvin_engine::core::{Applied, BatchError, Call, Diff, Engine};
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_plugins::{Outcome, Progress, Session};
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::eeschema_settings::EeschemaSettings;
use kelvin_render::{Handle, Scene, Stager};
use serde_json::json;

use super::keymap::Action;
use super::model::{ComponentEntry, Document, NetClassCache, NetEntry};
use super::pcb::{Carry, Connected, Pcb};
use super::plugins::{Seen, Settled};
use super::sheets::Sheets;
use super::{BOARD, BoardChange, SHEET, State, View, board_change, board_only, built_document, carry_over, drop_later, edit_tail, fresh_sheets, sheet_colors, sheet_scene, tools};

const RATSNEST_WAIT: std::time::Duration = std::time::Duration::from_millis(50);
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
    Scrubbed(Option<Applied>),
    PutBack(Option<Applied>, Vec<Call>, Result<Applied, BatchError>),
    Script(Box<Session>, Progress),
    ScriptEnded(Box<Outcome>, Option<Seen>),
    Settled(Box<Settled>),
}

impl Returned {
    fn refreshed(&self) -> Option<&Diff> {
        match self {
            Returned::Call(_, Ok(applied)) if !applied.diff.is_empty() => Some(&applied.diff),
            Returned::History(_, Some(applied)) | Returned::Scrubbed(Some(applied)) => Some(&applied.diff),
            Returned::Settled(settled) => settled.diff().filter(|diff| !diff.is_empty()),
            _ => None,
        }
    }
}

pub(crate) enum Preview {
    None,
    Hidden,
    Moved { canvas: usize, handles: Vec<Handle>, by: V2 },
}

pub(crate) type Then = Box<dyn FnOnce(&mut State)>;

pub(crate) struct Away {
    running: JoinHandle<(Engine, Returned, f64, Option<Back>)>,
    since: std::time::Instant,
    preview: Preview,
    then: Option<Then>,
    shown: Option<Sender<Shown>>,
    first: Option<Receiver<Scene>>,
}

pub(super) struct Shown {
    board: Option<(Option<Box<Pcb>>, Scene)>,
    sheet: Option<SheetJob>,
    preview: Preview,
    paths: Vec<String>,
    doc_board: Option<Arc<Board>>,
    components: Vec<ComponentEntry>,
    nets: Vec<NetEntry>,
    classes: Option<NetClassCache>,
}

pub(super) struct SheetJob {
    sheets: Box<Sheets>,
    zoom: f64,
    colors: Vec<(i32, Color4d)>,
    eeschema: Box<EeschemaSettings>,
    stager: Option<Stager>,
    first: Option<First>,
}

struct First {
    send: Sender<Scene>,
    selected: Arc<HashSet<Kiid>>,
    brightened: Vec<Kiid>,
}

pub(crate) struct Prepared {
    pub(super) document: Option<(Document, Option<Arc<Board>>)>,
    pub(super) carried: Option<Carried>,
    pub(super) sheet: Option<PreparedSheet>,
}

pub(super) struct PreparedSheet {
    pub(super) sheets: Box<Sheets>,
    pub(super) zoom: f64,
    pub(super) scene: Option<Scene>,
}

pub(super) struct Carried {
    pub(super) change: BoardChange,
    pub(super) board: Arc<Board>,
    pub(super) carry: Option<Carry>,
    pub(super) connected: Option<Connected>,
}

pub(super) struct Back {
    board: Option<(Option<Box<Pcb>>, Scene)>,
    sheets: Option<Box<Sheets>>,
    classes: Option<NetClassCache>,
    prepared: Prepared,
}

impl Shown {
    fn prepare(self, engine: &Engine, returned: &Returned, wake: impl Fn()) -> Back {
        let Shown { mut board, mut sheet, preview, paths, doc_board, components, nets, mut classes } = self;
        if let Some((pcb, scene)) = board.as_mut() {
            match preview {
                Preview::None => {}
                Preview::Hidden => {
                    if let Some(pcb) = pcb {
                        pcb.hide(scene, &[]);
                    }
                }
                Preview::Moved { handles, by, .. } => scene.translate_all(&handles, -by),
            }
        }
        let mut prepared = Prepared { document: None, carried: None, sheet: None };
        let sheets_changed = returned.refreshed().is_some_and(|diff| !board_only(engine, diff));
        if let (true, Some(job), Some(schematic)) = (sheets_changed, sheet.as_mut(), engine.design().schematic.as_ref()) {
            let first = job.first.take().and_then(|first| job.sheets.before_nets(schematic).map(|sheets| (first, sheets)));
            let paths: Vec<String> = schematic.hierarchy.iter().map(|sheet| sheet.path.as_string()).collect();
            let (zoom, colors, eeschema, stager) = (job.zoom, std::mem::take(&mut job.colors), &*job.eeschema, job.stager.take());
            let (design, project, old) = (engine.design(), engine.project.as_ref(), &mut job.sheets);
            std::thread::scope(|scope| {
                let (first_colors, first_stager) = (colors.clone(), stager.clone());
                let netted = move || {
                    let mut fresh = Box::new(fresh_sheets(old, schematic, project));
                    let mut scene = sheet_scene(&mut fresh, design, project, zoom, colors, eeschema);
                    if let Some(stager) = stager {
                        stager.stage_whole(&mut scene);
                    }
                    (fresh, scene)
                };
                let building = std::thread::Builder::new().stack_size(COMMAND_STACK).spawn_scoped(scope, netted).expect("the net build thread starts");
                if let Some((first, mut sheets)) = first {
                    let mut scene = sheet_scene(&mut sheets, design, project, zoom, first_colors, eeschema);
                    sheets.emphasize(&mut scene, &first.selected, &first.brightened);
                    if let Some(stager) = first_stager {
                        stager.stage_whole(&mut scene);
                    }
                    if first.send.send(scene).is_ok() {
                        wake();
                    }
                }
                prepared.document = Some(built_document(engine, &paths, None, Vec::new(), Vec::new(), &mut classes));
                let (fresh, scene) = building.join().expect("the sheet scene build ends");
                prepared.sheet = Some(PreparedSheet { sheets: fresh, zoom, scene: Some(scene) });
            });
        } else if let Some(diff) = returned.refreshed().filter(|diff| board_only(engine, diff)) {
            let change = &board_change(engine, diff);
            let snapshot = engine.design().board_snapshot();
            let design = engine.design();
            std::thread::scope(|scope| {
                let carrying = match (snapshot, board.as_mut()) {
                    (Some(snapshot), Some((pcb, scene))) if *change != BoardChange::None => Some(scope.spawn(move || {
                        let mut connected = None;
                        let (kept, carry) = carry_over(pcb.take(), scene, &snapshot, change, |shown, scene| {
                            connected = design.connectivity_within(RATSNEST_WAIT).map(|connectivity| Connected::from_connectivity(&snapshot, connectivity));
                            if let Some(connected) = &connected {
                                shown.follow_ratsnest(scene, connected);
                            }
                        });
                        *pcb = kept;
                        Carried { change: change.clone(), board: snapshot, carry, connected }
                    })),
                    _ => None,
                };
                prepared.document = Some(built_document(engine, &paths, doc_board.as_deref(), components, nets, &mut classes));
                prepared.carried = carrying.map(|carrying| carrying.join().expect("the carry of the shown board ends"));
            });
        }
        Back { board, sheets: sheet.map(|job| job.sheets), classes, prepared }
    }
}

pub fn holds(s: &State) -> bool {
    s.away.is_some()
}

pub fn holds_input(s: &State) -> bool {
    s.next_step.is_some() || s.then_waits()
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

    pub(crate) fn once_back(&mut self, step: impl FnOnce(&mut State) + 'static) {
        let Some(away) = self.away.as_mut() else { return step(self) };
        let first = away.then.take();
        away.then = Some(Box::new(move |s| {
            if let Some(first) = first {
                first(s);
            }
            step(s);
        }));
    }

    pub(crate) fn put_back(&mut self) {
        let _ = self.history_apply(false);
        self.set_selection(HashSet::new());
    }

    pub(crate) fn engine_send_after_undo(&mut self, call: Call, then: impl FnOnce(&mut State) + 'static) {
        let command = if self.may_go_away() && self.history_ready().is_ok() { self.engine_command(std::slice::from_ref(&call), false).ok() } else { None };
        let Some(command) = command else {
            self.put_back();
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
        let (hand, shown) = channel::<Shown>();
        let running = std::thread::Builder::new()
            .name("kelvin-engine-command".into())
            .stack_size(COMMAND_STACK)
            .spawn(move || {
                let started = std::time::Instant::now();
                let returned = command(&mut engine);
                let ran_ms = started.elapsed().as_secs_f64() * 1000.0;
                let back = shown.recv().ok().map(|shown| {
                    shown.prepare(&engine, &returned, || {
                        if let Some(wake) = &wake {
                            wake();
                        }
                    })
                });
                if let Some(wake) = wake {
                    wake();
                }
                (engine, returned, ran_ms, back)
            })
            .expect("the engine command thread starts");
        self.away = Some(Away { running, since: std::time::Instant::now(), preview, then, shown: Some(hand), first: None });
        if let Some(wake) = &self.waker {
            wake();
        }
    }

    #[cfg(test)]
    pub(super) fn keep_shown_board(&mut self) {
        if let Some(away) = self.away.as_mut() {
            away.shown = None;
        }
    }

    pub(crate) fn hand_shown_board_over(&mut self) {
        let carries = self.waker.is_some() && self.first_frame && self.ui.view == View::Board && !tools::any_active(self) && self.rebuilding.is_none() && self.board_waiting.is_none() && self.pcb.is_some();
        let Some(away) = self.away.as_mut() else { return };
        let Some(hand) = away.shown.take() else { return };
        let preview = match away.preview {
            Preview::Hidden | Preview::Moved { canvas: BOARD, .. } if carries => std::mem::replace(&mut away.preview, Preview::None),
            _ => Preview::None,
        };
        let board = carries.then(|| {
            let canvas = &mut self.canvases[BOARD];
            let drawn = canvas.scene.clone();
            (self.pcb.take(), std::mem::replace(&mut canvas.scene, drawn))
        });
        let paths = self.sheet_paths();
        let (send, first) = channel::<Scene>();
        let sheet = (self.ui.view == View::Schematic && self.agents.pending.is_none()).then(|| self.sheets.take()).flatten().map(|sheets| SheetJob {
            sheets: Box::new(sheets),
            zoom: self.canvases[SHEET].points_per_nm,
            colors: sheet_colors(self.ui.layer_colors, &self.theme.c, self.ui.user_theme.as_deref()),
            eeschema: self.ui.eeschema.clone(),
            stager: self.canvases[SHEET].stager.clone(),
            first: Some(First { send, selected: self.selected.clone(), brightened: self.focus_items.clone() }),
        });
        if sheet.is_some()
            && let Some(away) = self.away.as_mut()
        {
            away.first = Some(first);
        }
        let shown = Shown { board, sheet, preview, paths, doc_board: self.doc_board.clone(), components: self.doc.components.clone(), nets: self.doc.nets.clone(), classes: self.net_classes.take() };
        if let Err(SendError(shown)) = hand.send(shown) {
            self.net_classes = shown.classes;
            if let Some((pcb, scene)) = shown.board {
                self.pcb = pcb;
                self.canvases[BOARD].scene = scene;
            }
            if let Some(job) = shown.sheet {
                self.sheets = Some(*job.sheets);
            }
            if let Some(away) = self.away.as_mut().filter(|_| !matches!(shown.preview, Preview::None)) {
                away.preview = shown.preview;
            }
        }
    }

    pub(super) fn show_first_sheet(&mut self) -> bool {
        let Some(away) = self.away.as_mut() else { return false };
        let Some(scene) = away.first.as_ref().and_then(|first| first.try_recv().ok()) else { return false };
        away.first = None;
        if matches!(away.preview, Preview::Moved { canvas: SHEET, .. }) {
            away.preview = Preview::None;
        }
        drop_later(std::mem::replace(&mut self.canvases[SHEET].scene, scene));
        true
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
        self.hand_shown_board_over();
        let Some(Away { running, since, preview, then, .. }) = self.away.take() else { return false };
        let waited = std::time::Instant::now();
        let (engine, returned, ran_ms, back) = running.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        if rune::is_headless() {
            eprintln!("kelvin: headless engine wait {:.3} ms at {:.3} ms", waited.elapsed().as_secs_f64() * 1000.0, self.ui.now * 1000.0);
        }
        eprintln!("kelvin: engine command {ran_ms:.1} ms, back after {:.1} ms", since.elapsed().as_secs_f64() * 1000.0);
        self.engine = Some(engine);
        let mut prepared = None;
        if let Some(Back { board, sheets, classes, prepared: ready }) = back {
            self.net_classes = classes;
            if let Some(sheets) = sheets {
                self.sheets = Some(*sheets);
            }
            if let Some((pcb, scene)) = board {
                self.pcb = pcb;
                drop_later(std::mem::replace(&mut self.canvases[BOARD].scene, scene));
            }
            prepared = Some(Box::new(ready));
        }
        self.undo_preview(preview);
        self.finish_edit();
        self.returned = prepared;
        self.defer_refresh = !matches!(returned, Returned::PutBack(..));
        match returned {
            Returned::Call(calls, applied) => {
                let applied = self.engine_applied(&calls, applied);
                self.toast_applied(&calls.iter().map(|call| call.command.as_str()).collect::<Vec<_>>(), applied);
            }
            Returned::Scrubbed(applied) => drop(self.history_applied(applied)),
            Returned::History(redo, applied) => {
                let applied = self.history_applied(applied);
                self.history_toast(redo, applied);
            }
            Returned::Script(session, progress) => self.plugin_stepped(session, progress),
            Returned::ScriptEnded(ran, seen) => self.plugin_ended(*ran, seen),
            Returned::Settled(settled) => self.settled(*settled),
            Returned::PutBack(undone, calls, applied) => {
                let _ = self.history_applied(undone);
                self.set_selection(HashSet::new());
                let applied = self.engine_applied(&calls, applied);
                self.toast_applied(&calls.iter().map(|call| call.command.as_str()).collect::<Vec<_>>(), applied);
            }
        }
        self.defer_refresh = false;
        let deferred = self.edit_tail_pending();
        if !deferred {
            self.returned = None;
        }
        match then {
            Some(then) if deferred => self.then_after_edit(then),
            Some(then) => then(self),
            None => {}
        }
        if let Some(wake) = &self.waker {
            wake();
        }
        true
    }
}
