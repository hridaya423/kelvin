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
