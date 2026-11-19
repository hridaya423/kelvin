// Port of KiCad 10.0.8 common/widgets/progress_reporter_base.cpp (PROGRESS_REPORTER_BASE): the phase, the progress
// within it, the message and the cancel flag that a check on its own thread shares with the window.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

#[derive(Debug, Default)]
pub struct ProgressReporter {
    phase: AtomicI32,
    num_phases: AtomicI32,
    progress: AtomicI32,
    max_progress: AtomicI32,
    cancelled: AtomicBool,
    message: Mutex<String>,
}

impl ProgressReporter {
    pub fn new(num_phases: i32) -> ProgressReporter {
        ProgressReporter { num_phases: AtomicI32::new(num_phases), max_progress: AtomicI32::new(1000), ..ProgressReporter::default() }
    }

    /// `AdvancePhase( aMessage )`.
    pub fn advance_phase(&self, message: &str) {
        self.phase.fetch_add(1, Ordering::Relaxed);
        self.progress.store(0, Ordering::Relaxed);
        *self.message.lock().expect("the message lock is not poisoned") = message.to_string();
    }

    /// `SetCurrentProgress`: the progress within the phase, from 0 to 1.
    pub fn set_current_progress(&self, progress: f64) {
        self.max_progress.store(1000, Ordering::Relaxed);
        self.progress.store((progress * 1000.0) as i32, Ordering::Relaxed);
    }

    /// The part of the run that is done: the phases before the current one and the progress within it. None when
    /// the phases are not counted.
    pub fn fraction(&self) -> Option<f64> {
        let phases = self.num_phases.load(Ordering::Relaxed);
        let max = self.max_progress.load(Ordering::Relaxed);
        (phases > 0 && max > 0).then(|| {
            let within = f64::from(self.progress.load(Ordering::Relaxed)) / f64::from(max);
            ((f64::from(self.phase.load(Ordering::Relaxed) - 1).max(0.0) + within) / f64::from(phases)).clamp(0.0, 1.0)
        })
    }

    pub fn message(&self) -> String {
        self.message.lock().expect("the message lock is not poisoned").clone()
    }

    /// The window's Cancel button.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// `KeepRefreshing( false )`: false once the window cancelled the run.
    pub fn keep_refreshing(&self) -> bool {
        !self.is_cancelled()
    }
}
