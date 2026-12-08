use std::sync::OnceLock;
use std::time::Instant;

fn traced() -> bool {
    static TRACED: OnceLock<bool> = OnceLock::new();
    *TRACED.get_or_init(|| std::env::var_os("KELVIN_DRC_TRACE").is_some())
}

pub struct Phase {
    name: &'static str,
    started: Option<Instant>,
}

pub fn phase(name: &'static str) -> Phase {
    Phase { name, started: traced().then(Instant::now) }
}

impl Drop for Phase {
    fn drop(&mut self) {
        if let Some(started) = self.started {
            eprintln!("phase {}: {:.2} ms", self.name, started.elapsed().as_secs_f64() * 1e3);
        }
    }
}
