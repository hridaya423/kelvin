use std::sync::mpsc::Sender;
use std::time::Duration;

use kelvin_cli::ax::Out;
use kelvin_cli::codemode;
use kelvin_engine::core::Author;
use kelvin_plugins::{Failure, Invocation, Mode, Outcome, Progress, Session};
use serde_json::Value;

use super::super::engine_away::{Preview, Returned};
use super::super::{State, tools};
use super::ghost::{Seen, inspect, result_lines};
use super::params::Said;

const STEP: Duration = Duration::from_micros(1500);
const AWAY: Duration = Duration::from_millis(5);

pub(super) enum Origin {
    User { id: String },
    Agent { session: u64, reply: Sender<Result<Value, String>>, out: Out, preview: bool },
}

pub(in crate::shell) struct Run {
    session: Option<Box<Session>>,
    pub(super) origin: Origin,
    pub(super) title: String,
    pub(super) author: String,
    pub(super) started: f64,
    cancel: bool,
}

impl State {
    pub(super) fn settle_tools(&mut self) {
        if tools::any_active(self) {
            tools::cancel(self);
        }
        self.finish_edit();
    }

    pub fn run_panel_plugin(&mut self) {
        let Some(panel) = &self.native.panel else { return };
        if self.native.running() {
            return;
        }
        if self.agents.pending.is_some() {
            self.toast("Review the proposal first", "Accept or reject it, then run the plugin again.", false);
            return;
        }
        let Some(plugin) = self.native.plugin(&panel.id).cloned() else { return };
        let params = self.plugin_values(panel);
        let selection = self.selected_references();
        let callable = self.native.callable();
        self.settle_tools();
        let external = self.opens_programs();
        let Some(engine) = self.engine.as_mut() else { return };
        let invocation = Invocation { params: &params, selection: &selection, callable, mode: Mode::Park, limits: None, external };
        match self.native.runner.start(engine, &plugin, invocation) {
            Ok(mut session) => {
                session.started_by_user();
                let name = plugin.manifest.name.clone();
                self.run_session(session, Origin::User { id: plugin.manifest.id.clone() }, name.clone(), name);
            }
            Err(failure) => {
                if let Some(panel) = self.native.panel.as_mut() {
                    panel.said = Some(Said::failed(failure));
                }
            }
        }
    }

    pub(super) fn run_session(&mut self, session: Session, origin: Origin, title: String, author: String) {
        self.native.watch.iter().for_each(super::watch::Watch::wake);
        if let (Origin::User { .. }, Some(panel)) = (&origin, self.native.panel.as_mut()) {
            panel.said = None;
            panel.listing = None;
        }
        self.native.run = Some(super::Run { session: Some(Box::new(session)), origin, title, author, started: self.ui.now, cancel: false });
        if let Some(wake) = &self.waker {
            wake();
        }
    }

    pub(super) fn step_plugin(&mut self) -> bool {
        let Some(engine) = self.engine.as_mut() else { return false };
        let Some(session) = self.native.run.as_mut().and_then(|run| run.session.as_mut()) else { return false };
        match session.step(engine, STEP, false) {
            Progress::Waiting => {}
            Progress::Done => self.finish_plugin_run(),
            Progress::Heavy => self.step_plugin_away(),
        }
        if let Some(wake) = self.waker.as_ref().filter(|_| self.away.is_none()) {
            wake();
        }
        true
    }

    fn step_plugin_away(&mut self) {
        let away = self.may_go_away();
        let Some(mut session) = self.native.run.as_mut().and_then(|run| run.session.take()) else { return };
        if away {
            self.send_away(Preview::None, None, move |engine| {
                let progress = session.step(engine, AWAY, true);
                Returned::Script(session, progress)
            });
            return;
        }
        let Some(engine) = self.engine.as_mut() else { return };
        let progress = session.step(engine, AWAY, true);
        self.plugin_stepped(session, progress);
    }

    pub(in crate::shell) fn plugin_stepped(&mut self, session: Box<Session>, progress: Progress) {
        let Some(run) = self.native.run.as_mut() else {
            if let Some(engine) = self.engine.as_mut() {
                session.cancel(engine);
            }
            return;
        };
        run.session = Some(session);
        if progress == Progress::Done || run.cancel {
            self.finish_plugin_run();
        }
    }

    pub fn cancel_plugin_run(&mut self) {
        let Some(run) = self.native.run.as_mut() else { return };
        run.cancel = true;
        if run.session.is_some() {
            self.finish_plugin_run();
        }
    }

    fn finish_plugin_run(&mut self) {
        let away = self.may_go_away();
        let Some(run) = self.native.run.as_mut() else { return };
        let cancel = run.cancel;
        let Some(session) = run.session.take() else { return };
        if away {
            self.send_away(Preview::None, None, move |engine| {
                let (ran, seen) = ended(engine, *session, cancel);
                Returned::ScriptEnded(Box::new(ran), seen)
            });
            return;
        }
        let Some(engine) = self.engine.as_mut() else { return };
        let (ran, seen) = ended(engine, *session, cancel);
        self.plugin_ended(ran, seen);
    }

    pub(in crate::shell) fn plugin_ended(&mut self, mut ran: Outcome, seen: Option<Seen>) {
        let Some(run) = self.native.run.take() else { return };
        if run.cancel {
            ran.parked = None;
        }
        self.plugin_finished(run, ran, seen);
    }

    fn plugin_finished(&mut self, run: super::Run, mut ran: Outcome, seen: Option<Seen>) {
        let report = kelvin_plugins::outcome(&ran);
        let parked = ran.parked.take();
        let author = match run.origin {
            Origin::User { .. } => Author::Human,
            Origin::Agent { .. } => Author::Agent { name: run.author.clone() },
        };
        match run.origin {
            Origin::User { id } => {
                if let Some(panel) = self.native.panel.as_mut().filter(|panel| panel.id == id) {
                    panel.said = Some(if run.cancel { Said::cancelled() } else { Said::of(&ran) });
                }
                match parked {
                    Some(parked) => self.propose_parked(parked, seen, run.title, author, 0, None, None, result_lines(&report), report),
                    None if ran.result.is_ok() => match ran.outputs.files.first().and_then(|written| written.path.parent()) {
                        Some(folder) => {
                            let count = ran.outputs.files.len();
                            let files = if count == 1 { "1 file".to_string() } else { format!("{count} files") };
                            self.toast(format!("{} wrote {files}", run.title), format!("In {}", folder.display()), false)
                        }
                        None => self.toast(format!("{} changed nothing", run.title), "The design is as it was.", false),
                    },
                    None => {}
                }
            }
            Origin::Agent { session, reply, out, preview } => match parked {
                Some(parked) => self.propose_parked(parked, seen, run.title, author, session, Some(reply), Some(out), result_lines(&report), kelvin_plugins::reply(&ran)),
                None if run.cancel => {
                    let cancelled = Failure::new("cancelled", run.title, "the user stopped the run", "ask the user before running it again");
                    let _ = reply.send(Err(codemode::failed(&cancelled, &ran.logs.lines, out)));
                }
                None => {
                    let _ = reply.send(codemode::answer(&ran, preview, out).map(super::agent::text));
                }
            },
        }
    }

    pub(super) fn selected_references(&self) -> Vec<String> {
        let chosen = |id: &kelvin_engine::kiid::Kiid| self.selected.contains(id);
        self.doc
            .components
            .iter()
            .filter(|component| component.footprint_id.as_ref().is_some_and(chosen) || component.symbols.iter().any(|symbol| chosen(&symbol.id)))
            .map(|component| component.reference.clone())
            .collect()
    }

    pub(super) fn plugin_elapsed(&self) -> Option<f64> {
        self.native.run.as_ref().map(|run| (self.ui.now - run.started).max(0.0))
    }
}

fn ended(engine: &mut kelvin_engine::core::Engine, session: Session, cancel: bool) -> (Outcome, Option<Seen>) {
    let mut ran = if cancel { session.cancel(engine) } else { session.finish(engine) };
    let seen = ran.parked.as_mut().and_then(|parked| inspect(engine, parked));
    (ran, seen)
}
