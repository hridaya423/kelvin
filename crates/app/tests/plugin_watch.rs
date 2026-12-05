#[path = "../src/shell/plugins/watch.rs"]
mod watch;

use std::sync::Arc;
use std::time::{Duration, Instant};

use kelvin_plugins::Registry;
use watch::Watch;

fn watched(name: &str) -> (std::path::PathBuf, std::path::PathBuf, Registry) {
    let project = std::env::temp_dir().join(format!("kelvin-app-plugin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    let plugin = kelvin_plugins::scaffold(&kelvin_plugins::project_plugins(&project), "probe", None, "", kelvin_plugins::Runtime::Js).unwrap().dir;
    let registry = Registry::at(Some(kelvin_plugins::project_plugins(&project)), project.join("user"));
    (project, plugin, registry)
}

fn read_after(watch: &Watch, plugin: &std::path::Path, source: &str) -> Duration {
    let written = Instant::now();
    std::fs::write(plugin.join("index.js"), source).unwrap();
    let found = watch.found.recv_timeout(Duration::from_secs(5)).unwrap();
    let took = written.elapsed();
    assert_eq!(found.changed, ["probe"]);
    assert!(found.removed.is_empty() && found.broken.is_empty());
    assert_eq!(found.plugins[0].source, source);
    took
}

#[test]
fn an_ordinary_edit_reaches_a_hot_watcher_within_fifty_milliseconds() {
    let (project, plugin, registry) = watched("hot");
    let watch = Watch::start(registry, Arc::new(|| {})).unwrap();
    read_after(&watch, &plugin, "return 'first'");
    let mut took: Vec<Duration> = (0..20)
        .map(|round| {
            std::thread::sleep(Duration::from_millis(7));
            read_after(&watch, &plugin, &format!("return {round}"))
        })
        .collect();
    took.sort();
    eprintln!("hot reload of 20 edits, no wake: median {:?}, 19th {:?}, worst {:?}", took[10], took[18], took[19]);
    assert!(took[18] < Duration::from_millis(50), "{took:?}");
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn the_first_edit_to_an_idle_watcher_is_read_within_600_milliseconds() {
    let (project, plugin, registry) = watched("idle-edit");
    let watch = Watch::start(registry, Arc::new(|| {})).unwrap();
    std::thread::sleep(Duration::from_millis(730));
    let took = read_after(&watch, &plugin, "return 'idle'");
    eprintln!("first edit to an idle watcher: {took:?}");
    assert!(took < Duration::from_millis(600), "{took:?}");
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn a_wake_makes_an_idle_watcher_hot_before_anything_changed() {
    let (project, plugin, registry) = watched("woken");
    let watch = Watch::start(registry, Arc::new(|| {})).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    watch.wake();
    std::thread::sleep(Duration::from_millis(100));
    let took = read_after(&watch, &plugin, "return 'woken'");
    eprintln!("edit 100 ms after a wake: {took:?}");
    assert!(took < Duration::from_millis(50), "{took:?}");
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn a_dropped_watcher_stops_at_once() {
    let (project, _, registry) = watched("drop");
    let waker: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let watch = Watch::start(registry, waker.clone()).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    let dropped = Instant::now();
    drop(watch);
    while Arc::strong_count(&waker) > 1 {
        assert!(dropped.elapsed() < Duration::from_millis(250), "the watcher thread sleeps on");
        std::thread::sleep(Duration::from_millis(1));
    }
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn an_idle_watcher_scans_no_more_than_three_times_a_second() {
    let (project, _, registry) = watched("idle-scans");
    let watch = Watch::start(registry, Arc::new(|| {})).unwrap();
    let started = Instant::now();
    std::thread::sleep(Duration::from_millis(2100));
    let (scans, seconds) = (watch.scans(), started.elapsed().as_secs_f64());
    eprintln!("idle watcher: {scans} scans in {seconds:.2} s");
    assert!(scans >= 1 && scans as f64 <= 3.0 * seconds, "{scans} scans in {seconds} s");
    let _ = std::fs::remove_dir_all(project);
}
