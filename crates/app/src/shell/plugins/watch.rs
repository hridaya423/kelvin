use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use kelvin_plugins::{Broken, Plugin, Registry};
use rune::Waker;

const EVERY: Duration = Duration::from_millis(500);

#[derive(Default)]
struct Alarm {
    woken: Mutex<bool>,
    rung: Condvar,
}

impl Alarm {
    fn ring(&self) {
        *self.woken.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.rung.notify_one();
    }

    fn sleep(&self, limit: Duration) {
        let woken = self.woken.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut woken, _) = self.rung.wait_timeout_while(woken, limit, |woken| !*woken).unwrap_or_else(PoisonError::into_inner);
        *woken = false;
    }
}

pub struct Found {
    pub plugins: Vec<Plugin>,
    pub broken: Vec<Broken>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
}

impl Found {
    pub fn of(registry: &Registry, changed: Vec<String>, removed: Vec<String>) -> Found {
        Found { plugins: registry.plugins().into_iter().cloned().collect(), broken: registry.broken().into_iter().collect(), changed, removed }
    }
}

pub struct Watch {
    pub found: Receiver<Found>,
    stop: Arc<AtomicBool>,
    alarm: Arc<Alarm>,
}

impl Watch {
    pub fn start(mut registry: Registry, waker: Waker) -> Option<Watch> {
        let (send, found) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let alarm = Arc::new(Alarm::default());
        let sleeper = alarm.clone();
        std::thread::Builder::new()
            .name("kelvin-plugin-watch".into())
            .spawn(move || {
                while !stopped.load(Ordering::Relaxed) {
                    sleeper.sleep(EVERY);
                    if stopped.load(Ordering::Relaxed) {
                        break;
                    }
                    let changes = registry.refresh();
                    if changes.is_empty() {
                        continue;
                    }
                    if send.send(Found::of(&registry, changes.loaded, changes.removed)).is_err() {
                        break;
                    }
                    waker();
                }
            })
            .ok()?;
        Some(Watch { found, stop, alarm })
    }

    pub fn wake(&self) {
        self.alarm.ring();
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.wake();
    }
}
