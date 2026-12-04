use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub memory: usize,
    pub stack: usize,
    pub cpu: Duration,
    pub wall: Duration,
    pub log_bytes: usize,
    pub calls: usize,
    pub changes: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            memory: 256 << 20,
            stack: 1 << 20,
            cpu: Duration::from_secs(5),
            wall: Duration::from_secs(120),
            log_bytes: 32 << 10,
            calls: 100_000,
            changes: 20_000,
        }
    }
}

impl Limits {
    pub fn agent() -> Limits {
        Limits { wall: Duration::from_secs(30), ..Limits::default() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    Script,
    Total,
}

#[derive(Debug)]
pub struct Clock {
    pub limits: Limits,
    started: Instant,
    host_nanos: AtomicU64,
    stopped: AtomicBool,
}

impl Clock {
    pub fn start(limits: Limits) -> Clock {
        Clock { limits, started: Instant::now(), host_nanos: AtomicU64::new(0), stopped: AtomicBool::new(false) }
    }

    pub fn total(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn host(&self) -> Duration {
        Duration::from_nanos(self.host_nanos.load(Ordering::Relaxed))
    }

    pub fn script(&self) -> Duration {
        self.total().saturating_sub(self.host())
    }

    pub fn add_host(&self, spent: Duration) {
        self.host_nanos.fetch_add(u64::try_from(spent.as_nanos()).unwrap_or(u64::MAX), Ordering::Relaxed);
    }

    pub fn over(&self) -> Option<Over> {
        if self.total() >= self.limits.wall {
            Some(Over::Total)
        } else if self.script() >= self.limits.cpu {
            Some(Over::Script)
        } else {
            None
        }
    }

    pub fn remaining(&self) -> Duration {
        self.limits.cpu.saturating_sub(self.script()).min(self.limits.wall.saturating_sub(self.total()))
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    pub fn must_stop(&self) -> bool {
        self.stopped.load(Ordering::Relaxed) || self.over().is_some()
    }
}
