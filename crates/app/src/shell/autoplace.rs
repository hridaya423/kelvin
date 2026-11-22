// Port of KiCad 10.0.8 pcbnew/autorouter/autoplace_tool.cpp (AUTOPLACE_TOOL::autoplaceSelected, autoplaceOffboard): the two actions of the Place menu. The placer runs on its own copy of the board while a progress panel with an abort button shows its progress; the positions then go to the board in one step.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use kelvin_engine::core::{AutoplaceOutcome, Call};
use kelvin_engine::core::ar_autoplacer::AutoplaceHooks;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::progress_reporter::ProgressReporter;
use rune::{El, Tx, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Progress};
use serde_json::json;

use super::chrome::surface;
use super::keymap::Action;
use super::{State, View};
use crate::theme::{kit, text as ty};

const REPAINT: Duration = Duration::from_millis(100);
const TITLE: &str = "Autoplace Footprints";

pub struct Running {
    progress: Arc<ProgressReporter>,
    result: Receiver<Result<AutoplaceOutcome, String>>,
}

impl State {
    pub(super) fn autoplace(&mut self, selected: bool) {
        if self.ui.view != View::Board || self.autoplace_run.is_some() {
            return;
        }
        let ids: Vec<Kiid> = self.shown_selection();
        let job = match self.engine.as_ref().map(|engine| engine.autoplace_job(selected.then_some(ids.as_slice()), false)) {
            Some(Ok(job)) => job,
            Some(Err(error)) => {
                self.toast(TITLE, error.to_string(), false);
                return;
            }
            None => return,
        };
        let progress = Arc::new(ProgressReporter::new(1));
        let hooks = AutoplaceHooks { progress: Some(progress.clone()), refresh: None };
        let (send, result) = channel();
        let waker = self.waker.clone();
        std::thread::Builder::new()
            .name("kelvin-autoplace".into())
            .spawn(move || {
                let _ = send.send(job.run(hooks).map_err(|error| error.to_string()));
                if let Some(waker) = waker {
                    waker();
                }
            })
            .expect("the autoplace thread starts");
        self.autoplace_run = Some(Running { progress, result });
        if rune::is_headless() {
            self.wait_for_autoplace();
        }
    }

    pub(super) fn cancel_autoplace(&mut self) {
        if let Some(running) = &self.autoplace_run {
            running.progress.cancel();
        }
    }

    pub(super) fn wait_for_autoplace(&mut self) {
        let Some(running) = self.autoplace_run.take() else { return };
        let result = running.result.recv().unwrap_or_else(|_| Err("The autoplacer stopped before it finished.".into()));
        self.finish_autoplace(result);
    }

    pub(super) fn take_autoplace(&mut self, tx: &mut Tx) -> bool {
        let Some(running) = &self.autoplace_run else { return false };
        let result = match running.result.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                tx.wake_after(REPAINT);
                return true;
            }
            Err(TryRecvError::Disconnected) => Err("The autoplacer stopped before it finished.".into()),
        };
        self.autoplace_run = None;
        self.finish_autoplace(result);
        true
    }

    fn finish_autoplace(&mut self, result: Result<AutoplaceOutcome, String>) {
        match result {
            Err(message) => self.toast(TITLE, message, false),
            Ok(AutoplaceOutcome::Cancelled) => self.toast(TITLE, "Autoplacing was canceled. Nothing moved.", false),
            Ok(AutoplaceOutcome::Placed(placements)) => {
                let list: Vec<_> = placements.iter().map(|placement| json!({ "id": placement.footprint.to_string(), "at": [placement.position.x, placement.position.y] })).collect();
                if let Err(error) = self.engine_apply(Call { command: "board.place_footprints".into(), args: json!({ "placements": list }) }) {
                    self.toast(TITLE, error, false);
                    return;
                }
                self.toast(TITLE, format!("{} footprints placed.", placements.len()), true);
            }
        }
    }
}

pub(super) fn panel(s: &State) -> Option<El> {
    let running = s.autoplace_run.as_ref()?;
    let c = &s.theme.c;
    let k = kit(c);
    let message = running.progress.message();
    let message = if message.is_empty() { "Starting\u{2026}".to_owned() } else { message };
    let canceling = running.progress.is_cancelled();
    let cancel = Button::new(if canceling { "Canceling\u{2026}" } else { "Cancel" })
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .disabled(canceling)
        .on_press(|s: &mut State| s.run(Action::CancelAutoplace))
        .build(&k)
        .key("autoplace-cancel");
    Some(
        surface(c)
            .key("autoplace-progress")
            .w(320.0)
            .px(16.0)
            .pt(12.0)
            .pb(12.0)
            .gap(6.0)
            .child(text("Autoplacing footprints").font(ty::LABEL_STRONG).color(c.ink))
            .child(text(message).font(ty::LABEL).color(c.ink_muted).wrap())
            .child(row().gap(10.0).items_center().child(Progress::new(running.progress.fraction().map(|f| f as f32)).build(&k).label("Autoplace progress").grow(1.0)).child(cancel)),
    )
}

pub(super) fn progress_scene(s: &mut State) {
    let progress = Arc::new(ProgressReporter::new(1));
    progress.report("Autoplacing R12");
    progress.set_current_progress(0.4);
    let (_keep, result) = channel();
    std::mem::forget(_keep);
    s.autoplace_run = Some(Running { progress, result });
}
