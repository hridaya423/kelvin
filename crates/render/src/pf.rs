use std::sync::OnceLock;
use std::time::Instant;

pub fn on(name: &str) -> bool {
    static OFF: OnceLock<String> = OnceLock::new();
    let off = OFF.get_or_init(|| std::env::var("KELVIN_PF_OFF").unwrap_or_default());
    !off.split(',').any(|n| n == name || n == "all")
}

pub fn timed<T>(name: &str, f: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let out = f();
    eprintln!("kprobe {name} {:.3}", started.elapsed().as_secs_f64() * 1000.0);
    out
}
