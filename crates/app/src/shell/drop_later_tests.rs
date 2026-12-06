use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use super::drop_later;

struct Counted {
    dropped: Arc<AtomicUsize>,
    on: Arc<Mutex<HashSet<(ThreadId, Option<String>)>>>,
}

impl Drop for Counted {
    fn drop(&mut self) {
        let thread = std::thread::current();
        self.on.lock().unwrap().insert((thread.id(), thread.name().map(str::to_owned)));
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_hundred_values_dropped_later_are_all_dropped_by_one_worker_thread() {
    let dropped = Arc::new(AtomicUsize::new(0));
    let on = Arc::new(Mutex::new(HashSet::new()));
    for _ in 0..100 {
        drop_later(Counted { dropped: dropped.clone(), on: on.clone() });
    }
    let until = Instant::now() + Duration::from_secs(30);
    while dropped.load(Ordering::SeqCst) < 100 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(dropped.load(Ordering::SeqCst), 100);
    let on = on.lock().unwrap();
    assert_eq!(on.len(), 1, "every drop ran on the same thread: {on:?}");
    assert_eq!(on.iter().next().unwrap().1.as_deref(), Some("kelvin-drop"));
}

#[test]
fn a_value_whose_drop_panics_does_not_stop_the_worker() {
    struct Panics;
    impl Drop for Panics {
        fn drop(&mut self) {
            panic!("a drop that panics");
        }
    }
    drop_later(Panics);
    let dropped = Arc::new(AtomicUsize::new(0));
    drop_later(Counted { dropped: dropped.clone(), on: Arc::default() });
    let until = Instant::now() + Duration::from_secs(30);
    while dropped.load(Ordering::SeqCst) < 1 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(dropped.load(Ordering::SeqCst), 1);
}
