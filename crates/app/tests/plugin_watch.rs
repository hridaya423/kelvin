#[path = "../src/shell/plugins/watch.rs"]
mod watch;

use std::sync::Arc;
use std::time::{Duration, Instant};

use kelvin_plugins::Registry;
use watch::Watch;

#[test]
fn a_woken_watcher_reads_an_edit_within_fifty_milliseconds() {
    let project = std::env::temp_dir().join(format!("kelvin-app-plugin-watch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    let plugin = kelvin_plugins::scaffold(&kelvin_plugins::project_plugins(&project), "probe", None, "", kelvin_plugins::Runtime::Js).unwrap().dir;
    let registry = Registry::at(Some(kelvin_plugins::project_plugins(&project)), project.join("user"));
    let watch = Watch::start(registry, Arc::new(|| {})).unwrap();
    let mut took = Vec::new();
    for round in 0..20 {
        std::thread::sleep(Duration::from_millis(7));
        let written = Instant::now();
        std::fs::write(plugin.join("index.js"), format!("return {round}")).unwrap();
        watch.wake();
        let found = watch.found.recv_timeout(Duration::from_secs(2)).unwrap();
        took.push(written.elapsed());
        assert_eq!(found.changed, ["probe"]);
        assert!(found.removed.is_empty() && found.broken.is_empty());
        assert_eq!(found.plugins[0].source, format!("return {round}"));
    }
    took.sort();
    eprintln!("plugin hot reload of 20 edits: median {:?}, 19th {:?}, worst {:?}", took[10], took[18], took[19]);
    assert!(took[18] < Duration::from_millis(50), "{took:?}");
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn an_unwoken_watcher_still_reads_an_edit_and_stops_at_once() {
    let project = std::env::temp_dir().join(format!("kelvin-app-plugin-idle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    let plugin = kelvin_plugins::scaffold(&kelvin_plugins::project_plugins(&project), "probe", None, "", kelvin_plugins::Runtime::Js).unwrap().dir;
    let registry = Registry::at(Some(kelvin_plugins::project_plugins(&project)), project.join("user"));
    let waker: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let watch = Watch::start(registry, waker.clone()).unwrap();
    std::fs::write(plugin.join("index.js"), "return 'unwoken'").unwrap();
    let found = watch.found.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(found.changed, ["probe"]);
    std::thread::sleep(Duration::from_millis(50));
    let dropped = Instant::now();
    drop(watch);
    while Arc::strong_count(&waker) > 1 {
        assert!(dropped.elapsed() < Duration::from_millis(250), "the watcher thread sleeps on");
        std::thread::sleep(Duration::from_millis(1));
    }
    let _ = std::fs::remove_dir_all(project);
}
