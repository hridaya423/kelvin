use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static STAGES: Mutex<BTreeMap<&'static str, (Duration, u32)>> = Mutex::new(BTreeMap::new());
static ITEMS: Mutex<Vec<(String, Duration)>> = Mutex::new(Vec::new());

pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("KELVIN_ZONE_PROFILE").is_some())
}

pub fn time<R>(name: &'static str, run: impl FnOnce() -> R) -> R {
    if !enabled() {
        return run();
    }
    let started = Instant::now();
    let result = run();
    let elapsed = started.elapsed();
    let mut stages = STAGES.lock().unwrap();
    let entry = stages.entry(name).or_default();
    entry.0 += elapsed;
    entry.1 += 1;
    result
}

pub fn add(name: &'static str, elapsed: Duration) {
    if enabled() {
        let mut stages = STAGES.lock().unwrap();
        let entry = stages.entry(name).or_default();
        entry.0 += elapsed;
        entry.1 += 1;
    }
}

pub fn item(name: String, elapsed: Duration) {
    if enabled() {
        ITEMS.lock().unwrap().push((name, elapsed));
    }
}

pub fn dump() {
    if !enabled() {
        return;
    }
    let stages = std::mem::take(&mut *STAGES.lock().unwrap());
    for (name, (elapsed, count)) in stages {
        eprintln!("zone-profile stage {name:<32} {:>10.3} s {count:>8}", elapsed.as_secs_f64());
    }
    let mut items = std::mem::take(&mut *ITEMS.lock().unwrap());
    let total: Duration = items.iter().map(|(_, elapsed)| *elapsed).sum();
    eprintln!("zone-profile items {} total {:.3} s", items.len(), total.as_secs_f64());
    items.sort_by(|a, b| b.1.cmp(&a.1));
    for (name, elapsed) in items.iter().take(15) {
        eprintln!("zone-profile item {name:<40} {:>10.3} s", elapsed.as_secs_f64());
    }
}
