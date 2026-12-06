use std::sync::Mutex;
use std::time::Instant;

static LAST: Mutex<Option<Instant>> = Mutex::new(None);

pub fn stage(name: &str) {
    if std::env::var_os("KELVIN_STAGES").is_none() {
        return;
    }
    let now = Instant::now();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let since = last.map_or(0.0, |t| now.duration_since(t).as_secs_f64() * 1000.0);
    *last = Some(now);
    eprintln!("stage {name}: {since:.1} ms");
}

static SLOTS: [std::sync::atomic::AtomicU64; 24] = [const { std::sync::atomic::AtomicU64::new(0) }; 24];

pub fn add(slot: usize, since: Instant) {
    SLOTS[slot].fetch_add(since.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
}

pub fn show(slot: usize, name: &str) {
    if std::env::var_os("KELVIN_STAGES").is_some() {
        eprintln!("total {name}: {:.1} ms", SLOTS[slot].load(std::sync::atomic::Ordering::Relaxed) as f64 / 1e6);
    }
}
