use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use kelvin_plugins::{Broken, Plugin, Registry};
use rune::Waker;

const EVERY: Duration = Duration::from_millis(25);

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
}

impl Watch {
    pub fn start(mut registry: Registry, waker: Waker) -> Option<Watch> {
        let (send, found) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::Builder::new()
            .name("kelvin-plugin-watch".into())
            .spawn(move || {
                while !stopped.load(Ordering::Relaxed) {
                    std::thread::sleep(EVERY);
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
        Some(Watch { found, stop })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
