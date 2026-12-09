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

fn read_after(watch: &Watch, plugin: &std::path::Path, source: &str) {
    std::fs::write(plugin.join("index.js"), source).unwrap();
    let found = watch.found.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(found.changed, ["probe"]);
    assert!(found.removed.is_empty() && found.broken.is_empty());
    assert_eq!(found.plugins[0].source, source);
}

#[test]
fn an_ordinary_edit_reaches_a_hot_watcher() {
    let (project, plugin, registry) = watched("hot");
    let watch = Watch::start(registry, Arc::new(|| {})).unwrap();
    read_after(&watch, &plugin, "return 'first'");
    for round in 0..20 {
        std::thread::sleep(Duration::from_millis(7));
        read_after(&watch, &plugin, &format!("return {round}"));
    }
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn the_first_edit_to_an_idle_watcher_is_read() {
    let (project, plugin, registry) = watched("idle-edit");
    let watch = Watch::start(registry, Arc::new(|| {})).unwrap();
    std::thread::sleep(Duration::from_millis(730));
    read_after(&watch, &plugin, "return 'idle'");
    let _ = std::fs::remove_dir_all(project);
}

#[test]
#[ignore = "release: wake makes idle watcher scan at least 8 times in 1s real sleep then edit read; scan rate perf behaviour"]
fn a_wake_makes_an_idle_watcher_hot_before_anything_changed() {
    let (project, plugin, registry) = watched("woken");
    let watch = Watch::start(registry, Arc::new(|| {})).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let scans = watch.scans();
    watch.wake();
    std::thread::sleep(Duration::from_secs(1));
    let rose = watch.scans() - scans;
    assert!(rose >= 8, "a wake makes the idle watcher poll hot: {rose} scans in a second");
    read_after(&watch, &plugin, "return 'woken'");
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn a_dropped_watcher_stops_at_once() {
    let (project, _, registry) = watched("drop");
    let waker: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let watch = Watch::start(registry, waker.clone()).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    drop(watch);
    for _ in 0..250 {
        if Arc::strong_count(&waker) <= 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(Arc::strong_count(&waker), 1, "the watcher thread stops with the watcher");
    let _ = std::fs::remove_dir_all(project);
}

#[test]
#[ignore = "release: idle watcher scans between 1 and 3 per second over 2.1s real sleep; CPU rate bound perf guard"]
fn an_idle_watcher_scans_no_more_than_three_times_a_second() {
    let (project, _, registry) = watched("idle-scans");
    let watch = Watch::start(registry, Arc::new(|| {})).unwrap();
    let started = Instant::now();
    std::thread::sleep(Duration::from_millis(2100));
    let (scans, seconds) = (watch.scans(), started.elapsed().as_secs_f64());
    assert!(scans >= 1 && scans as f64 <= 3.0 * seconds, "{scans} scans in {seconds} s");
    let _ = std::fs::remove_dir_all(project);
}
