// Port of KiCad 10.0.8 common/background_jobs_monitor.cpp (BACKGROUND_JOBS_MONITOR, BACKGROUND_JOB_REPORTER): the jobs that run beside the window, each with a name, a status text and a progress, and the first job that the status bar shows.

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, Weak};

pub type Notify = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Shared {
    jobs: Mutex<Vec<Arc<BackgroundJob>>>,
    notify: Mutex<Option<Notify>>,
}

impl Shared {
    fn job_updated(&self) {
        let notify = self.notify.lock().expect("the notify lock is not poisoned").clone();
        if let Some(notify) = notify {
            notify();
        }
    }
}

pub struct BackgroundJob {
    pub name: String,
    status: Mutex<String>,
    current_progress: AtomicI32,
    max_progress: AtomicI32,
    phase: AtomicI32,
    cancel: Mutex<Option<Notify>>,
    shared: Weak<Shared>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobProgress {
    pub name: String,
    pub status: String,
    pub current_progress: i32,
    pub max_progress: i32,
    pub cancellable: bool,
}

impl JobProgress {
    pub fn fraction(&self) -> f32 {
        if self.max_progress <= 0 { 0.0 } else { (self.current_progress as f32 / self.max_progress as f32).clamp(0.0, 1.0) }
    }
}

impl BackgroundJob {
    fn updated(&self) {
        if let Some(shared) = self.shared.upgrade() {
            shared.job_updated();
        }
    }

    pub fn report(&self, message: &str) {
        *self.status.lock().expect("the status lock is not poisoned") = message.to_string();
        self.updated();
    }

    pub fn set_num_phases(&self, num_phases: i32) {
        self.max_progress.store(num_phases, Ordering::Relaxed);
        self.updated();
    }

    pub fn advance_phase(&self, message: &str) {
        let phase = self.phase.fetch_add(1, Ordering::Relaxed) + 1;
        self.current_progress.store(phase, Ordering::Relaxed);
        self.report(message);
    }

    pub fn set_current_progress(&self, progress: f64) {
        self.max_progress.store(1000, Ordering::Relaxed);
        self.current_progress.store((1000.0 * progress) as i32, Ordering::Relaxed);
        self.updated();
    }

    pub fn set_cancel(&self, cancel: Notify) {
        *self.cancel.lock().expect("the cancel lock is not poisoned") = Some(cancel);
        self.updated();
    }

    pub fn cancel(&self) {
        let cancel = self.cancel.lock().expect("the cancel lock is not poisoned").clone();
        if let Some(cancel) = cancel {
            cancel();
        }
    }

    pub fn progress(&self) -> JobProgress {
        JobProgress {
            name: self.name.clone(),
            status: self.status.lock().expect("the status lock is not poisoned").clone(),
            current_progress: self.current_progress.load(Ordering::Relaxed),
            max_progress: self.max_progress.load(Ordering::Relaxed),
            cancellable: self.cancel.lock().expect("the cancel lock is not poisoned").is_some(),
        }
    }
}

#[derive(Clone, Default)]
pub struct BackgroundJobsMonitor {
    shared: Arc<Shared>,
}

impl BackgroundJobsMonitor {
    pub fn set_notify(&self, notify: Option<Notify>) {
        *self.shared.notify.lock().expect("the notify lock is not poisoned") = notify;
    }

    pub fn create(&self, name: &str) -> Arc<BackgroundJob> {
        let job = Arc::new(BackgroundJob {
            name: name.to_string(),
            status: Mutex::new(String::new()),
            current_progress: AtomicI32::new(0),
            max_progress: AtomicI32::new(1),
            phase: AtomicI32::new(0),
            cancel: Mutex::new(None),
            shared: Arc::downgrade(&self.shared),
        });
        self.shared.jobs.lock().expect("the job lock is not poisoned").push(job.clone());
        self.shared.job_updated();
        job
    }

    pub fn remove(&self, job: &Arc<BackgroundJob>) {
        self.shared.jobs.lock().expect("the job lock is not poisoned").retain(|kept| !Arc::ptr_eq(kept, job));
        self.shared.job_updated();
    }

    pub fn cancel(&self, index: usize) {
        let job = self.shared.jobs.lock().expect("the job lock is not poisoned").get(index).cloned();
        if let Some(job) = job {
            job.cancel();
        }
    }

    pub fn jobs(&self) -> Vec<JobProgress> {
        self.shared.jobs.lock().expect("the job lock is not poisoned").iter().map(|job| job.progress()).collect()
    }

    pub fn front(&self) -> Option<JobProgress> {
        self.shared.jobs.lock().expect("the job lock is not poisoned").first().map(|job| job.progress())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_bar_follows_the_first_job_and_the_next_job_takes_over_when_it_ends() {
        let monitor = BackgroundJobsMonitor::default();
        assert_eq!(monitor.front(), None);
        let first = monitor.create("Loading libraries");
        let second = monitor.create("Running jobs");
        assert_eq!(monitor.front().map(|job| job.name), Some("Loading libraries".to_string()));
        first.report("Symbols");
        first.set_current_progress(0.25);
        let shown = monitor.front().unwrap();
        assert_eq!((shown.status.as_str(), shown.current_progress, shown.max_progress), ("Symbols", 250, 1000));
        assert_eq!(shown.fraction(), 0.25);
        monitor.remove(&first);
        assert_eq!(monitor.front().map(|job| job.name), Some("Running jobs".to_string()));
        monitor.remove(&second);
        assert_eq!(monitor.front(), None);
        assert!(monitor.jobs().is_empty());
    }

    #[test]
    fn a_job_with_a_cancel_hook_says_so_and_runs_it_when_the_monitor_cancels_it() {
        let monitor = BackgroundJobsMonitor::default();
        let job = monitor.create("Fill all zones");
        assert!(!job.progress().cancellable);
        let hits = Arc::new(AtomicI32::new(0));
        let counter = hits.clone();
        job.set_cancel(Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        }));
        assert!(monitor.jobs()[0].cancellable);
        monitor.cancel(0);
        monitor.cancel(5);
        assert_eq!(hits.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_job_that_counts_phases_shows_the_phase_over_the_number_of_phases() {
        let monitor = BackgroundJobsMonitor::default();
        let job = monitor.create("Plot");
        job.set_num_phases(3);
        job.advance_phase("Front copper");
        job.advance_phase("Back copper");
        let shown = job.progress();
        assert_eq!((shown.status.as_str(), shown.current_progress, shown.max_progress), ("Back copper", 2, 3));
    }

    #[test]
    fn every_update_wakes_the_window() {
        let monitor = BackgroundJobsMonitor::default();
        let wakes = Arc::new(AtomicI32::new(0));
        let counter = wakes.clone();
        monitor.set_notify(Some(Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        })));
        let job = monitor.create("Check");
        job.report("Working");
        job.set_current_progress(0.5);
        monitor.remove(&job);
        assert_eq!(wakes.load(Ordering::Relaxed), 4);
    }
}
