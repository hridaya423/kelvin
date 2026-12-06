// Port of KiCad 10.0.8 pcbnew/router/time_limit.h and time_limit.cpp.

use std::cell::Cell;
use std::time::{Duration, Instant};

thread_local! {
    static DETERMINISTIC: Cell<bool> = const { Cell::new(false) };
}

pub struct Deterministic(bool);

pub fn deterministic() -> Deterministic {
    Deterministic(DETERMINISTIC.with(|flag| flag.replace(true)))
}

impl Drop for Deterministic {
    fn drop(&mut self) {
        DETERMINISTIC.with(|flag| flag.set(self.0));
    }
}

pub fn elapsed_over(start: Instant, limit: Duration) -> bool {
    let over = start.elapsed() > limit;
    if over {
        super::pns_counters::bump(super::pns_counters::Counter::Timeouts);
    }
    over && !DETERMINISTIC.with(Cell::get)
}

#[derive(Clone, Copy, Debug)]
pub struct TimeLimit {
    limit_ms: i32,
    start_tics: Instant,
}

impl TimeLimit {
    pub fn new(milliseconds: i32) -> TimeLimit {
        TimeLimit { limit_ms: milliseconds, start_tics: Instant::now() }
    }

    pub fn expired(&self) -> bool {
        let over = self.start_tics.elapsed().as_millis() as i64 >= self.limit_ms as i64;
        let timed = self.limit_ms > 0;
        if over && timed {
            super::pns_counters::bump(super::pns_counters::Counter::Timeouts);
        }
        over && !(timed && DETERMINISTIC.with(Cell::get))
    }

    pub fn restart(&mut self) {
        self.start_tics = Instant::now();
    }

    pub fn set(&mut self, milliseconds: i32) {
        self.limit_ms = milliseconds;
    }

    pub fn get(&self) -> i32 {
        self.limit_ms
    }
}

impl Default for TimeLimit {
    fn default() -> TimeLimit {
        TimeLimit::new(0)
    }
}
