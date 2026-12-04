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

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn an_edit_reaches_the_app_within_fifty_milliseconds() {
        let project = std::env::temp_dir().join("kelvin-app-plugin-watch");
        let _ = std::fs::remove_dir_all(&project);
        let plugin = kelvin_plugins::scaffold(&kelvin_plugins::project_plugins(&project), "probe", None, "", kelvin_plugins::Runtime::Js).unwrap().dir;
        let registry = Registry::at(Some(kelvin_plugins::project_plugins(&project)), project.join("user"));
        let watch = Watch::start(registry, Arc::new(|| {})).unwrap();
        let mut took = Vec::new();
        for round in 0..20 {
            std::thread::sleep(Duration::from_millis(7));
            let written = Instant::now();
            std::fs::write(plugin.join("index.js"), format!("return {round}")).unwrap();
            let found = watch.found.recv_timeout(Duration::from_secs(2)).unwrap();
            took.push(written.elapsed());
            assert_eq!(found.changed, ["probe"]);
            assert_eq!(found.plugins[0].source, format!("return {round}"));
        }
        took.sort();
        eprintln!("plugin hot reload of 20 edits: median {:?}, 19th {:?}, worst {:?}", took[10], took[18], took[19]);
        assert!(took[18] < Duration::from_millis(50), "{took:?}");
    }
}
