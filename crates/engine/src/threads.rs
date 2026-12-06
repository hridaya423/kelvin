use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{Builder, JoinHandle};

type Task = Box<dyn FnOnce() + Send>;

pub struct Worker {
    name: &'static str,
    queue: Option<Option<Sender<Task>>>,
}

struct Shared<T> {
    result: Mutex<Option<std::thread::Result<T>>>,
    ready: Condvar,
    finished: AtomicBool,
}

pub struct Job<T>(Arc<Shared<T>>);

impl<T> Job<T> {
    pub fn is_finished(&self) -> bool {
        self.0.finished.load(Ordering::Acquire)
    }

    pub fn join(self) -> std::thread::Result<T> {
        let mut result = self.0.result.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if let Some(done) = result.take() {
                return done;
            }
            result = self.0.ready.wait(result).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Worker {
    pub fn new(name: &'static str) -> Worker {
        Worker { name, queue: None }
    }

    pub fn warm(&mut self) {
        if self.queue.is_none() {
            let (send, tasks) = channel::<Task>();
            let started = Builder::new().name(self.name.to_owned()).spawn(move || tasks.into_iter().for_each(|task| task()));
            self.queue = Some(started.ok().map(|_| send));
        }
    }

    pub fn queue<T: Send + 'static>(&mut self, work: impl FnOnce() -> T + Send + 'static) -> Job<T> {
        self.warm();
        let shared = Arc::new(Shared { result: Mutex::new(None), ready: Condvar::new(), finished: AtomicBool::new(false) });
        let held = shared.clone();
        let task: Task = Box::new(move || {
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
            *held.result.lock().unwrap_or_else(PoisonError::into_inner) = Some(done);
            held.finished.store(true, Ordering::Release);
            held.ready.notify_all();
        });
        match self.queue.as_ref().and_then(Option::as_ref) {
            Some(send) => {
                if let Err(failed) = send.send(task) {
                    (failed.0)();
                }
            }
            None => task(),
        }
        Job(shared)
    }
}

pub fn spawn_or_give_back<T, F>(name: &str, work: F) -> Result<JoinHandle<T>, F>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    start(Builder::new().name(name.to_owned()), work)
}

fn start<T, F>(builder: Builder, work: F) -> Result<JoinHandle<T>, F>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let slot = Arc::new(Mutex::new(Some(work)));
    let held = slot.clone();
    let started = builder.spawn(move || {
        let work = held.lock().unwrap_or_else(PoisonError::into_inner).take();
        work.expect("the work is taken once")()
    });
    started.map_err(|_| slot.lock().unwrap_or_else(PoisonError::into_inner).take().expect("a thread that did not start left the work behind"))
}

pub fn run_on_thread_or_here(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(work) = spawn_or_give_back(name, work) {
        work();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worker_runs_its_jobs_in_order_on_one_thread_and_survives_a_job_that_panics() {
        let mut worker = Worker::new("kelvin-test-worker");
        worker.warm();
        let first = worker.queue(|| std::thread::current().name().map(str::to_owned));
        let broken = worker.queue(|| -> u8 { panic!("a job fails") });
        let last = worker.queue(|| std::thread::current().name().map(str::to_owned));
        assert_eq!(first.join().unwrap().as_deref(), Some("kelvin-test-worker"));
        assert!(broken.join().is_err());
        let last_name = last.join().unwrap();
        assert_eq!(last_name.as_deref(), Some("kelvin-test-worker"));
    }

    #[test]
    fn a_started_thread_runs_the_work_and_a_failed_start_gives_it_back() {
        let handle = spawn_or_give_back("kelvin-test", || std::thread::current().name().map(str::to_owned)).ok().expect("a thread starts");
        assert_eq!(handle.join().unwrap().as_deref(), Some("kelvin-test"));

        let counter = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = counter.clone();
        let work = move || {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            7
        };
        let Err(given_back) = start(Builder::new().stack_size(usize::MAX >> 1), work) else { panic!("a stack of that size cannot start") };
        assert_eq!(counter.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(given_back(), 7);
        assert_eq!(counter.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
