use std::sync::OnceLock;
use std::time::Instant;

static EPOCH: OnceLock<Option<Instant>> = OnceLock::new();

pub fn mark(label: &str) {
    let Some(epoch) = EPOCH.get_or_init(|| std::env::var_os("KELVIN_OPEN_TRACE").map(|_| Instant::now())) else { return };
    let thread = std::thread::current();
    eprintln!("trace {:>9.1} {:<22} {label}", epoch.elapsed().as_secs_f64() * 1000.0, thread.name().unwrap_or("?"));
}

pub fn enabled() -> bool {
    EPOCH.get_or_init(|| std::env::var_os("KELVIN_OPEN_TRACE").map(|_| Instant::now())).is_some()
}
