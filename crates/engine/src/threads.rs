use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{Builder, JoinHandle};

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

pub struct Pending<T>(std::sync::mpsc::Receiver<T>);

pub fn pooled<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Pending<T> {
    let (sender, receiver) = std::sync::mpsc::channel();
    rayon::spawn(move || {
        let _ = sender.send(work());
    });
    Pending(receiver)
}

impl<T> Pending<T> {
    pub fn wait(self) -> T {
        loop {
            match self.0.try_recv() {
                Ok(value) => return value,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    if rayon::yield_now().is_none() {
                        return self.0.recv().expect("pooled work sends its result");
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => panic!("pooled work sends its result"),
            }
        }
    }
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
    fn pooled_work_returns_in_the_order_it_is_waited_for() {
        let pending: Vec<_> = (0..64).map(|n| pooled(move || n * 2)).collect();
        let values: Vec<i32> = pending.into_iter().map(Pending::wait).collect();
        assert_eq!(values, (0..64).map(|n| n * 2).collect::<Vec<_>>());
        let single = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        assert_eq!(single.install(|| pooled(|| 7).wait()), 7);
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
